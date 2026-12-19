//! Voice gateway JSON payloads.

use serde::{Deserialize, Serialize};

use super::crypto::EncryptionMode;
use crate::internal::macros::flags;
use crate::internal::models::Snowflake;

/// The payload that starts a voice session.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceIdentify {
    /// The ID of the guild to connect to.
    pub server_id: Snowflake,
    /// The ID of the client's user.
    pub user_id: Snowflake,
    /// The ID of the voice session.
    pub session_id: String,
    /// The voice token.
    pub token: String,
    /// The highest supported version of the DAVE protocol. A value of 0 means end-to-end
    /// encryption is not supported.
    pub max_dave_protocol_version: u16,
}

/// The payload that selects the voice protocol.
#[derive(Debug, Clone, Serialize)]
pub struct SelectProtocol {
    /// The name of the protocol, which is always ``udp``.
    pub protocol: &'static str,
    /// The parameters of the protocol.
    pub data: SelectProtocolData,
}

/// The parameters of the selected voice protocol.
#[derive(Debug, Clone, Serialize)]
pub struct SelectProtocolData {
    /// The external IP address of the client.
    pub address: String,
    /// The external UDP port of the client.
    pub port: u16,
    /// The encryption mode to use.
    pub mode: EncryptionMode,
}

/// The data sent when the voice session has started.
#[derive(Debug, Clone, Deserialize)]
pub struct VoiceReady {
    /// The SSRC assigned to the client.
    pub ssrc: u32,
    /// The IP address of the voice server.
    pub ip: String,
    /// The UDP port of the voice server.
    pub port: u16,
    /// The encryption modes supported by the voice server.
    pub modes: Vec<EncryptionMode>,
}

/// The payload that keeps the voice connection alive.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceHeartbeat {
    /// The nonce of the heartbeat, which is a Unix timestamp in milliseconds.
    pub t: u64,
    /// The last sequence number received.
    pub seq_ack: i64,
}

/// The data needed to encrypt and send audio.
#[derive(Debug, Clone, Deserialize)]
pub struct SessionDescription {
    /// The selected encryption mode.
    pub mode: EncryptionMode,
    /// The key used to encrypt audio packets.
    pub secret_key: Vec<u8>,
    /// The initial version of the DAVE protocol. A value of 0 means end-to-end encryption is
    /// not used.
    #[serde(default)]
    pub dave_protocol_version: u16,
}

flags! {
    /// The ways in which a user can be transmitting audio.
    pub struct SpeakingFlags: u64 as int {
        /// Regular voice audio.
        const MICROPHONE = 1 << 0;
        /// Context audio for video, without a speaking indicator.
        const SOUNDSHARE = 1 << 1;
        /// Priority speaker, which lowers the volume of other speakers.
        const PRIORITY = 1 << 2;
    }
}

/// The speaking state of a user. The user ID is only set when the payload is received.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Speaking {
    /// The ways in which the user is transmitting audio.
    pub speaking: SpeakingFlags,
    /// The delay of the audio, which is always 0 for bots.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay: Option<u32>,
    /// The SSRC of the user.
    pub ssrc: u32,
    /// The ID of the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<Snowflake>,
}

/// The payload that resumes a disconnected voice session.
#[derive(Debug, Clone, Serialize)]
pub struct VoiceResume {
    /// The ID of the guild.
    pub server_id: Snowflake,
    /// The ID of the voice session.
    pub session_id: String,
    /// The voice token.
    pub token: String,
    /// The last sequence number received.
    pub seq_ack: i64,
}

/// The first message received after connecting to the voice gateway.
#[derive(Debug, Clone, Deserialize)]
pub struct VoiceHello {
    /// The time between heartbeats, in milliseconds.
    pub heartbeat_interval: f64,
    /// The version of the voice gateway.
    #[serde(default)]
    pub v: u8,
}

/// The data sent when users join the voice channel.
#[derive(Debug, Clone, Deserialize)]
pub struct ClientsConnect {
    /// The IDs of the users.
    #[serde(default)]
    pub user_ids: Vec<Snowflake>,
}

flags! {
    /// The Clips settings reported by a client in a voice channel. They only concern Discord's
    /// Clips feature and do not represent consent to be recorded.
    pub struct VoiceClientFlags: u64 as int {
        /// The user has clips enabled.
        const CLIPS_ENABLED = 1 << 0;
        /// The user allows their voice to be recorded in clips.
        const ALLOW_VOICE_RECORDING = 1 << 1;
        /// The user allows any viewer to clip their stream.
        const ALLOW_ANY_VIEWER_CLIPS = 1 << 2;
    }
}

/// The data sent with the Clips settings of a user.
#[derive(Debug, Clone, Deserialize)]
pub struct ClientFlags {
    /// The ID of the user.
    pub user_id: Snowflake,
    /// The Clips settings of the user.
    #[serde(default)]
    pub flags: VoiceClientFlags,
}

/// The versions of the voice backend.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct VoiceBackendVersion {
    /// The version of the voice server.
    pub voice: Option<String>,
    /// The version of the WebRTC worker.
    pub rtc_worker: Option<String>,
}

/// The data sent when a user leaves the voice channel.
#[derive(Debug, Clone, Deserialize)]
pub struct ClientDisconnect {
    /// The ID of the user.
    pub user_id: Snowflake,
}
