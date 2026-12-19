//! Gateway send events ("commands").

use serde::{Deserialize, Serialize};

use super::{Intents, OpCode};
use crate::internal::LIBRARY_NAME;
use crate::internal::error::{Error, Result};
use crate::internal::models::{Activity, Snowflake, Status};

/// The maximum size of a payload sent to the gateway, in bytes.
pub const MAX_PAYLOAD_SIZE: usize = 4096;

/// The payload that starts a new gateway session.
#[derive(Debug, Clone, Serialize)]
pub struct Identify {
    /// The bot token.
    pub token: String,
    /// The properties of the connection.
    pub properties: IdentifyProperties,
    /// Whether the connection supports compressed payloads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compress: Option<bool>,
    /// The number of members above which a guild no longer sends its offline members, between
    /// 50 and 250.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_threshold: Option<u8>,
    /// The ID of the shard and the total number of shards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shard: Option<[u32; 2]>,
    /// The initial presence of the client.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presence: Option<UpdatePresence>,
    /// The gateway intents to subscribe to.
    pub intents: Intents,
    /// The gateway capabilities to request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capabilities: Option<u64>,
}

/// The properties that describe the client to the gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentifyProperties {
    /// The operating system.
    pub os: String,
    /// The name of the library.
    pub browser: String,
    /// The name of the library.
    pub device: String,
}

impl Default for IdentifyProperties {
    /// Returns the default value.
    fn default() -> Self {
        Self {
            os: std::env::consts::OS.to_owned(),
            browser: LIBRARY_NAME.to_owned(),
            device: LIBRARY_NAME.to_owned(),
        }
    }
}

/// The payload that resumes a disconnected gateway session.
#[derive(Debug, Clone, Serialize)]
pub struct Resume {
    /// The bot token.
    pub token: String,
    /// The ID of the session to resume.
    pub session_id: String,
    /// The last sequence number received.
    pub seq: u64,
}

/// The payload that requests members of a guild. Discord answers with guild members chunk
/// events.
#[derive(Debug, Clone, Serialize)]
pub struct RequestGuildMembers {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The text usernames must start with. An empty text with a limit of 0 requests every
    /// member, which requires the guild members intent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// The maximum number of members to return.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Whether to include the presences of the members. This requires the guild presences
    /// intent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presences: Option<bool>,
    /// The IDs of the users to request, up to 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_ids: Option<Vec<Snowflake>>,
    /// The nonce used to identify the answer, up to 32 bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
}

impl RequestGuildMembers {
    /// Creates a request for every member of a guild. This requires the guild members intent.
    pub fn all(guild_id: Snowflake) -> Self {
        Self {
            guild_id,
            query: Some(String::new()),
            limit: Some(0),
            presences: None,
            user_ids: None,
            nonce: None,
        }
    }

    /// Creates a request for members whose username starts with the given text.
    pub fn query(guild_id: Snowflake, query: impl Into<String>, limit: u32) -> Self {
        Self {
            guild_id,
            query: Some(query.into()),
            limit: Some(limit),
            presences: None,
            user_ids: None,
            nonce: None,
        }
    }

    /// Creates a request for specific users.
    pub fn users(guild_id: Snowflake, user_ids: Vec<Snowflake>) -> Self {
        Self {
            guild_id,
            query: None,
            limit: None,
            presences: None,
            user_ids: Some(user_ids),
            nonce: None,
        }
    }
}

/// The options for requesting members of a guild.
#[derive(Debug, Clone, Default)]
pub struct GuildMemberRequest {
    /// The text usernames must start with. An empty text matches every member.
    pub query: Option<String>,
    /// The maximum number of members to return.
    pub limit: Option<u32>,
    /// The IDs of the users to request, instead of searching by username.
    pub user_ids: Option<Vec<Snowflake>>,
    /// Whether to include the presences of the members.
    pub presences: Option<bool>,
    /// The nonce used to identify the answer.
    pub nonce: Option<String>,
}

impl GuildMemberRequest {
    /// Creates the gateway command for a guild.
    pub fn for_guild(self, guild_id: Snowflake) -> RequestGuildMembers {
        let mut request = match (self.user_ids, self.query) {
            (Some(user_ids), None) => RequestGuildMembers::users(guild_id, user_ids),
            (user_ids, query) => RequestGuildMembers {
                user_ids,
                ..RequestGuildMembers::query(
                    guild_id,
                    query.unwrap_or_default(),
                    self.limit.unwrap_or(0),
                )
            },
        };
        request.limit = self.limit.or(request.limit);
        request.presences = self.presences;
        request.nonce = self.nonce;
        request
    }
}

/// The payload that joins, moves between or leaves voice channels.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateVoiceState {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The ID of the channel to join, or nothing to disconnect.
    pub channel_id: Option<Snowflake>,
    /// Whether the client is muted.
    pub self_mute: bool,
    /// Whether the client is deafened.
    pub self_deaf: bool,
}

/// The payload that updates the presence of the client.
#[derive(Debug, Clone, Serialize)]
pub struct UpdatePresence {
    /// When the client went idle in Unix milliseconds, or nothing if it is not idle.
    pub since: Option<u64>,
    /// The activities of the client.
    pub activities: Vec<Activity>,
    /// The new status of the client.
    pub status: Status,
    /// Whether the client is AFK.
    pub afk: bool,
}

impl UpdatePresence {
    /// Creates a presence with a status and an optional activity.
    pub fn new(status: Status, activity: Option<Activity>) -> Self {
        Self {
            since: None,
            activities: activity.into_iter().collect(),
            status,
            afk: false,
        }
    }
}

/// The payload that requests the soundboard sounds of guilds.
#[derive(Debug, Clone, Serialize)]
pub struct RequestSoundboardSounds {
    /// The IDs of the guilds.
    pub guild_ids: Vec<Snowflake>,
}

/// The payload that requests additional information about the channels of a guild.
#[derive(Debug, Clone, Serialize)]
pub struct RequestChannelInfo {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The fields to request. These can be ``status`` and ``voice_start_time``.
    pub fields: Vec<String>,
}

/// A command that can be sent to the gateway.
#[derive(Debug, Clone)]
pub enum Command {
    /// Keeps the connection alive. Contains the last sequence number.
    Heartbeat(Option<u64>),
    /// Starts a new session.
    Identify(Box<Identify>),
    /// Updates the presence of the client.
    UpdatePresence(UpdatePresence),
    /// Joins, moves between or leaves voice channels.
    UpdateVoiceState(UpdateVoiceState),
    /// Resumes a disconnected session.
    Resume(Resume),
    /// Requests members of a guild.
    RequestGuildMembers(RequestGuildMembers),
    /// Requests the soundboard sounds of guilds.
    RequestSoundboardSounds(RequestSoundboardSounds),
    /// Requests additional information about the channels of a guild.
    RequestChannelInfo(RequestChannelInfo),
}

impl Command {
    /// Returns the opcode of the command.
    pub fn opcode(&self) -> OpCode {
        match self {
            Self::Heartbeat(_) => OpCode::Heartbeat,
            Self::Identify(_) => OpCode::Identify,
            Self::UpdatePresence(_) => OpCode::PresenceUpdate,
            Self::UpdateVoiceState(_) => OpCode::VoiceStateUpdate,
            Self::Resume(_) => OpCode::Resume,
            Self::RequestGuildMembers(_) => OpCode::RequestGuildMembers,
            Self::RequestSoundboardSounds(_) => OpCode::RequestSoundboardSounds,
            Self::RequestChannelInfo(_) => OpCode::RequestChannelInfo,
        }
    }

    /// Converts the command to JSON. An error is returned if it is larger than 4096 bytes.
    pub fn to_json(&self) -> Result<String> {
        /// The envelope of a command sent to the gateway.
        #[derive(Serialize)]
        struct Payload<'a, T: Serialize> {
            /// The opcode of the command.
            op: OpCode,
            /// The data of the command.
            d: &'a T,
        }
        let op = self.opcode();
        let json = match self {
            Self::Heartbeat(seq) => serde_json::to_string(&Payload { op, d: seq }),
            Self::Identify(d) => serde_json::to_string(&Payload { op, d }),
            Self::UpdatePresence(d) => serde_json::to_string(&Payload { op, d }),
            Self::UpdateVoiceState(d) => serde_json::to_string(&Payload { op, d }),
            Self::Resume(d) => serde_json::to_string(&Payload { op, d }),
            Self::RequestGuildMembers(d) => serde_json::to_string(&Payload { op, d }),
            Self::RequestSoundboardSounds(d) => serde_json::to_string(&Payload { op, d }),
            Self::RequestChannelInfo(d) => serde_json::to_string(&Payload { op, d }),
        }?;
        if json.len() > MAX_PAYLOAD_SIZE {
            return Err(Error::Other(format!(
                "gateway payload is {} bytes, over the 4096 byte limit",
                json.len()
            )));
        }
        Ok(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks serializes payloads.
    #[test]
    fn serializes_payloads() {
        let json = Command::Heartbeat(None).to_json().unwrap();
        assert_eq!(json, r#"{"op":1,"d":null}"#);

        let voice = Command::UpdateVoiceState(UpdateVoiceState {
            guild_id: Snowflake(41771983423143937),
            channel_id: None,
            self_mute: false,
            self_deaf: true,
        });
        let value: serde_json::Value = serde_json::from_str(&voice.to_json().unwrap()).unwrap();
        assert_eq!(value["op"], 4);
        assert_eq!(value["d"]["guild_id"], "41771983423143937");
        assert!(value["d"]["channel_id"].is_null());

        let presence = Command::UpdatePresence(UpdatePresence::new(
            Status::Idle,
            Some(Activity::playing("chess")),
        ));
        let value: serde_json::Value = serde_json::from_str(&presence.to_json().unwrap()).unwrap();
        assert_eq!(value["d"]["status"], "idle");
        assert_eq!(
            value["d"]["activities"][0],
            serde_json::json!({"name": "chess", "type": 0})
        );
        assert!(value["d"]["since"].is_null());
    }
}
