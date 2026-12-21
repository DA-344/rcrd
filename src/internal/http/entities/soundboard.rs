//! The methods of soundboard sounds.

use bon::bon;

use crate::internal::error::{Error, Result};
use crate::internal::http::ModifySoundboardSound;
use crate::internal::models::{Snowflake, SoundboardSound};

impl SoundboardSound {
    fn known_guild_id(&self) -> Result<Snowflake> {
        self.guild_id.ok_or(Error::MissingField("guild_id"))
    }

    /// Fetches the sound again. Default sounds can not be fetched.
    pub async fn refresh(&self) -> Result<SoundboardSound> {
        self.http()?
            .get_guild_soundboard_sound(self.known_guild_id()?, self.id)
            .await
    }

    /// Downloads the sound.
    pub async fn read(&self) -> Result<Vec<u8>> {
        self.http()?.download(&self.url()).await
    }

    /// Plays the sound in a voice channel the client is connected to.
    pub async fn play(&self, channel_id: Snowflake) -> Result<()> {
        self.http()?
            .send_soundboard_sound(channel_id, self.id, self.guild_id)
            .await
    }
}

#[bon]
impl SoundboardSound {
    /// Edits the sound. Only the given parameters are changed.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        volume: Option<f64>,
        emoji_id: Option<Snowflake>,
        #[builder(into)] emoji_name: Option<String>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<SoundboardSound> {
        let params = ModifySoundboardSound {
            name,
            volume: volume.map(Some),
            emoji_id: emoji_id.map(Some),
            emoji_name: emoji_name.map(Some),
            reason,
        };
        self.http()?
            .modify_guild_soundboard_sound(self.known_guild_id()?, self.id, &params)
            .await
    }

    /// Deletes the sound.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        self.http()?
            .delete_guild_soundboard_sound(self.known_guild_id()?, self.id, reason.as_deref())
            .await
    }
}
