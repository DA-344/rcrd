//! Presence and Activity objects (Gateway Events > Presence).

use crate::internal::macros::attachable;
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{PartialUser, Snowflake};
use crate::internal::macros::{flags, int_enum, string_enum};

string_enum! {
    /// The status of a user.
    pub enum Status {
        /// The user is online.
        Online = "online",
        /// The user does not want to be disturbed.
        DoNotDisturb = "dnd",
        /// The user is idle.
        Idle = "idle",
        /// The user appears offline to others. This value is only used when setting a presence.
        Invisible = "invisible",
        /// The user is offline.
        Offline = "offline",
    }
}

/// A user's activity. Bots can only set the name, state, type and URL.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity {
    /// The activity's name.
    pub name: String,
    /// The type of the activity.
    #[serde(rename = "type")]
    pub kind: ActivityType,
    /// The URL of the stream. This is only used by streaming activities.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// When the activity was added to the user's session, in Unix milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    /// When the activity started and ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamps: Option<ActivityTimestamps>,
    /// The ID of the application the activity belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application_id: Option<Snowflake>,
    /// The field that is displayed in the member list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_display_type: Option<StatusDisplayType>,
    /// What the user is currently doing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// The URL opened when clicking the details.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details_url: Option<String>,
    /// The user's current party status, or the text of a custom status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// The URL opened when clicking the state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_url: Option<String>,
    /// The emoji of a custom status.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emoji: Option<ActivityEmoji>,
    /// The party the user is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub party: Option<ActivityParty>,
    /// The images of the activity and their hover texts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assets: Option<ActivityAssets>,
    /// The secrets used to join and spectate the activity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secrets: Option<ActivitySecrets>,
    /// Whether the activity is an instanced game session.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instance: Option<bool>,
    /// The activity's flags.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<ActivityFlags>,
    /// The labels of the buttons shown on the activity.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<serde_json::Value>,
}

impl Activity {
    /// Creates the base activity with the supplied name and type.
    fn base(kind: ActivityType, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind,
            url: None,
            created_at: None,
            timestamps: None,
            application_id: None,
            status_display_type: None,
            details: None,
            details_url: None,
            state: None,
            state_url: None,
            emoji: None,
            party: None,
            assets: None,
            secrets: None,
            instance: None,
            flags: None,
            buttons: Vec::new(),
        }
    }

    /// "Playing {name}".
    pub fn playing(name: impl Into<String>) -> Self {
        Self::base(ActivityType::Playing, name)
    }

    /// "Streaming {details}"; only Twitch and YouTube URLs work.
    pub fn streaming(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            url: Some(url.into()),
            ..Self::base(ActivityType::Streaming, name)
        }
    }

    /// "Listening to {name}".
    pub fn listening(name: impl Into<String>) -> Self {
        Self::base(ActivityType::Listening, name)
    }

    /// "Watching {name}".
    pub fn watching(name: impl Into<String>) -> Self {
        Self::base(ActivityType::Watching, name)
    }

    /// "Competing in {name}".
    pub fn competing(name: impl Into<String>) -> Self {
        Self::base(ActivityType::Competing, name)
    }

    /// A custom status showing `state`.
    pub fn custom(state: impl Into<String>) -> Self {
        Self {
            state: Some(state.into()),
            ..Self::base(ActivityType::Custom, "Custom Status")
        }
    }
}

int_enum! {
    /// The type of an activity, which determines how it is displayed.
    pub enum ActivityType: u8 {
        /// Displayed as "Playing {name}".
        Playing = 0,
        /// Displayed as "Streaming {details}".
        Streaming = 1,
        /// Displayed as "Listening to {name}".
        Listening = 2,
        /// Displayed as "Watching {name}".
        Watching = 3,
        /// Displayed as the emoji and state of a custom status.
        Custom = 4,
        /// Displayed as "Competing in {name}".
        Competing = 5,
    }
}

int_enum! {
    /// The field of an activity that is displayed in the member list.
    pub enum StatusDisplayType: u8 {
        /// The name of the activity is displayed.
        Name = 0,
        /// The state of the activity is displayed.
        State = 1,
        /// The details of the activity are displayed.
        Details = 2,
    }
}

/// The start and end times of an activity.
#[apply(attachable)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct ActivityTimestamps {
    /// When the activity started, in Unix milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<u64>,
    /// When the activity ends, in Unix milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<u64>,
}

/// The emoji of a custom status.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityEmoji {
    /// The emoji's name.
    pub name: String,
    /// The emoji's ID. This is not set for Unicode emojis.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Snowflake>,
    /// Whether the emoji is animated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animated: Option<bool>,
}

/// The party of an activity.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityParty {
    /// The party's ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The current and maximum size of the party.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<[u32; 2]>,
}

/// The images of an activity and their hover texts.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActivityAssets {
    /// The large image, as an asset ID or a media proxy image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_image: Option<String>,
    /// The text shown when hovering over the large image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_text: Option<String>,
    /// The URL opened when clicking the large image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub large_url: Option<String>,
    /// The small image, as an asset ID or a media proxy image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_image: Option<String>,
    /// The text shown when hovering over the small image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_text: Option<String>,
    /// The URL opened when clicking the small image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_url: Option<String>,
    /// The banner image shown on activity invites.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite_cover_image: Option<String>,
}

/// The secrets used to join and spectate an activity.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActivitySecrets {
    /// The secret for joining the party.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    /// The secret for spectating the game.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spectate: Option<String>,
    /// The secret for a specific instanced match.
    #[serde(rename = "match", skip_serializing_if = "Option::is_none")]
    pub match_secret: Option<String>,
}

flags! {
    /// The flags of an activity.
    pub struct ActivityFlags: u64 as int {
        /// The activity is an instanced game session.
        const INSTANCE = 1 << 0;
        /// The activity can be joined.
        const JOIN = 1 << 1;
        /// The activity can be spectated.
        const SPECTATE = 1 << 2;
        /// Users can ask to join the activity.
        const JOIN_REQUEST = 1 << 3;
        /// The activity can be synchronised with, such as listening along.
        const SYNC = 1 << 4;
        /// The activity can be played.
        const PLAY = 1 << 5;
        /// The party can be joined by friends.
        const PARTY_PRIVACY_FRIENDS = 1 << 6;
        /// The party can be joined by users in the same voice channel.
        const PARTY_PRIVACY_VOICE_CHANNEL = 1 << 7;
        /// The activity is an embedded activity.
        const EMBEDDED = 1 << 8;
    }
}

/// A user's status on each platform. A field is not set when the user is offline on that
/// platform.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientStatus {
    /// The user's status on desktop.
    pub desktop: Option<Status>,
    /// The user's status on mobile.
    pub mobile: Option<Status>,
    /// The user's status on the web, or the status of a bot.
    pub web: Option<Status>,
    /// The user's status on a VR headset.
    pub vr: Option<Status>,
}

/// The status and activities of a user. The user can be partial.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Presence {
    /// The user the presence belongs to.
    pub user: PartialUser,
    /// The ID of the guild the presence belongs to.
    pub guild_id: Option<Snowflake>,
    /// The user's status.
    pub status: Option<Status>,
    /// The user's current activities.
    #[serde(default)]
    pub activities: Vec<Activity>,
    /// The user's status on each platform.
    #[serde(default)]
    pub client_status: ClientStatus,
}
