//! `rcrd.GatewayClient` (the native connection the Python `Client` drives),
//! the cache bridge, and the native cache view.

use std::sync::Arc;

use pyo3::exceptions::{PyAttributeError, PyRuntimeError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyTuple;
use tokio::sync::Mutex;

use super::convert::{Json, ToPy, awaitable, json};
use super::event::event_to_py;
use super::http::PyHttp;
use super::stubs::{init_doc, stubs};
use crate::internal::DiscordClient;
use crate::internal::cache::{Cache, CacheResult, InMemoryCache};
use crate::internal::client::EventStream;
use crate::internal::gateway::{Event, Intents, UpdatePresence};
use crate::internal::models::{
    Activity, Channel, Guild, GuildRef, Member, Message, Role, Snowflake, Status, User, VoiceState,
};

// ---- Python object as the Rust cache ---------------------------------------------

/// A cache that is implemented in Python.
///
/// Missing methods use the default behaviour. Exceptions are reported to ``sys.unraisablehook`` and
/// treated as if nothing was cached.
pub struct PyCache(pub Py<PyAny>);

/// The Python function that calls the methods of a cache.
static CACHE_CALLBACK: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

/// Returns the Python function that calls the methods of a cache.
fn cache_callback(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    let callback = CACHE_CALLBACK.get_or_try_init(py, || {
        let module = PyModule::from_code(
            py,
            cr#"
from inspect import isawaitable

async def invoke(callback, args):
    value = callback(*args)
    if isawaitable(value):
        return await value
    return value
"#,
            c"<rcrd cache>",
            c"_rcrd_cache",
        )?;
        Ok::<_, PyErr>(module.getattr("invoke")?.unbind())
    })?;
    Ok(callback.bind(py))
}

impl PyCache {
    /// Calls a method of the cache and waits for its result. Returns :data:`None` if the method is
    /// missing or fails.
    async fn invoke<T: Send>(
        &self,
        method: &str,
        args: impl for<'py> FnOnce(Python<'py>) -> PyResult<Bound<'py, PyTuple>> + Send,
        convert: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T> + Send,
    ) -> Option<T> {
        let result = async {
            let pending = Python::attach(|py| {
                let callback = match self.0.bind(py).getattr(method) {
                    Ok(callback) => callback,
                    Err(error) if error.is_instance_of::<PyAttributeError>(py) => return Ok(None),
                    Err(error) => return Err(error),
                };
                let args = args(py)?;
                if let Ok(locals) = pyo3_async_runtimes::tokio::get_current_locals(py) {
                    // Call on the Python loop so even a regular function can
                    // create a loop-bound Future and return it.
                    let coroutine = cache_callback(py)?.call1((callback, args))?;
                    let future =
                        pyo3_async_runtimes::into_future_with_locals(&locals, coroutine.clone());
                    if future.is_err() {
                        coroutine.call_method0("close")?;
                    }
                    Ok(Some(Err(future?)))
                } else {
                    let value = callback.call1(args)?;
                    let inspect = py.import("inspect")?;
                    if inspect
                        .call_method1("isawaitable", (&value,))?
                        .is_truthy()?
                    {
                        if inspect
                            .call_method1("iscoroutine", (&value,))?
                            .is_truthy()?
                        {
                            value.call_method0("close")?;
                        }
                        return Err(PyRuntimeError::new_err(
                            "an async cache callback needs a running Python event loop",
                        ));
                    }
                    Ok(Some(Ok(value.unbind())))
                }
            })?;
            let value = match pending {
                Some(Ok(value)) => value,
                Some(Err(future)) => future.await?,
                None => return Ok(None),
            };
            Python::attach(|py| convert(value.into_bound(py)).map(Some))
        }
        .await;

        result.unwrap_or_else(|error: PyErr| {
            Python::attach(|py| error.write_unraisable(py, Some(self.0.bind(py))));
            None
        })
    }

    /// Calls a method of the cache and converts its result.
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

    /// Returns the data stored for the component on the specified message.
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

impl Cache for PyCache {
    /// Updates the cache with a gateway event.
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

    /// Returns the current user, if it is cached.
    fn current_user(&self) -> CacheResult<'_, Option<User>> {
        CacheResult::pending(self.query("current_user", &[]))
    }
    /// Returns a cached user.
    fn user(&self, user_id: Snowflake) -> CacheResult<'_, Option<User>> {
        CacheResult::pending(async move { self.query("user", &[user_id]).await })
    }
    /// Returns a cached guild.
    fn guild(&self, guild_id: Snowflake) -> CacheResult<'_, Option<Guild>> {
        CacheResult::pending(async move { self.query("guild", &[guild_id]).await })
    }
    /// Returns the IDs of the cached guilds.
    fn guild_ids(&self) -> CacheResult<'_, Vec<Snowflake>> {
        CacheResult::pending(self.query("guild_ids", &[]))
    }
    /// Returns a cached channel or thread.
    fn channel(&self, channel_id: Snowflake) -> CacheResult<'_, Option<Channel>> {
        CacheResult::pending(async move { self.query("channel", &[channel_id]).await })
    }
    /// Returns the cached channels and threads of a guild.
    fn guild_channels(&self, guild_id: Snowflake) -> CacheResult<'_, Vec<Channel>> {
        CacheResult::pending(async move { self.query("guild_channels", &[guild_id]).await })
    }
    /// Returns a cached member of a guild.
    fn member(&self, guild_id: Snowflake, user_id: Snowflake) -> CacheResult<'_, Option<Member>> {
        CacheResult::pending(async move { self.query("member", &[guild_id, user_id]).await })
    }
    /// Returns the cached members of a guild.
    fn members(&self, guild_id: Snowflake) -> CacheResult<'_, Vec<Member>> {
        CacheResult::pending(async move { self.query("members", &[guild_id]).await })
    }
    /// Returns a cached role of a guild.
    fn role(&self, guild_id: Snowflake, role_id: Snowflake) -> CacheResult<'_, Option<Role>> {
        CacheResult::pending(async move { self.query("role", &[guild_id, role_id]).await })
    }
    /// Returns a cached message.
    fn message(&self, message_id: Snowflake) -> CacheResult<'_, Option<Message>> {
        CacheResult::pending(async move { self.query("message", &[message_id]).await })
    }
    /// Returns the cached voice state of a member.
    fn voice_state(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
    ) -> CacheResult<'_, Option<VoiceState>> {
        CacheResult::pending(async move { self.query("voice_state", &[guild_id, user_id]).await })
    }
    /// Returns the cached voice states of a guild.
    fn voice_states(&self, guild_id: Snowflake) -> CacheResult<'_, Vec<VoiceState>> {
        CacheResult::pending(async move { self.query("voice_states", &[guild_id]).await })
    }

    /// Returns the data stored for a component of a message.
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

    /// Stores data for a component of a message.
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

    /// Removes the data stored for a component of a message.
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
}

// ---- native cache view -----------------------------------------------------------------

/// The built-in cache, which stores data in memory. This is the cache used by a
/// :class:``Client`` unless a custom cache is given.
#[pyclass(name = "MemoryCache", module = "rcrd", frozen)]
pub struct PyMemoryCache(DiscordClient);

impl PyMemoryCache {
    /// Returns the cache of the client.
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
}

// ---- gateway client -----------------------------------------------------------------------

/// Represents the connection to the gateway.
///
/// Most users should use :class:``Client`` instead, which uses this class internally.
#[pyclass(name = "GatewayClient", module = "rcrd", frozen)]
pub struct PyGatewayClient {
    /// The client that is connected to the gateway.
    client: DiscordClient,
    /// The events received by the client.
    events: Arc<Mutex<Option<EventStream>>>,
    /// The custom cache, if one was given.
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
    #[pyo3(signature = (token, intents, *, cache = None, http = None, shard_count = None, compress = None, large_threshold = None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        token: String,
        intents: Intents,
        cache: Option<Py<PyAny>>,
        http: Option<PyHttp>,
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

    /// Closes every shard and voice connection.
    fn close(&self) {
        self.client.shutdown();
    }
}

impl ToPy for Py<PyAny> {
    /// Converts the value to a Python object.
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

class GatewayClient:
    def __init__(
        self,
        token: str,
        intents: Intents | int,
        *,
        cache: Any | None = None,
        http: Http | None = None,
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
    async def login(self) -> User: ...
    def guild(self, guild_id: SnowflakeLike) -> GuildRef: ...
    async def get_user(self) -> User | None: ...
    async def start(self) -> None: ...
    async def next_event(self) -> tuple[str, Any, int] | None: ...
    def update_presence(self, status: Status | str = ..., *, activity: Activity | Mapping[str, Any] | None = None, afk: bool = False, since: int | None = None) -> None: ...
    def close(self) -> None: ...
"#,
}

/// Adds the classes and functions to the native Python module.
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyMemoryCache>()?;
    module.add_class::<PyGatewayClient>()?;
    Ok(())
}
