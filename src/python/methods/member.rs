//! The Python methods of members.

use pyo3::prelude::*;

use crate::internal::models::{GuildMemberFlags, Member, Snowflake};
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;

/// A timestamp given as a string or a ``datetime``.
struct TimestampArg(String);

impl<'a, 'py> FromPyObject<'a, 'py> for TimestampArg {
    /// The error returned when the operation fails.
    type Error = PyErr;

    /// Converts a Python argument to the Rust type.
    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(text) = obj.extract::<String>() {
            return Ok(Self(text));
        }
        Ok(Self(obj.call_method0("isoformat")?.extract()?))
    }
}

#[pymethods]
impl Member {
    /// :class:`str` | :data:`None`: The string used to mention the member, if the user is known.
    #[getter(mention)]
    fn py_mention(&self) -> Option<String> {
        self.mention()
    }

    /// :class:`str` | :data:`None`: The member's nickname, or the user's display name if no nickname
    /// is set.
    #[getter(display_name)]
    fn py_display_name(&self) -> Option<&str> {
        self.display_name()
    }

    /// |coro|
    ///
    /// Fetches the permissions of the member in the guild. Channel overwrites are not included.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the required data failed.
    ///
    /// Returns
    /// --------
    /// :class:`Permissions`
    ///     The permissions of the member.
    #[pyo3(name = "fetch_permissions")]
    fn py_fetch_permissions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move { member.permissions().await })
    }

    /// |coro|
    ///
    /// Fetches the guild the member belongs to.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the guild failed.
    ///
    /// Returns
    /// --------
    /// :class:`Guild`
    ///     The member's guild.
    #[pyo3(name = "fetch_guild")]
    fn py_fetch_guild<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move { member.fetch_guild().await })
    }

    /// |coro|
    ///
    /// Fetches the member again.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The member with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move { member.refresh().await })
    }

    /// |coro|
    ///
    /// Changes the member's nickname.
    ///
    /// Parameters
    /// -----------
    /// nick: :class:`str` | :data:`None`
    ///     The new nickname, or :data:`None` to remove it.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Changing the nickname failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The edited member.
    #[pyo3(name = "set_nick")]
    fn py_set_nick<'py>(
        &self,
        py: Python<'py>,
        nick: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move { member.set_nick(nick.as_deref()).await })
    }

    /// |coro|
    ///
    /// Edits the member.
    /// Only the given parameters are changed.
    ///
    /// Parameters
    /// -----------
    /// nick: :class:`str` | :data:`None`
    ///     The new nickname.
    /// roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the member's new roles.
    /// mute: :class:`bool` | :data:`None`
    ///     Whether the member is muted in voice channels.
    /// deaf: :class:`bool` | :data:`None`
    ///     Whether the member is deafened in voice channels.
    /// channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the voice channel to move the member to.
    /// flags: :class:`GuildMemberFlags` | :class:`int` | :data:`None`
    ///     The new flags.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The edited member.
    #[pyo3(name = "edit", signature = (*, nick = None, roles = None, mute = None, deaf = None, channel_id = None, flags = None, reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        nick: Option<String>,
        roles: Option<Vec<Snowflake>>,
        mute: Option<bool>,
        deaf: Option<bool>,
        channel_id: Option<Snowflake>,
        flags: Option<GuildMemberFlags>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member
                .edit()
                .maybe_nick(nick)
                .maybe_roles(roles)
                .maybe_mute(mute)
                .maybe_deaf(deaf)
                .maybe_channel_id(channel_id)
                .maybe_flags(flags)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Kicks the member from the guild.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Kicking the member failed.
    #[pyo3(name = "kick", signature = (*, reason = None))]
    fn py_kick<'py>(&self, py: Python<'py>, reason: Option<String>) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move { member.kick().maybe_reason(reason).await })
    }

    /// |coro|
    ///
    /// Bans the member from the guild.
    ///
    /// Parameters
    /// -----------
    /// delete_message_seconds: :class:`int` | :data:`None`
    ///     The number of seconds of messages to delete from the member, up to 604800 (7
    ///     days).
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Banning the member failed.
    #[pyo3(name = "ban", signature = (*, delete_message_seconds = None, reason = None))]
    fn py_ban<'py>(
        &self,
        py: Python<'py>,
        delete_message_seconds: Option<u32>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member
                .ban()
                .maybe_delete_message_seconds(delete_message_seconds)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Unbans the user from the guild.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Unbanning the user failed.
    #[pyo3(name = "unban", signature = (*, reason = None))]
    fn py_unban<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move { member.unban().maybe_reason(reason).await })
    }

    /// |coro|
    ///
    /// Adds a role to the member.
    ///
    /// Parameters
    /// -----------
    /// role_id: :class:`SnowflakeLike`
    ///     The ID of the role.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Adding the role failed.
    #[pyo3(name = "add_role", signature = (role_id, *, reason = None))]
    fn py_add_role<'py>(
        &self,
        py: Python<'py>,
        role_id: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member.add_role(role_id).maybe_reason(reason).await
        })
    }

    /// |coro|
    ///
    /// Removes a role from the member.
    ///
    /// Parameters
    /// -----------
    /// role_id: :class:`SnowflakeLike`
    ///     The ID of the role.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the role failed.
    #[pyo3(name = "remove_role", signature = (role_id, *, reason = None))]
    fn py_remove_role<'py>(
        &self,
        py: Python<'py>,
        role_id: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member.remove_role(role_id).maybe_reason(reason).await
        })
    }

    /// |coro|
    ///
    /// Times out the member until the given time.
    ///
    /// Parameters
    /// -----------
    /// until: :class:`str` | :class:`datetime.datetime`
    ///     When the timeout expires, up to 28 days in the future. Strings must be ISO 8601
    ///     timestamps.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Timing out the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The edited member.
    #[pyo3(name = "timeout", signature = (until, *, reason = None))]
    fn py_timeout<'py>(
        &self,
        py: Python<'py>,
        until: TimestampArg,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member.timeout(until.0).maybe_reason(reason).await
        })
    }

    /// |coro|
    ///
    /// Removes the member's timeout.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the timeout failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The edited member.
    #[pyo3(name = "remove_timeout", signature = (*, reason = None))]
    fn py_remove_timeout<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member.remove_timeout().maybe_reason(reason).await
        })
    }

    /// |coro|
    ///
    /// Moves the member to another voice channel. The member must be connected to voice.
    ///
    /// Parameters
    /// -----------
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the voice channel.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Moving the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The edited member.
    #[pyo3(name = "move_to", signature = (channel_id, *, reason = None))]
    fn py_move_to<'py>(
        &self,
        py: Python<'py>,
        channel_id: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member.move_to(channel_id).maybe_reason(reason).await
        })
    }

    /// |coro|
    ///
    /// Disconnects the member from voice.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Disconnecting the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The edited member.
    #[pyo3(name = "disconnect", signature = (*, reason = None))]
    fn py_disconnect<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(
            py,
            async move { member.disconnect().maybe_reason(reason).await },
        )
    }
}

stubs! {
    "Member" => r#"
    @property
    def mention(self) -> str | None: ...
    @property
    def display_name(self) -> str | None: ...
    async def fetch_permissions(self) -> Permissions: ...
    async def fetch_guild(self) -> Guild: ...
    async def refresh(self) -> Member: ...
    async def set_nick(self, nick: str | None) -> Member: ...
    async def edit(
        self,
        *,
        nick: str | None = None,
        roles: Sequence[SnowflakeLike] | None = None,
        mute: bool | None = None,
        deaf: bool | None = None,
        channel_id: SnowflakeLike | None = None,
        flags: GuildMemberFlags | int | None = None,
        reason: str | None = None,
    ) -> Member: ...
    async def kick(self, *, reason: str | None = None) -> None: ...
    async def ban(self, *, delete_message_seconds: int | None = None, reason: str | None = None) -> None: ...
    async def unban(self, *, reason: str | None = None) -> None: ...
    async def add_role(self, role_id: SnowflakeLike, *, reason: str | None = None) -> None: ...
    async def remove_role(self, role_id: SnowflakeLike, *, reason: str | None = None) -> None: ...
    async def timeout(self, until: str | datetime.datetime, *, reason: str | None = None) -> Member: ...
    async def remove_timeout(self, *, reason: str | None = None) -> Member: ...
    async def move_to(self, channel_id: SnowflakeLike, *, reason: str | None = None) -> Member: ...
    async def disconnect(self, *, reason: str | None = None) -> Member: ...
"#
}
