//! Integration endpoints (Guild Resource).

use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::models::{Integration, Snowflake};

impl Http {
    /// Fetches the integrations of a guild. Only the first 50 are returned.
    ///
    /// `GET /guilds/{guild.id}/integrations`
    pub async fn get_guild_integrations(&self, guild_id: Snowflake) -> Result<Vec<Integration>> {
        self.request(Request::get(format!("/guilds/{guild_id}/integrations")))
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Removes an integration from a guild, along with its webhooks and its bot.
    ///
    /// `DELETE /guilds/{guild.id}/integrations/{integration.id}`
    pub async fn delete_guild_integration(
        &self,
        guild_id: Snowflake,
        integration_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!("/guilds/{guild_id}/integrations/{integration_id}"))
            .reason(reason);
        self.request(request).await
    }
}
