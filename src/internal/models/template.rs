//! Guild Template Resource.

use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Snowflake, Timestamp, User};
use crate::internal::macros::api_model;

/// A template that can be used to create a guild with the same channels, roles and settings.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildTemplate {
    /// The code of the template.
    pub code: String,
    /// The template's name.
    pub name: String,
    /// The template's description.
    pub description: Option<String>,
    /// The number of times the template has been used.
    #[serde(default)]
    pub usage_count: u64,
    /// The ID of the user who created the template.
    pub creator_id: Snowflake,
    /// The user who created the template.
    pub creator: Option<User>,
    /// When the template was created.
    pub created_at: Timestamp,
    /// When the template was last synced with its guild.
    pub updated_at: Timestamp,
    /// The ID of the guild the template was created from.
    pub source_guild_id: Snowflake,
    /// The partial guild that is copied when the template is used.
    pub serialized_source_guild: serde_json::Value,
    /// Whether the guild has changes that are not in the template yet.
    pub is_dirty: Option<bool>,
}
