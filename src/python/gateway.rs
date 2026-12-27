//! `rcrd.GatewayClient` (the native connection the Python `Client` drives),
//! the cache bridge, and the native cache view.

use std::sync::Arc;

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use tokio::sync::Mutex;

use super::callback::call_python;
use super::convert::{Json, ToPy, awaitable, json};
use super::event::event_to_py;
use super::http::PyHttp;
use super::ratelimit::to_limiter;
use super::stubs::{init_doc, stubs};
use crate::internal::DiscordClient;
use crate::internal::cache::{Cache, CacheResult, InMemoryCache};
use crate::internal::client::EventStream;
use crate::internal::gateway::{Event, Intents, UpdatePresence};
use crate::internal::http::Http;
use crate::internal::models::{
    Activity, Channel, Guild, GuildRef, Member, Message, Role, Snowflake, Status, User, VoiceState,
};

// ---- Python object as the Rust cache ---------------------------------------------

// Missing methods use the default behaviour. Exceptions are reported to ``sys.unraisablehook`` and
// treated as if nothing was cached.
pub struct PyCache(pub Py<PyAny>);

impl PyCache {
    async fn invoke<T: Send>(
        &self,
        method: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> PyResult<Bound<'py, PyTuple>> + Send,
        convert: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T> + Send,
    ) -> Option<T> {
        let result = call_python(&self.0, method, args, convert).await;
        result.unwrap_or_else(|error: PyErr| {
            Python::attach(|py| error.write_unraisable(py, Some(self.0.bind(py))));
            None
        })
    }

    async fn query<T>(&self, method: &str, ids: &[Snowflake]) -> T
    where
        T: Default + Send + for<'a, 'py> FromPyObject<'a, 'py>,
    {
        self.invoke(
            method,
            |py| PyTuple::new(py, ids.iter().map(|id| id.0)),
            |value| value.extract().map_err(Into::into),
        )
        .await
        .unwrap_or_default()
    }

    pub(super) async fn get_component_data(
        &self,
        custom_id: &str,
        message_id: Snowflake,
    ) -> Option<Py<PyAny>> {
        self.invoke(
            "get_component_data",
            |py| (custom_id, message_id.0).into_pyobject(py),
            |value| Ok(value.unbind()),
        )
        .await
    }
}

// Gets an object from the client's cache if it is a Python object whose method is not asynchronous.
// The native cache is used by the Rust methods.
pub(super) fn cached_now<'py>(
    py: Python<'py>,
    http: Option<&Http>,
    method: &str,
    ids: &[Option<Snowflake>],
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(ids) = ids.iter().copied().collect::<Option<Vec<_>>>() else {
        return Ok(None);
    };
    let Some(cache) = http.and_then(Http::cache) else {
        return Ok(None);
    };
    let cache: &dyn std::any::Any = &*cache;
    let Some(PyCache(cache)) = cache.downcast_ref() else {
        return Ok(None);
    };
    let cache = cache.bind(py);
    Ok(call_now(cache, method, &ids).unwrap_or_else(|error| {
        error.write_unraisable(py, Some(cache));
        None
    }))
}

fn call_now<'py>(
    cache: &Bound<'py, PyAny>,
    method: &str,
    ids: &[Snowflake],
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = cache.py();
    let Some(method) = cache.getattr_opt(method)? else {
        return Ok(None);
    };
    let inspect = py.import("inspect")?;
    let is = |check: &str, value: &Bound<'py, PyAny>| -> PyResult<bool> {
        inspect.call_method1(check, (value,))?.is_truthy()
    };
    if is("iscoroutinefunction", &method)? {
        return Ok(None);
    }
    let value = method.call1(PyTuple::new(py, ids.iter().map(|id| id.0))?)?;
    if is("isawaitable", &value)? {
        if is("iscoroutine", &value)? {
            value.call_method0("close")?;
        }
        return Ok(None);
    }
    Ok((!value.is_none()).then_some(value))
}

impl Cache for PyCache {
    fn update<'a>(&'a self, event: &'a Event) -> CacheResult<'a, ()> {
        CacheResult::pending(async move {
            self.invoke(
                "update",
                |py| event_to_py(py, event).and_then(|args| args.into_pyobject(py)),
                |_| Ok(()),
            )
            .await;
        })
    }

    fn current_user(&self) -> CacheResult<'_, Option<User>> {
        CacheResult::pending(self.query("current_user", &[]))
    }
    fn user(&self, user_id: Snowflake) -> CacheResult<'_, Option<User>> {
        CacheResult::pending(async move { self.query("user", &[user_id]).await })
    }
    fn guild(&self, guild_id: Snowflake) -> CacheResult<'_, Option<Guild>> {
        CacheResult::pending(async move { self.query("guild", &[guild_id]).await })
    }
    fn guild_ids(&self) -> CacheResult<'_, Vec<Snowflake>> {
        CacheResult::pending(self.query("guild_ids", &[]))
    }
    fn channel(&self, channel_id: Snowflake) -> CacheResult<'_, Option<Channel>> {
        CacheResult::pending(async move { self.query("channel", &[channel_id]).await })
    }
    fn guild_channels(&self, guild_id: Snowflake) -> CacheResult<'_, Vec<Channel>> {
        CacheResult::pending(async move { self.query("guild_channels", &[guild_id]).await })
    }
    fn member(&self, guild_id: Snowflake, user_id: Snowflake) -> CacheResult<'_, Option<Member>> {
        CacheResult::pending(async move { self.query("member", &[guild_id, user_id]).await })
    }
    fn members(&self, guild_id: Snowflake) -> CacheResult<'_, Vec<Member>> {
        CacheResult::pending(async move { self.query("members", &[guild_id]).await })
    }
    fn role(&self, guild_id: Snowflake, role_id: Snowflake) -> CacheResult<'_, Option<Role>> {
        CacheResult::pending(async move { self.query("role", &[guild_id, role_id]).await })
    }
    fn message(&self, message_id: Snowflake) -> CacheResult<'_, Option<Message>> {
        CacheResult::pending(async move { self.query("message", &[message_id]).await })
    }
    fn voice_state(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
    ) -> CacheResult<'_, Option<VoiceState>> {
        CacheResult::pending(async move { self.query("voice_state", &[guild_id, user_id]).await })
    }
    fn voice_states(&self, guild_id: Snowflake) -> CacheResult<'_, Vec<VoiceState>> {
        CacheResult::pending(async move { self.query("voice_states", &[guild_id]).await })
    }

    fn component_data<'a>(
        &'a self,
        custom_id: &'a str,
        message_id: Snowflake,
    ) -> CacheResult<'a, Option<serde_json::Value>> {
        CacheResult::pending(async move {
            self.invoke(
                "get_component_data",
                |py| (custom_id, message_id.0).into_pyobject(py),
                |value| super::convert::py_to_json(&value),
            )
            .await
            .filter(|value| !value.is_null())
        })
    }

    fn set_component_data<'a>(
        &'a self,
        custom_id: &'a str,
        message_id: Snowflake,
        data: serde_json::Value,
    ) -> CacheResult<'a, ()> {
        CacheResult::pending(async move {
            self.invoke(
                "set_component_data",
                |py| (custom_id, message_id.0, data.to_py(py)?).into_pyobject(py),
                |_| Ok(()),
            )
            .await;
        })
    }

    fn remove_component_data<'a>(
        &'a self,
        custom_id: &'a str,
        message_id: Snowflake,
    ) -> CacheResult<'a, ()> {
        CacheResult::pending(async move {
            self.invoke(
                "remove_component_data",
                |py| (custom_id, message_id.0).into_pyobject(py),
                |_| Ok(()),
            )
            .await;
        })
    }

    fn modal_data<'a>(
        &'a self,
        custom_id: &'a str,
        user_id: Snowflake,
    ) -> CacheResult<'a, Option<serde_json::Value>> {
        CacheResult::pending(async move {
            self.invoke(
                "get_modal_data",
                |py| (custom_id, user_id.0).into_pyobject(py),
                |value| super::convert::py_to_json(&value),
            )
            .await
            .filter(|value| !value.is_null())
        })
    }

    fn set_modal_data<'a>(
        &'a self,
        custom_id: &'a str,
        user_id: Snowflake,
        data: serde_json::Value,
    ) -> CacheResult<'a, ()> {
        CacheResult::pending(async move {
            self.invoke(
                "set_modal_data",
                |py| (custom_id, user_id.0, data.to_py(py)?).into_pyobject(py),
                |_| Ok(()),
            )
            .await;
        })
    }
}

// ---- native cache view -----------------------------------------------------------------

/// The built-in cache, which stores data in memory. This is the cache used by a
/// :class:`Client` unless a custom cache is given.
#[pyclass(name = "MemoryCache", module = "rcrd", frozen)]
pub struct PyMemoryCache(DiscordClient);

impl PyMemoryCache {
    fn cache(&self) -> &InMemoryCache {
        let cache: &dyn std::any::Any = self.0.cache();
        cache
            .downcast_ref()
            .expect("MemoryCache wraps the default InMemoryCache")
    }
}

#[pymethods]
impl PyMemoryCache {
    /// Does nothing, as the cache is updated by the client itself. This method exists to
    /// satisfy the :class:`Cache` protocol.
    ///
    /// Parameters
    /// -----------
    /// event: :class:`str`
    ///     The name of the event.
    /// payload: Any
    ///     The data of the event.
    fn update(&self, event: &str, payload: &Bound<'_, PyAny>) {
        let _ = (event, payload);
    }

    /// Returns the current user.
    ///
    /// Returns
    /// --------
    /// :class:`User` | :data:`None`
    ///     The current user, or :data:`None` if it is not cached.
    fn current_user(&self) -> Option<User> {
        self.cache().current_user()
    }
    /// Returns a cached user.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Returns
    /// --------
    /// :class:`User` | :data:`None`
    ///     The user, or :data:`None` if it is not cached.
    fn user(&self, user_id: Snowflake) -> Option<User> {
        self.cache().user(user_id)
    }
    /// Returns a cached guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    ///
    /// Returns
    /// --------
    /// :class:`Guild` | :data:`None`
    ///     The guild, or :data:`None` if it is not cached.
    fn guild(&self, guild_id: Snowflake) -> Option<Guild> {
        self.cache().guild(guild_id)
    }
    /// Returns the IDs of the cached guilds.
    ///
    /// Returns
    /// --------
    /// list[:class:`int`]
    ///     The IDs of the guilds.
    fn guild_ids(&self) -> Vec<u64> {
        self.cache()
            .guild_ids()
            .into_iter()
            .map(|id| id.0)
            .collect()
    }
    /// Returns a cached channel or thread.
    ///
    /// Parameters
    /// -----------
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the channel.
    ///
    /// Returns
    /// --------
    /// :class:`Channel` | :data:`None`
    ///     The channel, or :data:`None` if it is not cached.
    fn channel<'py>(&self, py: Python<'py>, channel_id: Snowflake) -> PyResult<Bound<'py, PyAny>> {
        self.cache().channel(channel_id).to_py(py)
    }
    /// Returns the cached channels and threads of a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    ///
    /// Returns
    /// --------
    /// list[:class:`Channel`]
    ///     The channels and threads of the guild.
    fn guild_channels<'py>(
        &self,
        py: Python<'py>,
        guild_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.cache().guild_channels(guild_id).to_py(py)
    }
    /// Returns a cached member of a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Returns
    /// --------
    /// :class:`Member` | :data:`None`
    ///     The member, or :data:`None` if it is not cached.
    fn member(&self, guild_id: Snowflake, user_id: Snowflake) -> Option<Member> {
        self.cache().member(guild_id, user_id)
    }
    /// Returns the cached members of a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    ///
    /// Returns
    /// --------
    /// list[:class:`Member`]
    ///     The members of the guild.
    fn members(&self, guild_id: Snowflake) -> Vec<Member> {
        self.cache().members(guild_id)
    }
    /// Returns a cached role of a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    /// role_id: :class:`SnowflakeLike`
    ///     The ID of the role.
    ///
    /// Returns
    /// --------
    /// :class:`Role` | :data:`None`
    ///     The role, or :data:`None` if it is not cached.
    fn role(&self, guild_id: Snowflake, role_id: Snowflake) -> Option<Role> {
        self.cache().role(guild_id, role_id)
    }
    /// Returns a cached message.
    ///
    /// Parameters
    /// -----------
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    ///
    /// Returns
    /// --------
    /// :class:`Message` | :data:`None`
    ///     The message, or :data:`None` if it is not cached.
    fn message(&self, message_id: Snowflake) -> Option<Message> {
        self.cache().message(message_id)
    }
    /// Returns the cached voice state of a member.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Returns
    /// --------
    /// :class:`VoiceState` | :data:`None`
    ///     The voice state, or :data:`None` if it is not cached.
    fn voice_state(&self, guild_id: Snowflake, user_id: Snowflake) -> Option<VoiceState> {
        self.cache().voice_state(guild_id, user_id)
    }
    /// Returns the cached voice states of a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    ///
    /// Returns
    /// --------
    /// list[:class:`VoiceState`]
    ///     The voice states of the guild.
    fn voice_states(&self, guild_id: Snowflake) -> Vec<VoiceState> {
        self.cache().voice_states(guild_id)
    }
    /// Returns the data stored for a component of a message.
    fn get_component_data<'py>(
        &self,
        py: Python<'py>,
        custom_id: &str,
        message_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.cache().component_data(custom_id, message_id).to_py(py)
    }
    /// Stores data for a component of a message.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the component.
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    /// data: Any
    ///     The data to store.
    fn set_component_data(
        &self,
        custom_id: &str,
        message_id: Snowflake,
        data: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.cache()
            .set_component_data(custom_id, message_id, super::convert::py_to_json(data)?);
        Ok(())
    }
    /// Removes the data stored for a component of a message.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the component.
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    fn remove_component_data(&self, custom_id: &str, message_id: Snowflake) {
        self.cache().remove_component_data(custom_id, message_id);
    }
    /// Returns the data stored for the modal a user has open.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the modal.
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Returns
    /// --------
    /// Any
    ///     The stored data, or :data:`None` if there is none.
    fn get_modal_data<'py>(
        &self,
        py: Python<'py>,
        custom_id: &str,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.cache().modal_data(custom_id, user_id).to_py(py)
    }
    /// Stores data for the modal a user has open. This replaces the data of their previous modal.
    ///
    /// Parameters
    /// -----------
    /// custom_id: :class:`str`
    ///     The custom ID of the modal.
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// data: Any
    ///     The data to store.
    fn set_modal_data(
        &self,
        custom_id: &str,
        user_id: Snowflake,
        data: &Bound<'_, PyAny>,
    ) -> PyResult<()> {
        self.cache()
            .set_modal_data(custom_id, user_id, super::convert::py_to_json(data)?);
        Ok(())
    }
}

// ---- gateway client -----------------------------------------------------------------------

/// Represents the connection to the gateway.
///
/// Most users should use :class:`Client` instead, which uses this class internally.
#[pyclass(name = "GatewayClient", module = "rcrd", frozen)]
pub struct PyGatewayClient {
    client: DiscordClient,
    events: Arc<Mutex<Option<EventStream>>>,
    cache: Option<Py<PyAny>>,
}

#[pymethods]
impl PyGatewayClient {
    /// Creates a client. No connection is made until :meth:`start` is called.
    ///
    /// Parameters
    /// -----------
    /// token: :class:`str`
    ///     The bot token.
    /// intents: :class:`Intents` | :class:`int`
    ///     The gateway intents to subscribe to.
    /// cache: Any | :data:`None`
    ///     The cache to use. Defaults to :class:`MemoryCache`.
    /// http: :class:`Http` | :data:`None`
    ///     The HTTP client to use. A new one is created if this is not given.
    /// shard_count: :class:`int` | :data:`None`
    ///     The number of shards to use. Defaults to the number recommended by Discord.
    /// compress: :class:`bool` | :data:`None`
    ///     Whether to receive compressed gateway messages.
    /// large_threshold: :class:`int` | :data:`None`
    ///     The number of members above which a guild no longer sends its offline members,
    ///     between 50 and 250.
    #[new]
    #[pyo3(signature = (token, intents, *, cache = None, http = None, rate_limiter = None, shard_count = None, compress = None, large_threshold = None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        token: String,
        intents: Intents,
        cache: Option<Py<PyAny>>,
        http: Option<PyHttp>,
        rate_limiter: Option<Bound<'_, PyAny>>,
        shard_count: Option<u32>,
        compress: Option<bool>,
        large_threshold: Option<u8>,
    ) -> Self {
        let mut builder = DiscordClient::builder(token).intents(intents);
        if let Some(cache) = &cache {
            builder = builder.cache(PyCache(Python::attach(|py| cache.clone_ref(py))));
        }
        if let Some(http) = http {
            builder = builder.http(http.0);
        }
        if let Some(limiter) = rate_limiter {
            builder = builder.rate_limiter(to_limiter(&limiter));
        }
        if let Some(shards) = shard_count {
            builder = builder.shard_count(shards);
        }
        if let Some(compress) = compress {
            builder = builder.compress(compress);
        }
        if let Some(threshold) = large_threshold {
            builder = builder.large_threshold(threshold);
        }
        Self {
            client: builder.build(),
            events: Arc::default(),
            cache,
        }
    }

    /// :class:`Http`: The HTTP client used by the gateway client.
    #[getter]
    fn http(&self) -> PyHttp {
        PyHttp(self.client.http().clone())
    }

    /// Any: The cache used by the client. This is a :class:`MemoryCache` unless a custom cache
    /// was given.
    #[getter]
    fn cache(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        match &self.cache {
            Some(cache) => Ok(cache.clone_ref(py)),
            None => Ok(Py::new(py, PyMemoryCache(self.client.clone()))?.into_any()),
        }
    }

    /// :class:`User` | :data:`None`: The current user. This is :data:`None` until the client has logged
    /// in.
    #[getter]
    fn authenticated_user(&self) -> Option<User> {
        self.client.user()
    }

    /// :class:`int` | :data:`None`: The ID of the current user. This is :data:`None` until the client
    /// has logged in.
    #[getter]
    fn user_id(&self) -> Option<u64> {
        self.client.current_user_id().map(|id| id.0)
    }

    /// :class:`bool`: Whether the connection is ready.
    #[getter]
    fn is_ready(&self) -> bool {
        self.client.is_ready()
    }

    /// |coro|
    ///
    /// Logs in without connecting to the gateway.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Logging in failed.
    ///
    /// Returns
    /// --------
    /// :class:`User`
    ///     The current user.
    fn login<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let client = self.client.clone();
        awaitable(py, async move { client.login().await })
    }

    /// Creates a reference to a guild that only holds its ID.
    /// This does not make a request, so the guild is not checked.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    ///
    /// Returns
    /// --------
    /// :class:`GuildRef`
    ///     The reference to the guild.
    fn guild(&self, guild_id: Snowflake) -> GuildRef {
        self.client.guild(guild_id)
    }

    /// |coro|
    ///
    /// Returns the current user from the cache.
    ///
    /// Returns
    /// --------
    /// :class:`User` | :data:`None`
    ///     The current user, or :data:`None` if it is not cached.
    fn get_user<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let client = self.client.clone();
        awaitable(py, async move { Ok(client.cache().current_user().await) })
    }

    /// |coro|
    ///
    /// Connects every shard to the gateway.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the gateway information failed.
    fn start<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let client = self.client.clone();
        let events = self.events.clone();
        let locals = pyo3_async_runtimes::tokio::get_current_locals(py)?;
        awaitable(py, async move {
            let stream = client
                .start_with_dispatch(move |dispatch| {
                    tokio::spawn(pyo3_async_runtimes::tokio::scope(locals, dispatch));
                })
                .await?;
            *events.lock().await = Some(stream);
            Ok(())
        })
    }

    /// |coro|
    ///
    /// Waits for the next event.
    ///
    /// Returns
    /// --------
    /// tuple[:class:`str`, Any, :class:`int`] | :data:`None`
    ///     The name, data and shard ID of the event, or :data:`None` if every shard has
    ///     stopped.
    fn next_event<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let events = self.events.clone();
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let mut guard = events.lock().await;
            let stream = guard
                .as_mut()
                .ok_or_else(|| PyRuntimeError::new_err("the client was not started"))?;
            let Some((shard, event)) = stream.recv().await else {
                return Python::attach(|py| Ok(py.None()));
            };
            drop(guard);
            Python::attach(|py| {
                let (name, payload) = event_to_py(py, &event)?;
                Ok((name, payload, shard)
                    .into_pyobject(py)?
                    .into_any()
                    .unbind())
            })
        })
    }

    /// Changes the client's presence.
    ///
    /// Parameters
    /// -----------
    /// status: :class:`Status` | :class:`str`
    ///     The status to show.
    /// activity: :class:`Activity` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The activity to show.
    /// afk: :class:`bool`
    ///     Whether the client is AFK.
    /// since: :class:`int` | :data:`None`
    ///     When the client went idle, in Unix milliseconds.
    #[pyo3(signature = (status = Status::Online, *, activity = None, afk = false, since = None))]
    fn update_presence(
        &self,
        status: Status,
        activity: Option<Json<Activity>>,
        afk: bool,
        since: Option<u64>,
    ) -> PyResult<()> {
        let presence = UpdatePresence {
            since,
            activities: json(activity).into_iter().collect(),
            status,
            afk,
        };
        Ok(self.client.update_presence(presence)?)
    }

    /// list[:class:`VoiceConnection` | :class:`VoiceProtocol`]: The client's voice connections. These
    /// are the same objects that were returned by ``connect()``.
    #[cfg(feature = "voice")]
    #[getter]
    fn voice_connections<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, PyAny>>> {
        super::voice::voice_connections(py, &self.client)
    }

    /// Closes every shard and voice connection.
    fn close(&self) {
        self.client.shutdown();
    }
}

impl ToPy for Py<PyAny> {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(self.bind(py).clone())
    }
}

init_doc! {
    GatewayClient
    /// Creates a client. No connection is made until :meth:`start` is called.
    ///
    /// Parameters
    /// -----------
    /// token: :class:`str`
    ///     The bot token.
    /// intents: :class:`Intents` | :class:`int`
    ///     The gateway intents to subscribe to.
    /// cache: Any | :data:`None`
    ///     The cache to use. Defaults to :class:`MemoryCache`.
    /// http: :class:`Http` | :data:`None`
    ///     The HTTP client to use. A new one is created if this is not given.
    /// shard_count: :class:`int` | :data:`None`
    ///     The number of shards to use. Defaults to the number recommended by Discord.
    /// compress: :class:`bool` | :data:`None`
    ///     Whether to receive compressed gateway messages.
    /// large_threshold: :class:`int` | :data:`None`
    ///     The number of members above which a guild no longer sends its offline members,
    ///     between 50 and 250.
}

stubs! {
    "" => r#"
class MemoryCache:
    def update(self, event: str, payload: Any) -> None: ...
    def current_user(self) -> User | None: ...
    def user(self, user_id: SnowflakeLike) -> User | None: ...
    def guild(self, guild_id: SnowflakeLike) -> Guild | None: ...
    def guild_ids(self) -> list[int]: ...
    def channel(self, channel_id: SnowflakeLike) -> Channel | None: ...
    def guild_channels(self, guild_id: SnowflakeLike) -> list[Channel]: ...
    def member(self, guild_id: SnowflakeLike, user_id: SnowflakeLike) -> Member | None: ...
    def members(self, guild_id: SnowflakeLike) -> list[Member]: ...
    def role(self, guild_id: SnowflakeLike, role_id: SnowflakeLike) -> Role | None: ...
    def message(self, message_id: SnowflakeLike) -> Message | None: ...
    def voice_state(self, guild_id: SnowflakeLike, user_id: SnowflakeLike) -> VoiceState | None: ...
    def voice_states(self, guild_id: SnowflakeLike) -> list[VoiceState]: ...
    def get_component_data(self, custom_id: str, message_id: SnowflakeLike) -> Any: ...
    def set_component_data(self, custom_id: str, message_id: SnowflakeLike, data: Any) -> None: ...
    def remove_component_data(self, custom_id: str, message_id: SnowflakeLike) -> None: ...
    def get_modal_data(self, custom_id: str, user_id: SnowflakeLike) -> Any: ...
    def set_modal_data(self, custom_id: str, user_id: SnowflakeLike, data: Any) -> None: ...

class GatewayClient:
    def __init__(
        self,
        token: str,
        intents: Intents | int,
        *,
        cache: Any | None = None,
        http: Http | None = None,
        rate_limiter: RateLimiter | None = None,
        shard_count: int | None = None,
        compress: bool | None = None,
        large_threshold: int | None = None,
    ) -> None: ...
    @property
    def http(self) -> Http: ...
    @property
    def cache(self) -> Any: ...
    @property
    def authenticated_user(self) -> User | None: ...
    @property
    def user_id(self) -> int | None: ...
    @property
    def is_ready(self) -> bool: ...
    @property
    def voice_connections(self) -> list[VoiceConnection | VoiceProtocol]: ...
    async def login(self) -> User: ...
    def guild(self, guild_id: SnowflakeLike) -> GuildRef: ...
    async def get_user(self) -> User | None: ...
    async def start(self) -> None: ...
    async def next_event(self) -> tuple[str, Any, int] | None: ...
    def update_presence(self, status: Status | str = ..., *, activity: Activity | Mapping[str, Any] | None = None, afk: bool = False, since: int | None = None) -> None: ...
    def close(self) -> None: ...
"#,
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyMemoryCache>()?;
    module.add_class::<PyGatewayClient>()?;
    Ok(())
}
