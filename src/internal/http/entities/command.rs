//! The methods of application commands.

use crate::internal::error::Result;
use crate::internal::http::EditApplicationCommand;
use crate::internal::models::{ApplicationCommand, GuildApplicationCommandPermissions, Snowflake};

impl ApplicationCommand {
    /// Edits the command and returns the updated version.
    pub async fn edit(&self, params: &EditApplicationCommand) -> Result<ApplicationCommand> {
        self.http()?
            .edit_application_command(self.id, params, self.guild_id)
            .await
    }

    /// Deletes the command.
    pub async fn delete(&self) -> Result<()> {
        self.http()?
            .delete_application_command(self.id, self.guild_id)
            .await
    }

    /// Fetches the permissions of the command in a guild.
    pub async fn permissions(
        &self,
        guild_id: Snowflake,
    ) -> Result<GuildApplicationCommandPermissions> {
        self.http()?
            .get_application_command_permissions(guild_id, self.id)
            .await
    }
}
