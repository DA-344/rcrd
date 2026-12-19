//! Gateway opcodes and close event codes.

use crate::internal::macros::int_enum;

int_enum! {
    /// The operation codes used by gateway messages.
    pub enum OpCode: u8 {
        /// Received when an event is dispatched.
        Dispatch = 0,
        /// Sent periodically to keep the connection alive, and received when Discord requests
        /// an immediate heartbeat.
        Heartbeat = 1,
        /// Sent to start a new session.
        Identify = 2,
        /// Sent to change the client's presence.
        PresenceUpdate = 3,
        /// Sent to join, move between or leave voice channels.
        VoiceStateUpdate = 4,
        /// Sent to continue a session that was disconnected.
        Resume = 6,
        /// Received when the client should reconnect and resume immediately.
        Reconnect = 7,
        /// Sent to request the members of a guild.
        RequestGuildMembers = 8,
        /// Received when the session is invalid. The payload tells whether it can be resumed.
        InvalidSession = 9,
        /// Received after connecting. Contains the heartbeat interval.
        Hello = 10,
        /// Received when Discord acknowledges a heartbeat.
        HeartbeatAck = 11,
        /// Sent to request the soundboard sounds of a set of guilds.
        RequestSoundboardSounds = 31,
        /// Sent to request additional information about the channels of a guild.
        RequestChannelInfo = 43,
    }
}

int_enum! {
    /// The codes Discord uses when it closes a gateway connection.
    pub enum CloseCode: u16 {
        /// An unknown error occurred.
        UnknownError = 4000,
        /// The client sent an invalid opcode, or an invalid payload for an opcode.
        UnknownOpcode = 4001,
        /// The client sent a payload that could not be decoded.
        DecodeError = 4002,
        /// The client sent a payload before identifying.
        NotAuthenticated = 4003,
        /// The token sent while identifying is incorrect.
        AuthenticationFailed = 4004,
        /// The client identified more than once.
        AlreadyAuthenticated = 4005,
        /// The sequence number sent while resuming is invalid.
        InvalidSeq = 4007,
        /// The client sent payloads too quickly.
        RateLimited = 4008,
        /// The session timed out and a new one must be started.
        SessionTimedOut = 4009,
        /// The client sent an invalid shard while identifying.
        InvalidShard = 4010,
        /// The session would handle too many guilds, so sharding is required.
        ShardingRequired = 4011,
        /// The client requested an invalid gateway version.
        InvalidApiVersion = 4012,
        /// The client sent an invalid intents value.
        InvalidIntents = 4013,
        /// The client requested a privileged intent that is not enabled or approved.
        DisallowedIntents = 4014,
    }
}

impl CloseCode {
    /// Whether the client can reconnect after this code. This is false for codes caused by invalid
    /// settings, such as a wrong token.
    pub const fn can_reconnect(self) -> bool {
        !matches!(
            self,
            Self::AuthenticationFailed
                | Self::InvalidShard
                | Self::ShardingRequired
                | Self::InvalidApiVersion
                | Self::InvalidIntents
                | Self::DisallowedIntents
        )
    }

    /// Whether the session cannot be resumed and a new one must be started.
    pub const fn invalidates_session(self) -> bool {
        matches!(
            self,
            Self::NotAuthenticated | Self::InvalidSeq | Self::SessionTimedOut
        )
    }

    /// Returns a description of the code.
    pub const fn description(self) -> &'static str {
        match self {
            Self::UnknownError => "unknown error",
            Self::UnknownOpcode => "unknown opcode",
            Self::DecodeError => "decode error",
            Self::NotAuthenticated => "not authenticated",
            Self::AuthenticationFailed => "authentication failed (invalid token)",
            Self::AlreadyAuthenticated => "already authenticated",
            Self::InvalidSeq => "invalid seq",
            Self::RateLimited => "rate limited",
            Self::SessionTimedOut => "session timed out",
            Self::InvalidShard => "invalid shard",
            Self::ShardingRequired => "sharding required",
            Self::InvalidApiVersion => "invalid API version",
            Self::InvalidIntents => "invalid intent(s)",
            Self::DisallowedIntents => {
                "disallowed intent(s): enable privileged intents in the Developer Portal"
            }
            Self::Unknown(_) => "unknown close code",
        }
    }
}
