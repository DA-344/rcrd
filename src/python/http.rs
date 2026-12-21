//! `rcrd.Http` (the REST client) and `rcrd.File` (uploads).

use std::path::PathBuf;

use pyo3::exceptions::PyTypeError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

use super::convert::{Json, awaitable};
use super::ratelimit::{from_limiter, to_limiter};
use super::stubs::{init_doc, stubs};
use crate::internal::http::{FileUpload, GetCurrentUserGuilds, Http};
use crate::internal::models::{CommandDefinition, Snowflake};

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
    #[new]
    #[pyo3(signature = (token = None, *, rate_limiter = None))]
    fn new(token: Option<String>, rate_limiter: Option<Bound<'_, PyAny>>) -> Self {
        Self(
            Http::builder()
                .maybe_token(token)
                .maybe_rate_limiter(rate_limiter.as_ref().map(to_limiter))
                .build(),
        )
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
    def __init__(self, token: str | None = None, *, rate_limiter: RateLimiter | None = None) -> None: ...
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
