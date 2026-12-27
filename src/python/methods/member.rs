//! The Python methods of members.

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;

use crate::internal::models::{
    AllowedMentions, Collectibles, Embed, GuildMemberFlags, Member, MessageFlags, Snowflake,
};
use crate::python::convert::{Json, Maybe, PyFields, ToPy, awaitable, json};
use crate::python::http::{PyFile, files};
use crate::python::stubs::stubs;

pub(super) struct TimestampArg(pub String);

impl<'a, 'py> FromPyObject<'a, 'py> for TimestampArg {
    type Error = PyErr;

    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(text) = obj.extract::<String>() {
            return Ok(Self(text));
        }
        Ok(Self(obj.call_method0("isoformat")?.extract()?))
    }
}

impl Member {
    fn user_field<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        self.known_user()?
            .py_field(py, name)
            .unwrap_or_else(|| Err(PyAttributeError::new_err(name.to_owned())))
    }
}

#[pymethods]
impl Member {
    /// :class:`int`: The user's ID.
    #[getter(id)]
    fn py_id<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.known_user()?.id.to_py(py)
    }

    /// :class:`str`: The user's username.
    #[getter(username)]
    fn py_username<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "username")
    }

    /// :class:`str`: The user's discriminator. This is ``"0"`` for users with a unique username.
    #[getter(discriminator)]
    fn py_discriminator<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "discriminator")
    }

    /// :class:`str` | :data:`None`: The user's display name, without the nickname of the member.
    #[getter(global_name)]
    fn py_global_name<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "global_name")
    }

    /// :class:`bool`: Whether the user is a bot.
    #[getter(bot)]
    fn py_bot(&self) -> PyResult<bool> {
        Ok(self.known_user()?.bot)
    }

    /// :class:`bool`: Whether the user is an official Discord system user.
    #[getter(system)]
    fn py_system(&self) -> PyResult<bool> {
        Ok(self.known_user()?.system)
    }

    /// :class:`bool` | :data:`None`: Whether the user has multi-factor authentication enabled.
    #[getter(mfa_enabled)]
    fn py_mfa_enabled(&self) -> PyResult<Option<bool>> {
        Ok(self.known_user()?.mfa_enabled)
    }

    /// :class:`int` | :data:`None`: The user's banner colour as an RGB integer.
    #[getter(accent_color)]
    fn py_accent_color(&self) -> PyResult<Option<u32>> {
        Ok(self.known_user()?.accent_color)
    }

    /// :class:`str` | :data:`None`: The user's selected language.
    #[getter(locale)]
    fn py_locale<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "locale")
    }

    /// :class:`bool` | :data:`None`: Whether the user's email address is verified.
    #[getter(verified)]
    fn py_verified(&self) -> PyResult<Option<bool>> {
        Ok(self.known_user()?.verified)
    }

    /// :class:`str` | :data:`None`: The user's email address. This requires the ``email`` OAuth2
    /// scope.
    #[getter(email)]
    fn py_email<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "email")
    }

    /// :class:`PremiumType` | :data:`None`: The type of Nitro subscription the user has.
    #[getter(premium_type)]
    fn py_premium_type<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "premium_type")
    }

    /// :class:`UserFlags` | :data:`None`: The flags that are visible on the user's account.
    #[getter(public_flags)]
    fn py_public_flags<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "public_flags")
    }

    /// :class:`UserPrimaryGuild` | :data:`None`: The guild tag displayed by the user.
    #[getter(primary_guild)]
    fn py_primary_guild<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "primary_guild")
    }

    /// :class:`str`: The string used to mention the member.
    #[getter(mention)]
    fn py_mention<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let user = self.known_user()?;
        user.py_property(py, "mention", || user.mention())
    }

    /// :class:`str`: The member's nickname, or the user's display name if no nickname is set.
    #[getter(display_name)]
    fn py_display_name<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        if let Some(name) = self.display_name() {
            return self.py_property(py, "display_name", || name.to_owned());
        }
        let user = self.known_user()?;
        user.py_property(py, "display_name", || user.display_name().to_owned())
    }

    /// :class:`Asset` | :data:`None`: The user's avatar, if it has one.
    #[getter(avatar)]
    fn py_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.known_user()?;
        self.py_property(py, "avatar", || self.avatar())
    }

    /// :class:`Asset`: The avatar Discord shows for the user if it does not have one.
    #[getter(default_avatar)]
    fn py_default_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.known_user()?;
        self.py_property(py, "default_avatar", || self.default_avatar())
    }

    /// :class:`Asset` | :data:`None`: The avatar the member uses in the guild, if it has one.
    #[getter(guild_avatar)]
    fn py_guild_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "guild_avatar", || self.guild_avatar())
    }

    /// :class:`Asset`: The avatar shown in the guild, which is the first one that exists of the
    /// guild avatar, the user's avatar and the default avatar.
    #[getter(display_avatar)]
    fn py_display_avatar<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.known_user()?;
        self.py_property(py, "display_avatar", || self.display_avatar())
    }

    /// :class:`Asset` | :data:`None`: The user's banner, if it has one.
    #[getter(banner)]
    fn py_banner<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.known_user()?;
        self.py_property(py, "banner", || self.banner())
    }

    /// :class:`Asset` | :data:`None`: The banner the member uses in the guild, if it has one.
    #[getter(guild_banner)]
    fn py_guild_banner<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "guild_banner", || self.guild_banner())
    }

    /// :class:`Asset` | :data:`None`: The banner shown in the guild, which is the guild banner or,
    /// if there is none, the user's banner.
    #[getter(display_banner)]
    fn py_display_banner<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.py_property(py, "display_banner", || self.display_banner())
    }

    /// :class:`AvatarDecorationData` | :data:`None`: The user's avatar decoration.
    #[getter(avatar_decoration_data)]
    fn py_avatar_decoration_data<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.user_field(py, "avatar_decoration_data")
    }

    /// :class:`Collectibles` | :data:`None`: The user's collectibles.
    #[getter(collectibles)]
    fn py_collectibles(&self) -> PyResult<Option<Collectibles>> {
        Ok(self.known_user()?.collectibles.clone())
    }

    /// |coro|
    ///
    /// Opens a direct message with the user, or returns the existing one.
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
    #[pyo3(name = "create_dm")]
    fn py_create_dm<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move { member.create_dm().await })
    }

    /// |coro|
    ///
    /// Sends a direct message to the user.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str`
    ///     The content of the message.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The embeds to send with the message.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to upload with the message.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The components to send with the message.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
    ///     The flags to set on the message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The message that was sent.
    #[pyo3(name = "send", signature = (content = String::new(), *, embeds = None, files = None, components = None, allowed_mentions = None, flags = None))]
    fn py_send<'py>(
        &self,
        py: Python<'py>,
        content: String,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<crate::internal::models::Component>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        flags: Option<MessageFlags>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            member
                .send(content)
                .maybe_embeds(json(embeds))
                .files(files)
                .maybe_components(components)
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_flags(flags)
                .await
        })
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
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// nick: :class:`str` | :data:`None`
    ///     The new nickname.
    /// roles: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the member's new roles.
    /// mute: :class:`bool`
    ///     Whether the member is muted in voice channels.
    /// deaf: :class:`bool`
    ///     Whether the member is deafened in voice channels.
    /// channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the voice channel to move the member to.
    /// flags: :class:`GuildMemberFlags` | :class:`int`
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
    #[pyo3(name = "edit", signature = (*, nick = Maybe(None), roles = Maybe(None), mute = Maybe(None), deaf = Maybe(None), channel_id = Maybe(None), flags = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        nick: Maybe<Option<String>>,
        roles: Maybe<Vec<Snowflake>>,
        mute: Maybe<bool>,
        deaf: Maybe<bool>,
        channel_id: Maybe<Option<Snowflake>>,
        flags: Maybe<GuildMemberFlags>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let member = self.clone();
        awaitable(py, async move {
            member
                .edit()
                .maybe_nick(nick.0)
                .maybe_roles(roles.0)
                .maybe_mute(mute.0)
                .maybe_deaf(deaf.0)
                .maybe_channel_id(channel_id.0)
                .maybe_flags(flags.0)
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
    def id(self) -> int: ...
    @property
    def username(self) -> str: ...
    @property
    def discriminator(self) -> str: ...
    @property
    def global_name(self) -> str | None: ...
    @property
    def bot(self) -> bool: ...
    @property
    def system(self) -> bool: ...
    @property
    def mfa_enabled(self) -> bool | None: ...
    @property
    def accent_color(self) -> int | None: ...
    @property
    def locale(self) -> str | None: ...
    @property
    def verified(self) -> bool | None: ...
    @property
    def email(self) -> str | None: ...
    @property
    def premium_type(self) -> PremiumType | None: ...
    @property
    def public_flags(self) -> UserFlags | None: ...
    @property
    def primary_guild(self) -> UserPrimaryGuild | None: ...
    @property
    def mention(self) -> str: ...
    @property
    def display_name(self) -> str: ...
    @property
    def avatar(self) -> Asset | None: ...
    @property
    def default_avatar(self) -> Asset: ...
    @property
    def guild_avatar(self) -> Asset | None: ...
    @property
    def display_avatar(self) -> Asset: ...
    @property
    def banner(self) -> Asset | None: ...
    @property
    def guild_banner(self) -> Asset | None: ...
    @property
    def display_banner(self) -> Asset | None: ...
    @property
    def avatar_decoration_data(self) -> AvatarDecorationData | None: ...
    @property
    def collectibles(self) -> Collectibles | None: ...
    async def create_dm(self) -> DMChannel: ...
    async def send(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | None = None,
    ) -> Message: ...
    async def fetch_permissions(self) -> Permissions: ...
    async def fetch_guild(self) -> Guild: ...
    async def refresh(self) -> Member: ...
    async def set_nick(self, nick: str | None) -> Member: ...
    async def edit(
        self,
        *,
        nick: str | None | Unset = UNSET,
        roles: Sequence[SnowflakeLike] | Unset = UNSET,
        mute: bool | Unset = UNSET,
        deaf: bool | Unset = UNSET,
        channel_id: SnowflakeLike | None | Unset = UNSET,
        flags: GuildMemberFlags | int | Unset = UNSET,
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
