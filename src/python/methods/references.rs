//! The Python methods of guild and channel references.

use pyo3::prelude::*;
#[cfg(feature = "voice")]
use pyo3::types::PyType;

use crate::internal::gateway::GuildMemberRequest;
use crate::internal::models::{
    Guild, GuildRef, PartialGuild, Snowflake, UnavailableGuild, VoiceChannelRef,
};
#[cfg(feature = "voice")]
use crate::internal::models::{Interaction, Message};
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;
#[cfg(feature = "voice")]
use crate::python::voice::{
    connect_stub, connect_voice, voice_connection, voice_connection_stub, voice_options,
};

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

            /// Returns the client's voice connection in the guild. This is the same object that was
            /// returned by ``connect()``, so it does not have to be stored.
            ///
            /// Parameters
            /// -----------
            /// cls: type[:class:`VoiceConnection` | :class:`VoiceProtocol`] | :data:`None`
            ///     The expected class of the voice connection, which is useful for type checking.
            ///
            /// Raises
            /// -------
            /// ClientException
            ///     The guild is not attached to a connected client.
            /// TypeError
            ///     The voice connection is not an instance of ``cls``.
            ///
            /// Returns
            /// --------
            /// :class:`VoiceConnection` | :class:`VoiceProtocol` | :data:`None`
            ///     The voice connection, or :data:`None` if the client is not connected to voice.
            #[cfg(feature = "voice")]
            #[pyo3(name = "voice_connection", signature = (cls = None))]
            fn py_voice_connection<'py>(
                &self,
                py: Python<'py>,
                cls: Option<Bound<'py, PyType>>,
            ) -> PyResult<Option<Bound<'py, PyAny>>> {
                voice_connection(py, self.http()?, self.id, cls)
            }
        }

        stubs! {
            stringify!($guild) => r#"    def voice_channel(self, channel_id: SnowflakeLike) -> VoiceChannelRef: ...
    def request_members(self, *, query: str | None = None, limit: int | None = None, user_ids: Sequence[SnowflakeLike] | None = None, presences: bool | None = None, nonce: str | None = None) -> None: ...
"#,
        }

        #[cfg(feature = "voice")]
        stubs! {
            stringify!($guild) => "    async def leave_voice(self) -> None: ...\n",
            stringify!($guild) => voice_connection_stub!(),
        }
    )+};
}

guild_commands!(Guild, GuildRef, PartialGuild, UnavailableGuild);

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
    /// cls: type[:class:`VoiceConnection` | :class:`VoiceProtocol`] | :data:`None`
    ///     The class of the voice connection. Defaults to :class:`VoiceConnection`.
    /// self_mute: :class:`bool`
    ///     Whether to join with the client muted.
    /// self_deaf: :class:`bool`
    ///     Whether to join with the client deafened.
    /// receive_audio: :class:`bool`
    ///     Whether to receive the audio of other users. A :class:`VoiceProtocol` does not use this.
    /// e2ee: :class:`bool`
    ///     Whether to use end-to-end encryption. A :class:`VoiceProtocol` does not use this.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Connecting to the voice channel failed.
    /// ClientException
    ///     The channel is not attached to a connected client.
    /// TypeError
    ///     ``cls`` is not a subclass of :class:`VoiceConnection` or :class:`VoiceProtocol`.
    ///
    /// Returns
    /// --------
    /// :class:`VoiceConnection` | :class:`VoiceProtocol`
    ///     The established voice connection, which is an instance of ``cls``.
    #[cfg(feature = "voice")]
    #[pyo3(name = "connect", signature = (*, cls = None, self_mute = false, self_deaf = false, receive_audio = false, e2ee = true))]
    fn py_connect<'py>(
        slf: &Bound<'py, Self>,
        cls: Option<Bound<'py, PyType>>,
        self_mute: bool,
        self_deaf: bool,
        receive_audio: bool,
        e2ee: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = slf.get().clone();
        let options = voice_options(receive_audio, e2ee);
        connect_voice(slf.as_any(), channel, cls, self_mute, self_deaf, options)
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
    "VoiceChannelRef" => connect_stub!("connect"),
}

// The object that was returned by ``connect()``, from what the callbacks of commands receive.
#[cfg(feature = "voice")]
macro_rules! voice_connection_in_guild {
    ($($model:ident),+ $(,)?) => {$(
        #[pymethods]
        impl $model {
            /// Returns the client's voice connection in the guild. This is the same object that was
            /// returned by ``connect()``, so it does not have to be stored.
            ///
            /// Parameters
            /// -----------
            /// cls: type[:class:`VoiceConnection` | :class:`VoiceProtocol`] | :data:`None`
            ///     The expected class of the voice connection, which is useful for type checking.
            ///
            /// Raises
            /// -------
            /// ClientException
            ///     The object is not attached to a connected client.
            /// TypeError
            ///     The voice connection is not an instance of ``cls``.
            ///
            /// Returns
            /// --------
            /// :class:`VoiceConnection` | :class:`VoiceProtocol` | :data:`None`
            ///     The voice connection, or :data:`None` if the client is not connected to voice or
            ///     if the object is not from a guild.
            #[pyo3(name = "voice_connection", signature = (cls = None))]
            fn py_voice_connection<'py>(
                &self,
                py: Python<'py>,
                cls: Option<Bound<'py, PyType>>,
            ) -> PyResult<Option<Bound<'py, PyAny>>> {
                match self.guild_id {
                    Some(guild_id) => voice_connection(py, self.http()?, guild_id, cls),
                    None => Ok(None),
                }
            }
        }

        stubs! {
            stringify!($model) => voice_connection_stub!(),
        }
    )+};
}

#[cfg(feature = "voice")]
voice_connection_in_guild!(Interaction, Message);
