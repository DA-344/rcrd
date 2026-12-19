//! The Python methods of guild and channel references.

use pyo3::prelude::*;

use crate::internal::gateway::GuildMemberRequest;
use crate::internal::models::{
    Guild, GuildRef, PartialGuild, Snowflake, UnavailableGuild, VoiceChannelRef,
};
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;
#[cfg(feature = "voice")]
use crate::python::voice::{PyVoiceConnection, voice_options};

/// Declares the Python methods shared by guilds and guild references.
macro_rules! guild_commands {
    ($($guild:ident),+ $(,)?) => {$(
        #[pymethods]
        impl $guild {
            /// Creates a reference to a voice or stage channel of the guild.
            /// This does not make a request, so the channel is not checked.
            ///
            /// Parameters
            /// -----------
            /// channel_id: :class:`SnowflakeLike`
            ///     The ID of the channel.
            ///
            /// Returns
            /// --------
            /// :class:`VoiceChannelRef`
            ///     The reference to the channel.
            #[pyo3(name = "voice_channel")]
            fn py_voice_channel(&self, channel_id: Snowflake) -> VoiceChannelRef {
                self.voice_channel(channel_id)
            }

            /// Requests members of the guild through the gateway.
            /// The members are received as ``GUILD_MEMBERS_CHUNK`` events.
            ///
            /// Parameters
            /// -----------
            /// query: :class:`str` | :data:`None`
            ///     The text usernames must start with. An empty string matches every member.
            /// limit: :class:`int` | :data:`None`
            ///     The maximum number of members to return. A value of 0 returns every match.
            /// user_ids: Sequence[:class:`SnowflakeLike`] | :data:`None`
            ///     The IDs of the users to request, instead of searching by username.
            /// presences: :class:`bool` | :data:`None`
            ///     Whether to include the presences of the members. This requires the guild
            ///     presences intent.
            /// nonce: :class:`str` | :data:`None`
            ///     The value used to identify the resulting events, up to 32 bytes.
            ///
            /// Raises
            /// -------
            /// ClientException
            ///     The guild is not attached to a connected client.
            #[pyo3(name = "request_members", signature = (*, query = None, limit = None, user_ids = None, presences = None, nonce = None))]
            fn py_request_members(
                &self,
                query: Option<String>,
                limit: Option<u32>,
                user_ids: Option<Vec<Snowflake>>,
                presences: Option<bool>,
                nonce: Option<String>,
            ) -> PyResult<()> {
                Ok(self.request_members(GuildMemberRequest { query, limit, user_ids, presences, nonce })?)
            }

            /// |coro|
            ///
            /// Disconnects the client from voice in the guild.
            ///
            /// Raises
            /// -------
            /// ClientException
            ///     The guild is not attached to a connected client.
            #[cfg(feature = "voice")]
            #[pyo3(name = "leave_voice")]
            fn py_leave_voice<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                let guild = self.clone();
                awaitable(py, async move { guild.leave_voice().await })
            }

            /// Returns the client's voice connection in the guild.
            ///
            /// Raises
            /// -------
            /// ClientException
            ///     The guild is not attached to a connected client.
            ///
            /// Returns
            /// --------
            /// :class:`VoiceConnection` | :data:`None`
            ///     The voice connection, or :data:`None` if the client is not connected to voice.
            #[cfg(feature = "voice")]
            #[pyo3(name = "voice_connection")]
            fn py_voice_connection(&self) -> PyResult<Option<PyVoiceConnection>> {
                Ok(self.voice_connection()?.map(|connection| PyVoiceConnection::new(connection, None)))
            }
        }

        stubs! {
            stringify!($guild) => r#"    def voice_channel(self, channel_id: SnowflakeLike) -> VoiceChannelRef: ...
    def request_members(self, *, query: str | None = None, limit: int | None = None, user_ids: Sequence[SnowflakeLike] | None = None, presences: bool | None = None, nonce: str | None = None) -> None: ...
"#,
        }

        #[cfg(feature = "voice")]
        stubs! {
            stringify!($guild) => r#"    async def leave_voice(self) -> None: ...
    def voice_connection(self) -> VoiceConnection | None: ...
"#,
        }
    )+};
}

guild_commands!(Guild, GuildRef, PartialGuild, UnavailableGuild);

/// Declares the Python method that creates a guild reference.
macro_rules! guild_reference {
    ($($guild:ident),+ $(,)?) => {$(
        #[pymethods]
        impl $guild {
            /// Creates a reference to the guild that only holds its ID.
            ///
            /// Returns
            /// --------
            /// :class:`GuildRef`
            ///     The reference to the guild.
            #[pyo3(name = "reference")]
            fn py_reference(&self) -> GuildRef {
                self.reference()
            }
        }

        stubs! {
            stringify!($guild) => "    def reference(self) -> GuildRef: ...
",
        }
    )+};
}

guild_reference!(Guild, PartialGuild, UnavailableGuild);

#[pymethods]
impl GuildRef {
    /// |coro|
    ///
    /// Fetches the guild, including its approximate member counts.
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
    #[pyo3(name = "fetch")]
    fn py_fetch<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move { guild.fetch().await })
    }
}

#[pymethods]
impl VoiceChannelRef {
    /// |coro|
    ///
    /// Fetches the channel.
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
    #[pyo3(name = "fetch")]
    fn py_fetch<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.fetch().await })
    }

    /// |coro|
    ///
    /// Connects to the voice channel.
    ///
    /// Parameters
    /// -----------
    /// self_mute: :class:`bool`
    ///     Whether to join with the client muted.
    /// self_deaf: :class:`bool`
    ///     Whether to join with the client deafened.
    /// receive_audio: :class:`bool`
    ///     Whether to receive the audio of other users.
    /// e2ee: :class:`bool`
    ///     Whether to use end-to-end encryption.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Connecting to the voice channel failed.
    /// ClientException
    ///     The channel is not attached to a connected client.
    ///
    /// Returns
    /// --------
    /// :class:`VoiceConnection`
    ///     The established voice connection.
    #[cfg(feature = "voice")]
    #[pyo3(name = "connect", signature = (*, self_mute = false, self_deaf = false, receive_audio = false, e2ee = true))]
    fn py_connect<'py>(
        &self,
        py: Python<'py>,
        self_mute: bool,
        self_deaf: bool,
        receive_audio: bool,
        e2ee: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            let (connection, events) = channel
                .connect(self_mute, self_deaf, voice_options(receive_audio, e2ee))
                .await?;
            Ok(PyVoiceConnection::new(connection, Some(events)))
        })
    }
}

stubs! {
    "GuildRef" => "    async def fetch(self) -> Guild: ...
",
    "VoiceChannelRef" => "    async def fetch(self) -> Channel: ...
",
}

#[cfg(feature = "voice")]
stubs! {
    "VoiceChannelRef" => "    async def connect(self, *, self_mute: bool = False, self_deaf: bool = False, receive_audio: bool = False, e2ee: bool = True) -> VoiceConnection: ...
",
}
