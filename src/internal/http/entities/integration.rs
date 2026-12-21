//! The methods of integrations.

use bon::bon;

use crate::internal::error::{Error, Result};
use crate::internal::models::Integration;

#[bon]
impl Integration {
    /// Removes the integration from the guild, along with its webhooks and its bot.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        let guild_id = self.guild_id.ok_or(Error::MissingField("guild_id"))?;
        self.http()?
            .delete_guild_integration(guild_id, self.id, reason.as_deref())
            .await
    }
}
