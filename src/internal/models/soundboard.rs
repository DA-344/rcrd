//! Soundboard Resource.

use crate::internal::macros::child_model;
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Snowflake, User};

/// A sound that can be played in voice channels.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundboardSound {
    /// The sound's ID.
    #[serde(rename = "sound_id")]
    pub id: Snowflake,
    /// The sound's name.
    pub name: String,
    /// The volume of the sound, from 0 to 1.
    pub volume: f64,
    /// The ID of the custom emoji of the sound.
    pub emoji_id: Option<Snowflake>,
    /// The Unicode character of the emoji of the sound.
    pub emoji_name: Option<String>,
    /// The ID of the guild the sound belongs to. Default sounds do not have one.
    pub guild_id: Option<Snowflake>,
    /// Whether the sound can be used. This can be false when the guild loses boosts.
    #[serde(default = "available")]
    pub available: bool,
    /// The user who created the sound.
    pub user: Option<User>,
}

fn available() -> bool {
    true
}

impl SoundboardSound {
    /// Returns the URL of the audio file, which is an MP3 or Ogg file.
    pub fn url(&self) -> String {
        format!("https://cdn.discordapp.com/soundboard-sounds/{}", self.id)
    }

    /// Whether the sound can be used in every guild.
    pub fn is_default(&self) -> bool {
        self.guild_id.is_none()
    }
}
