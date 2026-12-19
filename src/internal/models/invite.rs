//! Invite Resource.

use crate::internal::macros::attachable;
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Snowflake, Timestamp, User};
use crate::internal::macros::{flags, int_enum};

/// An invite to a guild, group or friend list. The metadata fields are only set when Discord
/// includes them.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invite {
    /// The type of the invite.
    #[serde(rename = "type", default = "default_invite_type")]
    pub kind: InviteType,
    /// The invite's code.
    pub code: String,
    /// The partial guild the invite is for.
    pub guild: Option<serde_json::Value>,
    /// The partial channel the invite is for.
    pub channel: Option<serde_json::Value>,
    /// The user who created the invite.
    pub inviter: Option<User>,
    /// The type of target of a voice channel invite.
    pub target_type: Option<InviteTargetType>,
    /// The user whose stream is displayed for the invite.
    pub target_user: Option<User>,
    /// The embedded application opened by the invite.
    pub target_application: Option<serde_json::Value>,
    /// The approximate number of online members.
    pub approximate_presence_count: Option<u64>,
    /// The approximate number of members.
    pub approximate_member_count: Option<u64>,
    /// When the invite expires.
    pub expires_at: Option<Timestamp>,
    /// The scheduled event the invite is for.
    pub guild_scheduled_event: Option<serde_json::Value>,
    /// The invite's flags.
    pub flags: Option<GuildInviteFlags>,
    /// The partial roles given to users who accept the invite.
    #[serde(default)]
    pub roles: Vec<serde_json::Value>,

    /// The number of times the invite has been used.
    pub uses: Option<u64>,
    /// The maximum number of times the invite can be used.
    pub max_uses: Option<u64>,
    /// The number of seconds after which the invite expires.
    pub max_age: Option<u64>,
    /// Whether the invite only grants temporary membership.
    pub temporary: Option<bool>,
    /// When the invite was created.
    pub created_at: Option<Timestamp>,
}

/// Returns the type used when Discord does not send one.
fn default_invite_type() -> InviteType {
    InviteType::Guild
}

impl Invite {
    /// Returns the URL of the invite.
    pub fn url(&self) -> String {
        format!("https://discord.gg/{}", self.code)
    }
}

int_enum! {
    /// The type of an invite.
    pub enum InviteType: u8 {
        /// The invite is for a guild.
        Guild = 0,
        /// The invite is for a group direct message.
        GroupDm = 1,
        /// The invite is for adding a friend.
        Friend = 2,
    }
}

int_enum! {
    /// The type of target of a voice channel invite.
    pub enum InviteTargetType: u8 {
        /// The invite opens a user's stream.
        Stream = 1,
        /// The invite opens an embedded application.
        EmbeddedApplication = 2,
    }
}

flags! {
    /// The flags of a guild invite.
    pub struct GuildInviteFlags: u64 as int {
        /// The invite grants guest access to a voice channel.
        const IS_GUEST_INVITE = 1 << 0;
    }
}

/// An invite that was created in a channel.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InviteCreate {
    /// The ID of the channel the invite is for.
    pub channel_id: Snowflake,
    /// The invite's code.
    pub code: String,
    /// When the invite was created.
    pub created_at: Timestamp,
    /// The ID of the guild the invite is for.
    pub guild_id: Option<Snowflake>,
    /// The user who created the invite.
    pub inviter: Option<User>,
    /// The number of seconds the invite is valid for.
    pub max_age: u64,
    /// The maximum number of times the invite can be used.
    pub max_uses: u64,
    /// The type of target of a voice channel invite.
    pub target_type: Option<InviteTargetType>,
    /// The user whose stream is displayed for the invite.
    pub target_user: Option<User>,
    /// The embedded application opened by the invite.
    pub target_application: Option<serde_json::Value>,
    /// Whether the invite only grants temporary membership.
    pub temporary: bool,
    /// The number of times the invite has been used.
    pub uses: u64,
    /// When the invite expires.
    pub expires_at: Option<Timestamp>,
    /// The IDs of the roles given to users who accept the invite.
    #[serde(default)]
    pub role_ids: Vec<Snowflake>,
}
