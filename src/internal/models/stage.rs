//! Stage Instance Resource.

use crate::internal::macros::api_model;
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::Snowflake;
use crate::internal::macros::int_enum;

/// A live stage.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StageInstance {
    /// The stage instance's ID.
    pub id: Snowflake,
    /// The ID of the guild the stage instance belongs to.
    pub guild_id: Snowflake,
    /// The ID of the stage channel.
    pub channel_id: Snowflake,
    /// The stage's topic.
    pub topic: String,
    /// The stage's privacy level.
    pub privacy_level: StagePrivacyLevel,
    /// Whether Stage Discovery is disabled.
    #[serde(default)]
    pub discoverable_disabled: bool,
    /// The ID of the scheduled event of the stage.
    pub guild_scheduled_event_id: Option<Snowflake>,
}

int_enum! {
    /// The privacy level of a stage instance.
    pub enum StagePrivacyLevel: u8 {
        /// The stage is visible publicly. This level is deprecated.
        Public = 1,
        /// The stage is only visible to guild members.
        GuildOnly = 2,
    }
}
