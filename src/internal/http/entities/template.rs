//! The methods of guild templates.

use crate::internal::error::Result;
use crate::internal::models::GuildTemplate;

impl GuildTemplate {
    /// Updates the template with the current channels, roles and settings of its guild.
    pub async fn sync(&self) -> Result<GuildTemplate> {
        self.http()?
            .sync_guild_template(self.source_guild_id, &self.code)
            .await
    }

    /// Edits the name and description of the template.
    pub async fn edit(
        &self,
        name: Option<&str>,
        description: Option<Option<&str>>,
    ) -> Result<GuildTemplate> {
        self.http()?
            .modify_guild_template(self.source_guild_id, &self.code, name, description)
            .await
    }

    /// Deletes the template.
    pub async fn delete(&self) -> Result<GuildTemplate> {
        self.http()?
            .delete_guild_template(self.source_guild_id, &self.code)
            .await
    }
}
