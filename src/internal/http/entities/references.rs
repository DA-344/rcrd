//! Operations on ID-only references and the models that can create them.

use crate::internal::models::{
    Channel, ChannelType, Guild, GuildRef, PartialGuild, Snowflake, UnavailableGuild,
    VoiceChannelRef,
};
use crate::internal::{Error, Result};

#[cfg(feature = "gateway")]
use crate::internal::gateway::GuildMemberRequest;
#[cfg(feature = "voice")]
use crate::internal::models::{StageChannel, VoiceChannel};
#[cfg(feature = "voice")]
use crate::internal::voice::{VoiceConnection, VoiceEvents, VoiceOptions};

impl GuildRef {
    /// Fetches the full object from Discord.
    pub async fn fetch(&self) -> Result<Guild> {
        self.http()?.get_guild(self.id, true).await
    }

    /// Creates a reference to a voice or stage channel of the guild. This does not make a request.
    pub fn voice_channel(&self, id: Snowflake) -> VoiceChannelRef {
        let mut channel = VoiceChannelRef::new(self.id, id);
        channel.http = self.http.clone();
        channel
    }

    /// Requests members of the guild through the gateway. They are received as guild members chunk
    /// events.
    #[cfg(feature = "gateway")]
    pub fn request_members(&self, request: GuildMemberRequest) -> Result<()> {
        self.http()?
            .gateway()?
            .request_guild_members(request.for_guild(self.id))
    }

    /// Disconnects the client from voice in the guild.
    #[cfg(feature = "voice")]
    pub async fn leave_voice(&self) -> Result<()> {
        self.http()?.gateway()?.leave_voice(self.id).await
    }

    /// Returns the client's voice connection in the guild, if there is one.
    #[cfg(feature = "voice")]
    pub fn voice_connection(&self) -> Result<Option<VoiceConnection>> {
        Ok(self.http()?.gateway()?.voice_connection(self.id))
    }
}

/// Implements the methods of [`GuildRef`] for a guild type that has an ID.
macro_rules! guild_operations {
    ($($guild:ty),+ $(,)?) => {$(
        impl $guild {
            /// Creates a reference to the guild that only holds its ID.
            pub fn reference(&self) -> GuildRef {
                let mut guild = GuildRef::new(self.id);
                guild.http = self.http.clone();
                guild
            }

            /// Creates a reference to a voice or stage channel of the guild. This does not make a
            /// request.
            pub fn voice_channel(&self, id: Snowflake) -> VoiceChannelRef {
                self.reference().voice_channel(id)
            }

            /// Requests members of the guild through the gateway. They are received as guild
            /// members chunk events.
            #[cfg(feature = "gateway")]
            pub fn request_members(&self, request: GuildMemberRequest) -> Result<()> {
                self.reference().request_members(request)
            }

            /// Disconnects the client from voice in the guild.
            #[cfg(feature = "voice")]
            pub async fn leave_voice(&self) -> Result<()> {
                self.reference().leave_voice().await
            }

            /// Returns the client's voice connection in the guild, if there is one.
            #[cfg(feature = "voice")]
            pub fn voice_connection(&self) -> Result<Option<VoiceConnection>> {
                self.reference().voice_connection()
            }
        }
    )+};
}

guild_operations!(Guild, PartialGuild, UnavailableGuild);

impl VoiceChannelRef {
    /// Fetches the full object from Discord.
    pub async fn fetch(&self) -> Result<Channel> {
        let channel = self.http()?.get_channel(self.id).await?;
        if !matches!(
            channel.kind,
            ChannelType::GuildVoice | ChannelType::GuildStageVoice
        ) || channel.guild_id != Some(self.guild_id)
        {
            return Err(Error::Other(
                "the channel is not a voice or stage channel in this guild".into(),
            ));
        }
        Ok(channel)
    }

    /// Connects to the voice channel.
    #[cfg(feature = "voice")]
    pub async fn connect(
        &self,
        self_mute: bool,
        self_deaf: bool,
        options: VoiceOptions,
    ) -> Result<(VoiceConnection, VoiceEvents)> {
        self.http()?
            .gateway()?
            .join_voice(self.guild_id, self.id, self_mute, self_deaf, options)
            .await
    }
}

/// Implements ``connect`` for a voice channel type.
macro_rules! voice_operations {
    ($($channel:ty),+ $(,)?) => {$(
        #[cfg(feature = "voice")]
        impl $channel {
            /// Connects to the voice channel.
            pub async fn connect(
                &self,
                self_mute: bool,
                self_deaf: bool,
                options: VoiceOptions,
            ) -> Result<(VoiceConnection, VoiceEvents)> {
                let guild_id = self.guild_id.ok_or(Error::MissingField("guild_id"))?;
                VoiceChannelRef::new(guild_id, self.id).with_client(self.http()?)
                    .connect(self_mute, self_deaf, options).await
            }
        }
    )+};
}

voice_operations!(VoiceChannel, StageChannel);
