//! `rcrd.Http` (the REST client) and `rcrd.File` (uploads).

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use pyo3::PyTypeInfo;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyList, PyString, PyTuple};
use serde_json::Value;

use super::convert::{Json, Maybe, awaitable, json, json_null, py_to_json};
use super::ratelimit::{from_limiter, to_limiter};
use super::stubs::{init_doc, stubs};
use crate::internal::http::{
    FileUpload, GetCurrentUserGuilds, Http, Method, ModifyCurrentApplication, ModifyCurrentUser,
    Request,
};
use crate::internal::models::{
    ApplicationCommandPermission, CommandDefinition, EventWebhooksStatus, InstallParams,
    RoleConnection, RoleConnectionMetadata, Snowflake,
};

/// Represents the HTTP client that makes requests to Discord.
///
/// Objects fetched with the client can make requests themselves.
#[pyclass(name = "Http", module = "rcrd", frozen, from_py_object)]
#[derive(Clone)]
pub struct PyHttp(pub Http);

#[pymethods]
impl PyHttp {
    /// Creates an HTTP client.
    ///
    /// Parameters
    /// -----------
    /// token: :class:`str` | :data:`None`
    ///     The bot token. Only requests that do not require authentication will work
    ///     without one.
    /// rate_limiter: :class:`RateLimiter` | :data:`None`
    ///     The rate limiter to use. Defaults to a :class:`MemoryRateLimiter`.
    /// base_url: :class:`str` | :data:`None`
    ///     The base URL of requests, for example to use a proxy or to test the client. The token
    ///     is sent to it. Defaults to the API of Discord.
    /// timeout: :class:`float`
    ///     The number of seconds to wait for the response of a request.
    /// max_retries: :class:`int`
    ///     How many times a request is sent again after it fails. Requests that create something are
    ///     only sent again if Discord cannot have received them, so that nothing is created twice.
    ///
    /// Raises
    /// -------
    /// ValueError
    ///     The token has characters that cannot be sent, or the timeout is not a positive number.
    #[new]
    #[pyo3(signature = (token = None, *, rate_limiter = None, base_url = None, timeout = 30.0, max_retries = 3))]
    fn new(
        token: Option<String>,
        rate_limiter: Option<Bound<'_, PyAny>>,
        base_url: Option<String>,
        timeout: f64,
        max_retries: u32,
    ) -> PyResult<Self> {
        let timeout = Duration::try_from_secs_f64(timeout)
            .ok()
            .filter(|timeout| !timeout.is_zero())
            .ok_or_else(|| PyValueError::new_err("timeout must be a positive number"))?;
        let http = Http::builder()
            .maybe_token(token)
            .maybe_rate_limiter(rate_limiter.as_ref().map(to_limiter))
            .maybe_base_url(base_url)
            .timeout(timeout)
            .max_retries(max_retries)
            .build();
        http.check_token()?;
        Ok(Self(http))
    }

    /// :class:`str`: The base URL of requests.
    #[getter]
    fn base_url(&self) -> &str {
        self.0.base_url()
    }

    /// |coro|
    ///
    /// Makes a request to a route of the API, for example one that the library does not have a
    /// method for. It uses the same rate limits and exceptions as every other request.
    ///
    /// Parameters
    /// -----------
    /// method: :class:`str`
    ///     The HTTP method, such as ``"PATCH"``.
    /// path: :class:`str`
    ///     The path of the route without the version of the API, such as ``"/channels/123"``.
    /// json: Any
    ///     The body of the request. In a dictionary, :data:`None` is sent as ``null``, which removes
    ///     a value. No body is sent if this is :data:`None`.
    /// query: Mapping[:class:`str`, Any] | :data:`None`
    ///     The query parameters. The ones that are :data:`None` are left out, and a list is sent as
    ///     one parameter for each item.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to upload.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    /// retry: :class:`bool` | :data:`None`
    ///     Whether to send the request again after a timeout or a server error, when Discord might
    ///     already have received it. Defaults to :data:`True`, except for ``POST``.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     The request failed.
    /// ValueError
    ///     The method, the path or a value is not valid.
    ///
    /// Returns
    /// --------
    /// Any
    ///     The JSON data of the response, where IDs are strings, or :data:`None` if it has no body.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (method, path, *, json = None, query = None, files = None, reason = None, retry = None))]
    fn request<'py>(
        &self,
        py: Python<'py>,
        method: &str,
        path: &str,
        json: Option<Bound<'py, PyAny>>,
        query: Option<Bound<'py, PyAny>>,
        files: Option<Vec<PyFile>>,
        reason: Option<String>,
        retry: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let method = method.to_ascii_uppercase();
        if !matches!(&*method, "GET" | "POST" | "PUT" | "PATCH" | "DELETE") {
            return Err(PyValueError::new_err(format!("unknown method {method:?}")));
        }
        if !path.starts_with('/') {
            return Err(PyValueError::new_err("the path must start with a slash"));
        }
        let method = Method::from_bytes(method.as_bytes())
            .map_err(|error| PyValueError::new_err(error.to_string()))?;
        let mut request = Request::new(method, path).reason(reason);
        if let Some(query) = query {
            for item in PyDict::type_object(py)
                .call1((query,))?
                .cast::<PyDict>()?
                .iter()
            {
                let (key, value) = item;
                let key: String = key.extract()?;
                if value.is_instance_of::<PyList>() || value.is_instance_of::<PyTuple>() {
                    for value in value.try_iter()? {
                        request = request.query(&key, query_value(&value?)?);
                    }
                } else if !value.is_none() {
                    request = request.query(&key, query_value(&value)?);
                }
            }
        }
        let files = self::files(files);
        request = match json {
            Some(json) => request.json_with_files(&py_to_json(&json)?, files)?,
            None if files.is_empty() => request,
            None => request.json_with_files(&serde_json::Map::new(), files)?,
        };
        if let Some(retry) = retry {
            request = request.retry(retry);
        }
        if !self.0.has_token() {
            request = request.unauthenticated();
        }
        let http = self.0.clone();
        awaitable(py, async move { http.request::<Value>(request).await })
    }

    /// :class:`RateLimiter`: The rate limiter used by the client.
    #[getter]
    fn rate_limiter(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        from_limiter(py, self.0.rate_limiter())
    }

    /// :class:`bool`: Whether the client has a token.
    #[getter]
    fn has_token(&self) -> bool {
        self.0.has_token()
    }

    /// |coro|
    ///
    /// Fetches the current user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the user failed.
    ///
    /// Returns
    /// --------
    /// :class:`User`
    ///     The current user.
    fn fetch_me<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move { http.get_current_user().await })
    }

    /// |coro|
    ///
    /// Fetches the guilds the current user is in.
    ///
    /// Parameters
    /// -----------
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch guilds whose ID comes before this one.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch guilds whose ID comes after this one.
    /// limit: :class:`int` | :data:`None`
    ///     The number of guilds to fetch, up to 200.
    /// shard: :class:`int` | :data:`None`
    ///     The ID of the shard whose guilds are fetched.
    /// with_counts: :class:`bool` | :data:`None`
    ///     Whether to include the approximate member counts.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the guilds failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`PartialGuild`]
    ///     The guilds that were found.
    #[pyo3(signature = (*, before = None, after = None, limit = None, shard = None, with_counts = None))]
    fn fetch_my_guilds<'py>(
        &self,
        py: Python<'py>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        limit: Option<u16>,
        shard: Option<u32>,
        with_counts: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        let params = GetCurrentUserGuilds {
            before,
            after,
            limit,
            shard,
            with_counts,
        };
        awaitable(
            py,
            async move { http.get_current_user_guilds(&params).await },
        )
    }

    /// |coro|
    ///
    /// Fetches a user.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the user failed.
    ///
    /// Returns
    /// --------
    /// :class:`User`
    ///     The requested user.
    fn fetch_user<'py>(&self, py: Python<'py>, user_id: Snowflake) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move { http.get_user(user_id).await })
    }

    /// |coro|
    ///
    /// Fetches a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    /// with_counts: :class:`bool`
    ///     Whether to include the approximate member counts.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the guild failed.
    ///
    /// Returns
    /// --------
    /// :class:`Guild`
    ///     The requested guild.
    #[pyo3(signature = (guild_id, *, with_counts = true))]
    fn fetch_guild<'py>(
        &self,
        py: Python<'py>,
        guild_id: Snowflake,
        with_counts: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(
            py,
            async move { http.get_guild(guild_id, with_counts).await },
        )
    }

    /// |coro|
    ///
    /// Fetches a channel.
    ///
    /// Parameters
    /// -----------
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the channel.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the channel failed.
    ///
    /// Returns
    /// --------
    /// :class:`Channel`
    ///     The requested channel.
    fn fetch_channel<'py>(
        &self,
        py: Python<'py>,
        channel_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move { http.get_channel(channel_id).await })
    }

    /// |coro|
    ///
    /// Fetches a message.
    ///
    /// Parameters
    /// -----------
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the channel.
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The requested message.
    fn fetch_message<'py>(
        &self,
        py: Python<'py>,
        channel_id: Snowflake,
        message_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.get_channel_message(channel_id, message_id).await
        })
    }

    /// |coro|
    ///
    /// Fetches a member of a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The requested member.
    fn fetch_member<'py>(
        &self,
        py: Python<'py>,
        guild_id: Snowflake,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(
            py,
            async move { http.get_guild_member(guild_id, user_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches a role of a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    /// role_id: :class:`SnowflakeLike`
    ///     The ID of the role.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the role failed.
    ///
    /// Returns
    /// --------
    /// :class:`Role`
    ///     The requested role.
    fn fetch_role<'py>(
        &self,
        py: Python<'py>,
        guild_id: Snowflake,
        role_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(
            py,
            async move { http.get_guild_role(guild_id, role_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches a webhook.
    ///
    /// Parameters
    /// -----------
    /// webhook_id: :class:`SnowflakeLike`
    ///     The ID of the webhook.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the webhook failed.
    ///
    /// Returns
    /// --------
    /// :class:`Webhook`
    ///     The requested webhook.
    fn fetch_webhook<'py>(
        &self,
        py: Python<'py>,
        webhook_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move { http.get_webhook(webhook_id).await })
    }

    /// |coro|
    ///
    /// Fetches a webhook by its URL. This does not require a bot token.
    ///
    /// Parameters
    /// -----------
    /// url: :class:`str`
    ///     The URL of the webhook.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the webhook failed.
    ///
    /// Returns
    /// --------
    /// :class:`Webhook`
    ///     The requested webhook.
    fn webhook_from_url<'py>(&self, py: Python<'py>, url: String) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move { http.webhook_from_url(&url).await })
    }

    /// |coro|
    ///
    /// Opens a direct message with a user, or returns the existing one.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Opening the direct message failed.
    ///
    /// Returns
    /// --------
    /// :class:`DMChannel`
    ///     The direct message channel.
    fn create_dm<'py>(&self, py: Python<'py>, user_id: Snowflake) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move { http.create_dm(user_id).await })
    }

    /// |coro|
    ///
    /// Fetches the profile the application stores for a user.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// provider_issued_user_id: :class:`str`
    ///     The ID the identity provider issued to the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the profile failed.
    ///
    /// Returns
    /// --------
    /// :class:`ApplicationIdentityProfile`
    ///     The requested profile.
    fn fetch_application_identity_profile<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        provider_issued_user_id: String,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.get_application_identity_profile(user_id, &provider_issued_user_id)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the commands that are registered on Discord.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the guild the command is registered to, or :data:`None` for global
    ///     commands.
    /// with_localizations: :class:`bool`
    ///     Whether to include the translations of names and descriptions.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the commands failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`ApplicationCommand`]
    ///     The registered commands.
    #[pyo3(signature = (*, guild_id = None, with_localizations = false))]
    fn fetch_commands<'py>(
        &self,
        py: Python<'py>,
        guild_id: Option<Snowflake>,
        with_localizations: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.get_application_commands(guild_id, with_localizations)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches a command.
    ///
    /// Parameters
    /// -----------
    /// command_id: :class:`SnowflakeLike`
    ///     The ID of the command.
    /// guild_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the guild the command is registered to, or :data:`None` for global
    ///     commands.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the command failed.
    ///
    /// Returns
    /// --------
    /// :class:`ApplicationCommand`
    ///     The requested command.
    #[pyo3(signature = (command_id, *, guild_id = None))]
    fn fetch_command<'py>(
        &self,
        py: Python<'py>,
        command_id: Snowflake,
        guild_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.get_application_command(command_id, guild_id).await
        })
    }

    /// |coro|
    ///
    /// Registers a command. A command with the same type and name is replaced.
    ///
    /// Parameters
    /// -----------
    /// command: Mapping[:class:`str`, Any]
    ///     The command, in Discord's format.
    /// guild_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the guild the command is registered to, or :data:`None` for global
    ///     commands.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Registering the command failed.
    ///
    /// Returns
    /// --------
    /// :class:`ApplicationCommand`
    ///     The registered command.
    #[pyo3(signature = (command, *, guild_id = None))]
    fn create_command<'py>(
        &self,
        py: Python<'py>,
        command: Json<CommandDefinition>,
        guild_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.create_application_command(&command.0, guild_id).await
        })
    }

    /// |coro|
    ///
    /// Deletes a command.
    ///
    /// Parameters
    /// -----------
    /// command_id: :class:`SnowflakeLike`
    ///     The ID of the command.
    /// guild_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the guild the command is registered to, or :data:`None` for global
    ///     commands.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the command failed.
    #[pyo3(signature = (command_id, *, guild_id = None))]
    fn delete_command<'py>(
        &self,
        py: Python<'py>,
        command_id: Snowflake,
        guild_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.delete_application_command(command_id, guild_id).await
        })
    }

    /// |coro|
    ///
    /// Replaces every registered command.
    ///
    /// Commands that are not in the list are deleted, except for the entry point command of
    /// the application.
    ///
    /// Parameters
    /// -----------
    /// commands: Sequence[Mapping[:class:`str`, Any]]
    ///     The commands, in Discord's format.
    /// guild_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the guild the command is registered to, or :data:`None` for global
    ///     commands.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Registering the commands failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`ApplicationCommand`]
    ///     The registered commands.
    #[pyo3(signature = (commands, *, guild_id = None))]
    fn sync_commands<'py>(
        &self,
        py: Python<'py>,
        commands: Json<Vec<CommandDefinition>>,
        guild_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.sync_application_commands(&commands.0, guild_id).await
        })
    }

    /// |coro|
    ///
    /// Fetches the permissions of every command that has any in a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the permissions failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`GuildApplicationCommandPermissions`]
    ///     The permissions of the commands.
    fn fetch_command_permissions<'py>(
        &self,
        py: Python<'py>,
        guild_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        awaitable(py, async move {
            http.get_guild_application_command_permissions(guild_id)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the application of the bot, including its owner or team.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the application failed.
    ///
    /// Returns
    /// --------
    /// :class:`Application`
    ///     The application of the bot.
    fn fetch_application<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_current_application().await })
    }

    /// |coro|
    ///
    /// Edits the application of the bot.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// description: :class:`str`
    ///     The new description.
    /// icon: :class:`str` | :data:`None`
    ///     The new icon, as a data URI.
    /// cover_image: :class:`str` | :data:`None`
    ///     The new cover image, as a data URI.
    /// flags: :class:`int`
    ///     The new flags. Only the ones for intents with limited access can be changed.
    /// tags: Sequence[:class:`str`]
    ///     The tags that describe the application, up to 5.
    /// interactions_endpoint_url: :class:`str` | :data:`None`
    ///     The URL that receives interactions instead of the gateway.
    /// role_connections_verification_url: :class:`str` | :data:`None`
    ///     The URL users open to connect their account for linked roles.
    /// custom_install_url: :class:`str` | :data:`None`
    ///     The URL used to add the application, instead of the default one.
    /// install_params: :class:`InstallParams` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The scopes and permissions the application asks for when it is added.
    /// integration_types_config: Mapping[:class:`str`, Any]
    ///     The settings of each way to install the application, in Discord's format.
    /// event_webhooks_url: :class:`str` | :data:`None`
    ///     The URL that receives webhook events.
    /// event_webhooks_status: :class:`EventWebhooksStatus` | :class:`int`
    ///     Whether webhook events are enabled.
    /// event_webhooks_types: Sequence[:class:`str`]
    ///     The types of webhook events to receive.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the application failed.
    ///
    /// Returns
    /// --------
    /// :class:`Application`
    ///     The edited application.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (*, description = Maybe(None), icon = Maybe(None), cover_image = Maybe(None), flags = Maybe(None), tags = Maybe(None), interactions_endpoint_url = Maybe(None), role_connections_verification_url = Maybe(None), custom_install_url = Maybe(None), install_params = Maybe(None), integration_types_config = Maybe(None), event_webhooks_url = Maybe(None), event_webhooks_status = Maybe(None), event_webhooks_types = Maybe(None)))]
    fn edit_application<'py>(
        &self,
        py: Python<'py>,
        description: Maybe<String>,
        icon: Maybe<Option<String>>,
        cover_image: Maybe<Option<String>>,
        flags: Maybe<u64>,
        tags: Maybe<Vec<String>>,
        interactions_endpoint_url: Maybe<Option<String>>,
        role_connections_verification_url: Maybe<Option<String>>,
        custom_install_url: Maybe<Option<String>>,
        install_params: Maybe<Option<Json<InstallParams>>>,
        integration_types_config: Maybe<Json<Value>>,
        event_webhooks_url: Maybe<Option<String>>,
        event_webhooks_status: Maybe<EventWebhooksStatus>,
        event_webhooks_types: Maybe<Vec<String>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        let params = ModifyCurrentApplication {
            description: description.0,
            icon: icon.0,
            cover_image: cover_image.0,
            flags: flags.0,
            tags: tags.0,
            interactions_endpoint_url: interactions_endpoint_url.0,
            role_connections_verification_url: role_connections_verification_url.0,
            custom_install_url: custom_install_url.0,
            install_params: json_null(install_params),
            integration_types_config: json(integration_types_config.0),
            event_webhooks_url: event_webhooks_url.0,
            event_webhooks_status: event_webhooks_status.0,
            event_webhooks_types: event_webhooks_types.0,
        };
        awaitable(
            py,
            async move { http.modify_current_application(&params).await },
        )
    }

    /// |coro|
    ///
    /// Edits the current user.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    /// Images are given as data URIs.
    ///
    /// Parameters
    /// -----------
    /// username: :class:`str`
    ///     The new username.
    /// avatar: :class:`str` | :data:`None`
    ///     The new avatar.
    /// banner: :class:`str` | :data:`None`
    ///     The new banner.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the user failed.
    ///
    /// Returns
    /// --------
    /// :class:`User`
    ///     The edited user.
    #[pyo3(signature = (*, username = Maybe(None), avatar = Maybe(None), banner = Maybe(None)))]
    fn edit_me<'py>(
        &self,
        py: Python<'py>,
        username: Maybe<String>,
        avatar: Maybe<Option<String>>,
        banner: Maybe<Option<String>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        let params = ModifyCurrentUser {
            username: username.0,
            avatar: avatar.0,
            banner: banner.0,
        };
        awaitable(py, async move { http.modify_current_user(&params).await })
    }

    /// |coro|
    ///
    /// Fetches the emojis of the application, which the bot can use everywhere.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the emojis failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Emoji`]
    ///     The emojis of the application.
    fn fetch_application_emojis<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.list_application_emojis().await })
    }

    /// |coro|
    ///
    /// Fetches an emoji of the application.
    ///
    /// Parameters
    /// -----------
    /// emoji_id: :class:`SnowflakeLike`
    ///     The ID of the emoji.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the emoji failed.
    ///
    /// Returns
    /// --------
    /// :class:`Emoji`
    ///     The requested emoji.
    fn fetch_application_emoji<'py>(
        &self,
        py: Python<'py>,
        emoji_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(
            py,
            async move { http.get_application_emoji(emoji_id).await },
        )
    }

    /// |coro|
    ///
    /// Creates an emoji of the application, which the bot can use everywhere.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the emoji.
    /// image: :class:`str`
    ///     The image, as a data URI.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the emoji failed.
    ///
    /// Returns
    /// --------
    /// :class:`Emoji`
    ///     The created emoji.
    fn create_application_emoji<'py>(
        &self,
        py: Python<'py>,
        name: String,
        image: String,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move {
            http.create_application_emoji(&name, &image).await
        })
    }

    /// |coro|
    ///
    /// Changes the name of an emoji of the application.
    ///
    /// Parameters
    /// -----------
    /// emoji_id: :class:`SnowflakeLike`
    ///     The ID of the emoji.
    /// name: :class:`str`
    ///     The new name.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the emoji failed.
    ///
    /// Returns
    /// --------
    /// :class:`Emoji`
    ///     The edited emoji.
    fn edit_application_emoji<'py>(
        &self,
        py: Python<'py>,
        emoji_id: Snowflake,
        name: String,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move {
            http.modify_application_emoji(emoji_id, &name).await
        })
    }

    /// |coro|
    ///
    /// Deletes an emoji of the application.
    ///
    /// Parameters
    /// -----------
    /// emoji_id: :class:`SnowflakeLike`
    ///     The ID of the emoji.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the emoji failed.
    fn delete_application_emoji<'py>(
        &self,
        py: Python<'py>,
        emoji_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(
            py,
            async move { http.delete_application_emoji(emoji_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches the values of the application that guilds can use as requirements for linked roles.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the values failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`RoleConnectionMetadata`]
    ///     The values of the application.
    fn fetch_role_connection_metadata<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_role_connection_metadata().await })
    }

    /// |coro|
    ///
    /// Replaces the values of the application that guilds can use as requirements for linked roles.
    ///
    /// Parameters
    /// -----------
    /// metadata: Sequence[:class:`RoleConnectionMetadata` | Mapping[:class:`str`, Any]]
    ///     The new values, up to 5.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the values failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`RoleConnectionMetadata`]
    ///     The new values.
    fn edit_role_connection_metadata<'py>(
        &self,
        py: Python<'py>,
        metadata: Json<Vec<RoleConnectionMetadata>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move {
            http.update_role_connection_metadata(&metadata.0).await
        })
    }

    /// |coro|
    ///
    /// Fetches an invite.
    ///
    /// Parameters
    /// -----------
    /// code: :class:`str`
    ///     The code of the invite, which is the end of its URL.
    /// with_counts: :class:`bool`
    ///     Whether to include the approximate member counts.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the invite failed.
    ///
    /// Returns
    /// --------
    /// :class:`Invite`
    ///     The requested invite.
    #[pyo3(signature = (code, *, with_counts = true))]
    fn fetch_invite<'py>(
        &self,
        py: Python<'py>,
        code: String,
        with_counts: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_invite(&code, with_counts).await })
    }

    /// |coro|
    ///
    /// Fetches a guild template.
    ///
    /// Parameters
    /// -----------
    /// code: :class:`str`
    ///     The code of the template, which is the end of its URL.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the template failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildTemplate`
    ///     The requested template.
    fn fetch_template<'py>(&self, py: Python<'py>, code: String) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_guild_template(&code).await })
    }

    /// |coro|
    ///
    /// Fetches a sticker.
    ///
    /// Parameters
    /// -----------
    /// sticker_id: :class:`SnowflakeLike`
    ///     The ID of the sticker.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the sticker failed.
    ///
    /// Returns
    /// --------
    /// :class:`Sticker`
    ///     The requested sticker.
    fn fetch_sticker<'py>(
        &self,
        py: Python<'py>,
        sticker_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_sticker(sticker_id).await })
    }

    /// |coro|
    ///
    /// Fetches the packs of standard stickers.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the packs failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`StickerPack`]
    ///     The packs of standard stickers.
    fn fetch_sticker_packs<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.list_sticker_packs().await })
    }

    /// |coro|
    ///
    /// Fetches a pack of standard stickers.
    ///
    /// Parameters
    /// -----------
    /// pack_id: :class:`SnowflakeLike`
    ///     The ID of the pack.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the pack failed.
    ///
    /// Returns
    /// --------
    /// :class:`StickerPack`
    ///     The requested pack.
    fn fetch_sticker_pack<'py>(
        &self,
        py: Python<'py>,
        pack_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_sticker_pack(pack_id).await })
    }

    /// |coro|
    ///
    /// Fetches the voice regions that can be used in voice channels.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the voice regions failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`VoiceRegion`]
    ///     The voice regions.
    fn fetch_voice_regions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.list_voice_regions().await })
    }

    /// |coro|
    ///
    /// Fetches an activity of the application that is running.
    ///
    /// Parameters
    /// -----------
    /// instance_id: :class:`str`
    ///     The ID of the instance.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the activity failed.
    ///
    /// Returns
    /// --------
    /// :class:`ActivityInstance`
    ///     The requested activity.
    fn fetch_activity_instance<'py>(
        &self,
        py: Python<'py>,
        instance_id: String,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(
            py,
            async move { http.get_activity_instance(&instance_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches the values the user has connected to an application for linked roles.
    ///
    /// This needs an :class:`Http` whose token is ``Bearer`` followed by the access token of a user
    /// with the scope ``role_connections.write``.
    ///
    /// Parameters
    /// -----------
    /// application_id: :class:`SnowflakeLike`
    ///     The ID of the application.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the values failed.
    ///
    /// Returns
    /// --------
    /// :class:`RoleConnection`
    ///     The values of the user.
    fn fetch_role_connection<'py>(
        &self,
        py: Python<'py>,
        application_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(
            py,
            async move { http.get_role_connection(application_id).await },
        )
    }

    /// |coro|
    ///
    /// Replaces the values the user has connected to an application for linked roles.
    ///
    /// This needs an :class:`Http` whose token is ``Bearer`` followed by the access token of a user
    /// with the scope ``role_connections.write``.
    ///
    /// Parameters
    /// -----------
    /// application_id: :class:`SnowflakeLike`
    ///     The ID of the application.
    /// platform_name: :class:`str` | :data:`None`
    ///     The name of the platform, up to 50 characters.
    /// platform_username: :class:`str` | :data:`None`
    ///     The user's name on the platform, up to 100 characters.
    /// metadata: Mapping[:class:`str`, :class:`str`] | :data:`None`
    ///     The values by their key, as text.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the values failed.
    ///
    /// Returns
    /// --------
    /// :class:`RoleConnection`
    ///     The new values.
    #[pyo3(signature = (application_id, *, platform_name = None, platform_username = None, metadata = None))]
    fn edit_role_connection<'py>(
        &self,
        py: Python<'py>,
        application_id: Snowflake,
        platform_name: Option<String>,
        platform_username: Option<String>,
        metadata: Option<HashMap<String, String>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();
        let connection = RoleConnection {
            platform_name,
            platform_username,
            metadata: metadata.unwrap_or_default(),
        };
        awaitable(py, async move {
            http.update_role_connection(application_id, &connection)
                .await
        })
    }

    /// |coro|
    ///
    /// Removes the values the user has connected to an application for linked roles.
    ///
    /// This needs an :class:`Http` whose token is ``Bearer`` followed by the access token of a user
    /// with the scope ``role_connections.write``.
    ///
    /// Parameters
    /// -----------
    /// application_id: :class:`SnowflakeLike`
    ///     The ID of the application.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the values failed.
    fn delete_role_connection<'py>(
        &self,
        py: Python<'py>,
        application_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move {
            http.delete_role_connection(application_id).await
        })
    }

    /// |coro|
    ///
    /// Fetches the entitlements the user has for an application.
    ///
    /// This needs an :class:`Http` whose token is ``Bearer`` followed by the access token of a user
    /// with the scope ``applications.entitlements``.
    ///
    /// Parameters
    /// -----------
    /// application_id: :class:`SnowflakeLike`
    ///     The ID of the application.
    /// sku_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the SKUs.
    /// exclude_consumed: :class:`bool` | :data:`None`
    ///     Whether to leave out entitlements that were used.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the entitlements failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Entitlement`]
    ///     The user's entitlements.
    #[pyo3(signature = (application_id, *, sku_ids = Vec::new(), exclude_consumed = None))]
    fn fetch_current_user_entitlements<'py>(
        &self,
        py: Python<'py>,
        application_id: Snowflake,
        sku_ids: Vec<Snowflake>,
        exclude_consumed: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move {
            http.list_current_user_entitlements(application_id, &sku_ids, exclude_consumed)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches what the token can be used for, and by whom it was authorized.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the data failed.
    ///
    /// Returns
    /// --------
    /// :class:`AuthorizationInfo`
    ///     The scopes, the application and the user.
    fn fetch_authorization<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_current_authorization().await })
    }

    /// |coro|
    ///
    /// Fetches the OpenID Connect data of the user.
    ///
    /// This needs an :class:`Http` whose token is ``Bearer`` followed by the access token of a user
    /// with the scope ``openid``.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the user failed.
    ///
    /// Returns
    /// --------
    /// :class:`OpenIdUser`
    ///     The data of the user.
    fn fetch_openid_user<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_openid_user().await })
    }

    /// |coro|
    ///
    /// Fetches the public keys used to check the ID tokens of OpenID Connect.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the keys failed.
    ///
    /// Returns
    /// --------
    /// list[dict[:class:`str`, Any]]
    ///     The JSON Web Keys.
    fn fetch_openid_keys<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move { http.get_openid_keys().await })
    }

    /// |coro|
    ///
    /// Replaces the permissions of a command in a guild.
    ///
    /// This needs an :class:`Http` whose token is ``Bearer`` followed by the access token of a member
    /// who can manage the guild and its roles, with the scope
    /// ``applications.commands.permissions.update``.
    ///
    /// Parameters
    /// -----------
    /// application_id: :class:`SnowflakeLike`
    ///     The ID of the application.
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    /// command_id: :class:`SnowflakeLike`
    ///     The ID of the command.
    /// permissions: Sequence[:class:`ApplicationCommandPermission` | Mapping[:class:`str`, Any]]
    ///     The new permissions, up to 100.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the permissions failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildApplicationCommandPermissions`
    ///     The new permissions.
    fn edit_command_permissions<'py>(
        &self,
        py: Python<'py>,
        application_id: Snowflake,
        guild_id: Snowflake,
        command_id: Snowflake,
        permissions: Json<Vec<ApplicationCommandPermission>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let http = self.0.clone();

        awaitable(py, async move {
            http.edit_application_command_permissions(
                application_id,
                guild_id,
                command_id,
                &permissions.0,
            )
            .await
        })
    }

    /// Returns the representation of the object.
    fn __repr__(&self) -> String {
        format!(
            "<Http has_token={}>",
            if self.0.has_token() { "True" } else { "False" }
        )
    }
}

/// Represents a file that can be sent with a message.
#[pyclass(name = "File", module = "rcrd", frozen, from_py_object)]
#[derive(Clone)]
pub struct PyFile(pub FileUpload);

impl crate::python::convert::ToPy for PyFile {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        Ok(Bound::new(py, self.clone())?.into_any())
    }
}

#[pymethods]
impl PyFile {
    /// Creates a file.
    ///
    /// Parameters
    /// -----------
    /// fp: :class:`bytes` | :class:`str` | os.PathLike[:class:`str`]
    ///     The contents of the file, or the path of the file to read.
    /// filename: :class:`str` | :data:`None`
    ///     The name of the file. This is required if the contents are given, and defaults
    ///     to the name in the path otherwise.
    /// content_type: :class:`str` | :data:`None`
    ///     The media type of the file. Discord detects it if this is not given.
    ///
    /// Raises
    /// -------
    /// TypeError
    ///     The contents were given without a filename.
    /// OSError
    ///     Reading the file failed.
    #[new]
    #[pyo3(signature = (fp, filename = None, *, content_type = None))]
    fn new(
        fp: &Bound<'_, PyAny>,
        filename: Option<String>,
        content_type: Option<String>,
    ) -> PyResult<Self> {
        let (data, filename) = if let Ok(bytes) = fp.cast::<PyBytes>() {
            let filename =
                filename.ok_or_else(|| PyTypeError::new_err("filename is required for bytes"))?;
            (bytes.as_bytes().to_vec(), filename)
        } else {
            let path: PathBuf = fp.extract()?;
            let data = std::fs::read(&path)?;
            let filename = filename.unwrap_or_else(|| {
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".into())
            });
            (data, filename)
        };
        Ok(Self(FileUpload {
            filename,
            data,
            content_type,
        }))
    }

    /// :class:`str`: The name of the file.
    #[getter]
    fn filename(&self) -> &str {
        &self.0.filename
    }

    /// :class:`str` | :data:`None`: The media type of the file, if one was given.
    #[getter]
    fn content_type(&self) -> Option<&str> {
        self.0.content_type.as_deref()
    }

    /// :class:`bytes`: The contents of the file.
    #[getter]
    fn data<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.data)
    }

    /// Returns the representation of the object.
    fn __repr__(&self) -> String {
        format!(
            "<File filename={:?} size={}>",
            self.0.filename,
            self.0.data.len()
        )
    }
}

fn query_value(value: &Bound<'_, PyAny>) -> PyResult<String> {
    if let Ok(value) = value.extract::<bool>() {
        return Ok(value.to_string());
    }
    // Objects are replaced with their IDs.
    if !value.is_instance_of::<PyString>()
        && let Ok(id) = value.extract::<Snowflake>()
    {
        return Ok(id.to_string());
    }
    Ok(value.str()?.to_str()?.to_owned())
}

pub fn files(files: Option<Vec<PyFile>>) -> Vec<FileUpload> {
    files
        .unwrap_or_default()
        .into_iter()
        .map(|file| file.0)
        .collect()
}

init_doc! {
    Http
    /// Creates an HTTP client.
    ///
    /// Parameters
    /// -----------
    /// token: :class:`str` | :data:`None`
    ///     The bot token. Only requests that do not require authentication will work
    ///     without one.
    /// rate_limiter: :class:`RateLimiter` | :data:`None`
    ///     The rate limiter to use. Defaults to a :class:`MemoryRateLimiter`.
    /// base_url: :class:`str` | :data:`None`
    ///     The base URL of requests, for example to use a proxy or to test the client. The token
    ///     is sent to it. Defaults to the API of Discord.
    /// timeout: :class:`float`
    ///     The number of seconds to wait for the response of a request.
    /// max_retries: :class:`int`
    ///     How many times a request is sent again after it fails. Requests that create something are
    ///     only sent again if Discord cannot have received them, so that nothing is created twice.
    ///
    /// Raises
    /// -------
    /// ValueError
    ///     The token has characters that cannot be sent, or the timeout is not a positive number.
}

init_doc! {
    File
    /// Creates a file.
    ///
    /// Parameters
    /// -----------
    /// fp: :class:`bytes` | :class:`str` | os.PathLike[:class:`str`]
    ///     The contents of the file, or the path of the file to read.
    /// filename: :class:`str` | :data:`None`
    ///     The name of the file. This is required if the contents are given, and defaults
    ///     to the name in the path otherwise.
    /// content_type: :class:`str` | :data:`None`
    ///     The media type of the file. Discord detects it if this is not given.
    ///
    /// Raises
    /// -------
    /// TypeError
    ///     The contents were given without a filename.
    /// OSError
    ///     Reading the file failed.
}

stubs! {
    "" => r#"
class Http:
    def __init__(self, token: str | None = None, *, rate_limiter: RateLimiter | None = None, base_url: str | None = None, timeout: float = 30.0, max_retries: int = 3) -> None: ...
    async def request(self, method: str, path: str, *, json: Any = None, query: Mapping[str, Any] | None = None, files: Sequence[File] | None = None, reason: str | None = None, retry: bool | None = None) -> Any: ...
    @property
    def base_url(self) -> str: ...
    @property
    def rate_limiter(self) -> RateLimiter: ...
    @property
    def has_token(self) -> bool: ...
    async def fetch_me(self) -> User: ...
    async def fetch_my_guilds(self, *, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, limit: int | None = None, shard: int | None = None, with_counts: bool | None = None) -> list[PartialGuild]: ...
    async def fetch_user(self, user_id: SnowflakeLike) -> User: ...
    async def fetch_guild(self, guild_id: SnowflakeLike, *, with_counts: bool = True) -> Guild: ...
    async def fetch_channel(self, channel_id: SnowflakeLike) -> Channel: ...
    async def fetch_message(self, channel_id: SnowflakeLike, message_id: SnowflakeLike) -> Message: ...
    async def fetch_member(self, guild_id: SnowflakeLike, user_id: SnowflakeLike) -> Member: ...
    async def fetch_role(self, guild_id: SnowflakeLike, role_id: SnowflakeLike) -> Role: ...
    async def fetch_webhook(self, webhook_id: SnowflakeLike) -> Webhook: ...
    async def webhook_from_url(self, url: str) -> Webhook: ...
    async def create_dm(self, user_id: SnowflakeLike) -> DMChannel: ...
    async def fetch_application_identity_profile(self, user_id: SnowflakeLike, provider_issued_user_id: str) -> ApplicationIdentityProfile: ...
    async def fetch_commands(self, *, guild_id: SnowflakeLike | None = None, with_localizations: bool = False) -> list[ApplicationCommand]: ...
    async def fetch_command(self, command_id: SnowflakeLike, *, guild_id: SnowflakeLike | None = None) -> ApplicationCommand: ...
    async def create_command(self, command: Mapping[str, Any], *, guild_id: SnowflakeLike | None = None) -> ApplicationCommand: ...
    async def delete_command(self, command_id: SnowflakeLike, *, guild_id: SnowflakeLike | None = None) -> None: ...
    async def sync_commands(self, commands: Sequence[Mapping[str, Any]], *, guild_id: SnowflakeLike | None = None) -> list[ApplicationCommand]: ...
    async def fetch_command_permissions(self, guild_id: SnowflakeLike) -> list[GuildApplicationCommandPermissions]: ...
    async def fetch_skus(self) -> list[Sku]: ...
    async def fetch_entitlement(self, entitlement_id: SnowflakeLike) -> Entitlement: ...
    async def fetch_entitlements(self, *, user_id: SnowflakeLike | None = None, guild_id: SnowflakeLike | None = None, sku_ids: Sequence[SnowflakeLike] | None = None, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, exclude_ended: bool | None = None, exclude_deleted: bool | None = None) -> list[Entitlement]: ...
    async def fetch_default_soundboard_sounds(self) -> list[SoundboardSound]: ...
    async def fetch_application(self) -> Application: ...
    async def edit_application(self, *, description: str | Unset = UNSET, icon: str | None | Unset = UNSET, cover_image: str | None | Unset = UNSET, flags: int | Unset = UNSET, tags: Sequence[str] | Unset = UNSET, interactions_endpoint_url: str | None | Unset = UNSET, role_connections_verification_url: str | None | Unset = UNSET, custom_install_url: str | None | Unset = UNSET, install_params: InstallParams | Mapping[str, Any] | None | Unset = UNSET, integration_types_config: Mapping[str, Any] | Unset = UNSET, event_webhooks_url: str | None | Unset = UNSET, event_webhooks_status: EventWebhooksStatus | int | Unset = UNSET, event_webhooks_types: Sequence[str] | Unset = UNSET) -> Application: ...
    async def edit_me(self, *, username: str | Unset = UNSET, avatar: str | None | Unset = UNSET, banner: str | None | Unset = UNSET) -> User: ...
    async def fetch_application_emojis(self) -> list[Emoji]: ...
    async def fetch_application_emoji(self, emoji_id: SnowflakeLike) -> Emoji: ...
    async def create_application_emoji(self, name: str, image: str) -> Emoji: ...
    async def edit_application_emoji(self, emoji_id: SnowflakeLike, name: str) -> Emoji: ...
    async def delete_application_emoji(self, emoji_id: SnowflakeLike) -> None: ...
    async def fetch_role_connection_metadata(self) -> list[RoleConnectionMetadata]: ...
    async def edit_role_connection_metadata(self, metadata: Sequence[RoleConnectionMetadata | Mapping[str, Any]]) -> list[RoleConnectionMetadata]: ...
    async def fetch_invite(self, code: str, *, with_counts: bool = True) -> Invite: ...
    async def fetch_template(self, code: str) -> GuildTemplate: ...
    async def fetch_sticker(self, sticker_id: SnowflakeLike) -> Sticker: ...
    async def fetch_sticker_packs(self) -> list[StickerPack]: ...
    async def fetch_sticker_pack(self, pack_id: SnowflakeLike) -> StickerPack: ...
    async def fetch_voice_regions(self) -> list[VoiceRegion]: ...
    async def fetch_activity_instance(self, instance_id: str) -> ActivityInstance: ...
    async def fetch_role_connection(self, application_id: SnowflakeLike) -> RoleConnection: ...
    async def edit_command_permissions(self, application_id: SnowflakeLike, guild_id: SnowflakeLike, command_id: SnowflakeLike, permissions: Sequence[ApplicationCommandPermission | Mapping[str, Any]]) -> GuildApplicationCommandPermissions: ...
    async def edit_role_connection(self, application_id: SnowflakeLike, *, platform_name: str | None = None, platform_username: str | None = None, metadata: Mapping[str, str] | None = None) -> RoleConnection: ...
    async def delete_role_connection(self, application_id: SnowflakeLike) -> None: ...
    async def fetch_current_user_entitlements(self, application_id: SnowflakeLike, *, sku_ids: Sequence[SnowflakeLike] = (), exclude_consumed: bool | None = None) -> list[Entitlement]: ...
    async def fetch_authorization(self) -> AuthorizationInfo: ...
    async def fetch_openid_user(self) -> OpenIdUser: ...
    async def fetch_openid_keys(self) -> list[dict[str, Any]]: ...

class File:
    def __init__(self, fp: bytes | str | os.PathLike[str], filename: str | None = None, *, content_type: str | None = None) -> None: ...
    @property
    def filename(self) -> str: ...
    @property
    def content_type(self) -> str | None: ...
    @property
    def data(self) -> bytes: ...
"#
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyHttp>()?;
    module.add_class::<PyFile>()?;
    Ok(())
}
