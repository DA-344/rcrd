//! Soundboard Resource endpoints.

use serde::{Deserialize, Serialize};

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{Attach, Snowflake, SoundboardSound};

/// The parameters used to create a soundboard sound.
#[derive(Debug, Clone, Serialize)]
pub struct CreateSoundboardSound {
    /// The name of the sound.
    pub name: String,
    /// The MP3 or Ogg file, as a data URI.
    pub sound: String,
    /// The volume of the sound, from 0 to 1.
    #[serde(skip_serializing_if = "is_none")]
    pub volume: Option<f64>,
    /// The ID of the custom emoji of the sound.
    #[serde(skip_serializing_if = "is_none")]
    pub emoji_id: Option<Snowflake>,
    /// The Unicode character of the emoji of the sound.
    #[serde(skip_serializing_if = "is_none")]
    pub emoji_name: Option<String>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to edit a soundboard sound.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifySoundboardSound {
    /// The name of the sound.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The volume of the sound, from 0 to 1.
    #[serde(skip_serializing_if = "is_none")]
    pub volume: Option<Option<f64>>,
    /// The ID of the custom emoji of the sound.
    #[serde(skip_serializing_if = "is_none")]
    pub emoji_id: Option<Option<Snowflake>>,
    /// The Unicode character of the emoji of the sound.
    #[serde(skip_serializing_if = "is_none")]
    pub emoji_name: Option<Option<String>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

#[derive(Deserialize)]
struct Sounds {
    items: Vec<SoundboardSound>,
}

impl Attach for Sounds {
    fn attach(&mut self, http: &Http) {
        self.items.attach(http);
    }
}

impl Http {
    /// Plays a soundboard sound in a voice channel the client is connected to. The ID of the guild
    /// is required if the sound is from another guild.
    ///
    /// `POST /channels/{channel.id}/send-soundboard-sound`
    pub async fn send_soundboard_sound(
        &self,
        channel_id: Snowflake,
        sound_id: Snowflake,
        source_guild_id: Option<Snowflake>,
    ) -> Result<()> {
        let mut body = json_map!({ "sound_id": sound_id });
        if let Some(guild_id) = source_guild_id {
            body.insert("source_guild_id".into(), guild_id.to_string().into());
        }
        let request =
            Request::post(format!("/channels/{channel_id}/send-soundboard-sound")).json(&body)?;
        self.request(request).await
    }

    /// Fetches the soundboard sounds that everyone can use.
    ///
    /// `GET /soundboard-default-sounds`
    pub async fn list_default_soundboard_sounds(&self) -> Result<Vec<SoundboardSound>> {
        self.request(Request::get("/soundboard-default-sounds"))
            .await
    }

    /// Fetches the soundboard sounds of a guild.
    ///
    /// `GET /guilds/{guild.id}/soundboard-sounds`
    pub async fn list_guild_soundboard_sounds(
        &self,
        guild_id: Snowflake,
    ) -> Result<Vec<SoundboardSound>> {
        let sounds: Sounds = self
            .request(Request::get(format!(
                "/guilds/{guild_id}/soundboard-sounds"
            )))
            .await?;
        Ok(sounds.items.in_guild(guild_id))
    }

    /// Fetches a soundboard sound of a guild.
    ///
    /// `GET /guilds/{guild.id}/soundboard-sounds/{sound.id}`
    pub async fn get_guild_soundboard_sound(
        &self,
        guild_id: Snowflake,
        sound_id: Snowflake,
    ) -> Result<SoundboardSound> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/soundboard-sounds/{sound_id}"
        )))
        .await
        .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Creates a soundboard sound in a guild.
    ///
    /// `POST /guilds/{guild.id}/soundboard-sounds`
    pub async fn create_guild_soundboard_sound(
        &self,
        guild_id: Snowflake,
        params: &CreateSoundboardSound,
    ) -> Result<SoundboardSound> {
        let request = Request::post(format!("/guilds/{guild_id}/soundboard-sounds"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Edits a soundboard sound.
    ///
    /// `PATCH /guilds/{guild.id}/soundboard-sounds/{sound.id}`
    pub async fn modify_guild_soundboard_sound(
        &self,
        guild_id: Snowflake,
        sound_id: Snowflake,
        params: &ModifySoundboardSound,
    ) -> Result<SoundboardSound> {
        let request = Request::patch(format!("/guilds/{guild_id}/soundboard-sounds/{sound_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Deletes a soundboard sound.
    ///
    /// `DELETE /guilds/{guild.id}/soundboard-sounds/{sound.id}`
    pub async fn delete_guild_soundboard_sound(
        &self,
        guild_id: Snowflake,
        sound_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!("/guilds/{guild_id}/soundboard-sounds/{sound_id}"))
            .reason(reason);
        self.request(request).await
    }
}
