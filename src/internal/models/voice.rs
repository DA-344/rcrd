//! Voice Resource (voice states and regions). The voice *connection*
//! protocol lives in `internal::voice`.

use crate::internal::macros::{api_model, attachable};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Member, Snowflake, Timestamp};

/// A user's voice connection status.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceState {
    /// The ID of the guild the voice state is for. This is not sent with the guild create
    /// event.
    pub guild_id: Option<Snowflake>,
    /// The ID of the channel the user is connected to. This is not set when the user has
    /// disconnected.
    pub channel_id: Option<Snowflake>,
    /// The ID of the user.
    pub user_id: Snowflake,
    /// The guild member the voice state is for.
    pub member: Option<Member>,
    /// The ID of the voice session.
    pub session_id: String,
    /// Whether the user is deafened by the guild.
    #[serde(default)]
    pub deaf: bool,
    /// Whether the user is muted by the guild.
    #[serde(default)]
    pub mute: bool,
    /// Whether the user has deafened themselves.
    #[serde(default)]
    pub self_deaf: bool,
    /// Whether the user has muted themselves.
    #[serde(default)]
    pub self_mute: bool,
    /// Whether the user is streaming.
    pub self_stream: Option<bool>,
    /// Whether the user's camera is enabled.
    #[serde(default)]
    pub self_video: bool,
    /// Whether the user's permission to speak is denied.
    #[serde(default)]
    pub suppress: bool,
    /// When the user requested to speak.
    pub request_to_speak_timestamp: Option<Timestamp>,
}

/// A region in which a voice server is hosted.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceRegion {
    /// The region's ID.
    pub id: String,
    /// The region's name.
    pub name: String,
    /// Whether the region is the closest to the current user.
    pub optimal: bool,
    /// Whether the region is deprecated and should be avoided.
    pub deprecated: bool,
    /// Whether the region is a custom region.
    pub custom: bool,
}
