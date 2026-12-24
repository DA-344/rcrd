//! Application command endpoints. Every command route exists globally and for
//! a single guild, which is selected with `guild_id`.

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{
    ApplicationCommand, ApplicationCommandOption, ApplicationCommandPermission,
    ApplicationCommandType, ApplicationIntegrationType, CommandDefinition,
    GuildApplicationCommandPermissions, InteractionContextType, Localizations, Permissions,
    Snowflake,
};

/// The parameters used to edit a command. Fields that are not set are not changed.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EditApplicationCommand {
    /// The command's name.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The translations of the command's name.
    #[serde(skip_serializing_if = "is_none")]
    pub name_localizations: Option<Option<Localizations>>,
    /// The command's description.
    #[serde(skip_serializing_if = "is_none")]
    pub description: Option<String>,
    /// The translations of the command's description.
    #[serde(skip_serializing_if = "is_none")]
    pub description_localizations: Option<Option<Localizations>>,
    /// The options of the command. This replaces every existing option.
    #[serde(skip_serializing_if = "is_none")]
    pub options: Option<Vec<ApplicationCommandOption>>,
    /// The permissions a member needs to use the command. ``Some(None)`` allows everyone.
    #[serde(skip_serializing_if = "is_none")]
    pub default_member_permissions: Option<Option<Permissions>>,
    /// Whether the command can only be used in age-restricted channels.
    #[serde(skip_serializing_if = "is_none")]
    pub nsfw: Option<bool>,
    /// The installation types the command is available for.
    #[serde(skip_serializing_if = "is_none")]
    pub integration_types: Option<Vec<ApplicationIntegrationType>>,
    /// The contexts in which the command can be used.
    #[serde(skip_serializing_if = "is_none")]
    pub contexts: Option<Vec<InteractionContextType>>,
}

impl Http {
    async fn commands_path(&self, guild_id: Option<Snowflake>) -> Result<String> {
        let application_id = self.application_id().await?;
        Ok(match guild_id {
            Some(guild_id) => format!("/applications/{application_id}/guilds/{guild_id}/commands"),
            None => format!("/applications/{application_id}/commands"),
        })
    }

    /// Fetches the registered commands.
    ///
    /// `GET /applications/{application.id}/commands`
    pub async fn get_application_commands(
        &self,
        guild_id: Option<Snowflake>,
        with_localizations: bool,
    ) -> Result<Vec<ApplicationCommand>> {
        let path = self.commands_path(guild_id).await?;
        self.request(
            Request::get(path).query_opt("with_localizations", with_localizations.then_some(true)),
        )
        .await
    }

    /// Fetches a command.
    ///
    /// `GET /applications/{application.id}/commands/{command.id}`
    pub async fn get_application_command(
        &self,
        command_id: Snowflake,
        guild_id: Option<Snowflake>,
    ) -> Result<ApplicationCommand> {
        let path = self.commands_path(guild_id).await?;
        self.request(Request::get(format!("{path}/{command_id}")))
            .await
    }

    /// Registers a command. A command with the same type and name is replaced.
    ///
    /// `POST /applications/{application.id}/commands`
    pub async fn create_application_command(
        &self,
        command: &CommandDefinition,
        guild_id: Option<Snowflake>,
    ) -> Result<ApplicationCommand> {
        let path = self.commands_path(guild_id).await?;
        // A command with the same name is replaced, so sending it twice is safe.
        self.request(Request::post(path).json(command)?.retry(true))
            .await
    }

    /// Edits a command.
    ///
    /// `PATCH /applications/{application.id}/commands/{command.id}`
    pub async fn edit_application_command(
        &self,
        command_id: Snowflake,
        params: &EditApplicationCommand,
        guild_id: Option<Snowflake>,
    ) -> Result<ApplicationCommand> {
        let path = self.commands_path(guild_id).await?;
        self.request(Request::patch(format!("{path}/{command_id}")).json(params)?)
            .await
    }

    /// Deletes a command.
    ///
    /// `DELETE /applications/{application.id}/commands/{command.id}`
    pub async fn delete_application_command(
        &self,
        command_id: Snowflake,
        guild_id: Option<Snowflake>,
    ) -> Result<()> {
        let path = self.commands_path(guild_id).await?;
        self.request(Request::delete(format!("{path}/{command_id}")))
            .await
    }

    /// Replaces every registered command. Commands that are not in the list are deleted.
    ///
    /// `PUT /applications/{application.id}/commands`
    pub async fn bulk_overwrite_application_commands(
        &self,
        commands: &[CommandDefinition],
        guild_id: Option<Snowflake>,
    ) -> Result<Vec<ApplicationCommand>> {
        let path = self.commands_path(guild_id).await?;
        self.request(Request::put(path).json(&commands)?).await
    }

    /// Replaces every registered command like
    /// [`bulk_overwrite_application_commands`](Self::bulk_overwrite_application_commands), but
    /// keeps the entry point command of the app, which Discord does not allow removing this way.
    pub async fn sync_application_commands(
        &self,
        commands: &[CommandDefinition],
        guild_id: Option<Snowflake>,
    ) -> Result<Vec<ApplicationCommand>> {
        let is_entry_point = |kind| kind == ApplicationCommandType::PrimaryEntryPoint;
        let mut commands = commands.to_vec();
        // Only global commands can be entry points.
        if guild_id.is_none() && !commands.iter().any(|command| is_entry_point(command.kind)) {
            let existing = self.get_application_commands(None, true).await?;
            commands.extend(
                existing
                    .into_iter()
                    .filter(|command| is_entry_point(command.kind))
                    .map(CommandDefinition::from),
            );
        }
        self.bulk_overwrite_application_commands(&commands, guild_id)
            .await
    }

    /// Fetches the permissions of every command that has any in a guild.
    ///
    /// `GET /applications/{application.id}/guilds/{guild.id}/commands/permissions`
    pub async fn get_guild_application_command_permissions(
        &self,
        guild_id: Snowflake,
    ) -> Result<Vec<GuildApplicationCommandPermissions>> {
        let path = self.commands_path(Some(guild_id)).await?;
        self.request(Request::get(format!("{path}/permissions")))
            .await
    }

    /// Fetches the permissions of a command in a guild.
    ///
    /// `GET /applications/{application.id}/guilds/{guild.id}/commands/{command.id}/permissions`
    pub async fn get_application_command_permissions(
        &self,
        guild_id: Snowflake,
        command_id: Snowflake,
    ) -> Result<GuildApplicationCommandPermissions> {
        let path = self.commands_path(Some(guild_id)).await?;
        self.request(Request::get(format!("{path}/{command_id}/permissions")))
            .await
    }

    /// Replaces the permissions of a command in a guild. This needs an access token with the scope
    /// ``applications.commands.permissions.update``.
    ///
    /// `PUT /applications/{application.id}/guilds/{guild.id}/commands/{command.id}/permissions`
    pub async fn edit_application_command_permissions(
        &self,
        application_id: Snowflake,
        guild_id: Snowflake,
        command_id: Snowflake,
        permissions: &[ApplicationCommandPermission],
    ) -> Result<GuildApplicationCommandPermissions> {
        let path = format!(
            "/applications/{application_id}/guilds/{guild_id}/commands/{command_id}/permissions"
        );
        let body = json_map!({ "permissions": permissions });
        self.request(Request::put(path).json(&body)?).await
    }
}
