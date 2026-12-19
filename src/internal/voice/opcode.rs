//! Voice gateway opcodes and close codes.

use crate::internal::macros::int_enum;

int_enum! {
    /// The operation codes used by voice gateway messages.
    pub enum VoiceOpCode: u8 {
        /// Sent to start a voice session.
        Identify = 0,
        /// Sent to choose the transport protocol and encryption mode.
        SelectProtocol = 1,
        /// Received after identifying. Contains the address of the voice server.
        Ready = 2,
        /// Sent periodically to keep the connection alive.
        Heartbeat = 3,
        /// Received after selecting a protocol. Contains the encryption key.
        SessionDescription = 4,
        /// Sent and received to indicate who is speaking.
        Speaking = 5,
        /// Received when Discord acknowledges a heartbeat.
        HeartbeatAck = 6,
        /// Sent to continue a voice session that was disconnected.
        Resume = 7,
        /// Received after connecting. Contains the heartbeat interval.
        Hello = 8,
        /// Received when a session has been resumed.
        Resumed = 9,
        /// Received when one or more clients connect to the voice channel.
        ClientsConnect = 11,
        /// Received when a client disconnects from the voice channel.
        ClientDisconnect = 13,
        /// Used to exchange which media streams are wanted.
        MediaSinkWants = 15,
        /// Sent to request the versions of the voice backend, and received with the answer.
        VoiceBackendVersion = 16,
        /// Received with the Clips settings of a user.
        ClientFlags = 18,
        /// Received when a transition of the DAVE protocol is about to happen.
        DavePrepareTransition = 21,
        /// Received when a previously announced DAVE transition should be executed.
        DaveExecuteTransition = 22,
        /// Sent when the client is ready for a DAVE transition.
        DaveTransitionReady = 23,
        /// Received when a new DAVE protocol version or MLS group is about to be used.
        DavePrepareEpoch = 24,
        /// Received with the credentials of the MLS external sender. This is a binary message.
        DaveMlsExternalSender = 25,
        /// Sent with the client's MLS key package. This is a binary message.
        DaveMlsKeyPackage = 26,
        /// Received with MLS proposals to append or revoke. This is a binary message.
        DaveMlsProposals = 27,
        /// Sent with an MLS commit and optional welcome message. This is a binary message.
        DaveMlsCommitWelcome = 28,
        /// Received with the MLS commit for the next transition. This is a binary message.
        DaveMlsAnnounceCommitTransition = 29,
        /// Received with an MLS welcome message for the next transition. This is a binary
        /// message.
        DaveMlsWelcome = 30,
        /// Sent when a commit or welcome message could not be processed.
        DaveMlsInvalidCommitWelcome = 31,
    }
}

int_enum! {
    /// The codes Discord uses when it closes a voice gateway connection.
    pub enum VoiceCloseCode: u16 {
        /// The client sent an invalid opcode.
        UnknownOpcode = 4001,
        /// The client sent a payload that could not be decoded.
        FailedToDecode = 4002,
        /// The client sent a payload before identifying.
        NotAuthenticated = 4003,
        /// The token sent while identifying is incorrect.
        AuthenticationFailed = 4004,
        /// The client identified more than once.
        AlreadyAuthenticated = 4005,
        /// The session is no longer valid.
        SessionNoLongerValid = 4006,
        /// The session has timed out.
        SessionTimeout = 4009,
        /// The server to connect to could not be found.
        ServerNotFound = 4011,
        /// The client selected an unrecognised protocol.
        UnknownProtocol = 4012,
        /// The client was disconnected, for example because it was kicked or the channel was
        /// deleted.
        Disconnected = 4014,
        /// The voice server crashed. The session can be resumed.
        VoiceServerCrashed = 4015,
        /// The client selected an unrecognised encryption mode.
        UnknownEncryptionMode = 4016,
        /// The channel requires end-to-end encryption, which the client does not support.
        DaveRequired = 4017,
        /// The client sent a malformed request.
        BadRequest = 4020,
        /// The client exceeded a rate limit.
        RateLimited = 4021,
        /// All clients were disconnected because the call ended.
        CallTerminated = 4022,
    }
}

impl VoiceCloseCode {
    /// Whether the voice session can be resumed after this code. Unrecognised codes are considered
    /// resumable.
    pub const fn can_resume(self) -> bool {
        matches!(self, Self::VoiceServerCrashed | Self::Unknown(_))
    }

    /// Returns a description of the code.
    pub const fn description(self) -> &'static str {
        match self {
            Self::UnknownOpcode => "unknown opcode",
            Self::FailedToDecode => "failed to decode payload",
            Self::NotAuthenticated => "not authenticated",
            Self::AuthenticationFailed => "authentication failed",
            Self::AlreadyAuthenticated => "already authenticated",
            Self::SessionNoLongerValid => "session no longer valid",
            Self::SessionTimeout => "session timeout",
            Self::ServerNotFound => "server not found",
            Self::UnknownProtocol => "unknown protocol",
            Self::Disconnected => "disconnected (kicked, moved or main gateway session dropped)",
            Self::VoiceServerCrashed => "voice server crashed",
            Self::UnknownEncryptionMode => "unknown encryption mode",
            Self::DaveRequired => {
                "E2EE/DAVE protocol required: provide a DaveSession implementation"
            }
            Self::BadRequest => "bad request",
            Self::RateLimited => "rate limited",
            Self::CallTerminated => "call terminated",
            Self::Unknown(_) => "unknown close code",
        }
    }
}
