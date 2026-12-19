//! The methods of emojis.

use bon::bon;

use crate::internal::error::{Error, Result};
use crate::internal::models::{Emoji, Snowflake};

impl Emoji {
    /// Returns the IDs of the guild and the emoji.
    fn ids(&self) -> Result<(Snowflake, Snowflake)> {
        let guild_id = self.guild_id.ok_or(Error::MissingField("guild_id"))?;
        let id = self.id.ok_or(Error::MissingField("id"))?;
        Ok((guild_id, id))
    }
}

#[bon]
impl Emoji {
    /// Edits the custom emoji.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        /// The IDs of the roles that can use the emoji. An empty list allows everyone to use it.
        roles: Option<Vec<Snowflake>>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Emoji> {
        let (guild_id, id) = self.ids()?;
        let roles = roles
            .as_deref()
            .map(|roles| (!roles.is_empty()).then_some(roles));
        self.http()?
            .modify_guild_emoji(guild_id, id, name.as_deref(), roles, reason.as_deref())
            .await
    }

    /// Deletes the custom emoji.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        let (guild_id, id) = self.ids()?;
        self.http()?
            .delete_guild_emoji(guild_id, id, reason.as_deref())
            .await
    }
}
