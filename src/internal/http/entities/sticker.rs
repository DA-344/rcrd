//! The methods of stickers.

use crate::internal::error::{Error, Result};
use crate::internal::http::ModifyGuildSticker;
use crate::internal::models::{Snowflake, Sticker};

impl Sticker {
    fn known_guild_id(&self) -> Result<Snowflake> {
        self.guild_id.ok_or(Error::MissingField("guild_id"))
    }

    /// Edits the custom sticker. Only the given parameters are changed.
    pub async fn edit(&self, params: &ModifyGuildSticker) -> Result<Sticker> {
        self.http()?
            .modify_guild_sticker(self.known_guild_id()?, self.id, params)
            .await
    }

    /// Deletes the custom sticker.
    pub async fn delete(&self, reason: Option<&str>) -> Result<()> {
        self.http()?
            .delete_guild_sticker(self.known_guild_id()?, self.id, reason)
            .await
    }
}
