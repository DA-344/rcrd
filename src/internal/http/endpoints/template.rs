//! Guild Template Resource endpoints.

use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::models::emoji::percent_encode;
use crate::internal::models::{GuildTemplate, Snowflake};

impl Http {
    /// Fetches a template.
    ///
    /// `GET /guilds/templates/{template.code}`
    pub async fn get_guild_template(&self, code: &str) -> Result<GuildTemplate> {
        let path = format!("/guilds/templates/{}", percent_encode(code));
        self.request(Request::get(path)).await
    }

    /// Fetches the templates of a guild.
    ///
    /// `GET /guilds/{guild.id}/templates`
    pub async fn list_guild_templates(&self, guild_id: Snowflake) -> Result<Vec<GuildTemplate>> {
        self.request(Request::get(format!("/guilds/{guild_id}/templates")))
            .await
    }

    /// Creates a template of a guild. A guild can only have one.
    ///
    /// `POST /guilds/{guild.id}/templates`
    pub async fn create_guild_template(
        &self,
        guild_id: Snowflake,
        name: &str,
        description: Option<&str>,
    ) -> Result<GuildTemplate> {
        let mut body = crate::internal::macros::json_map!({ "name": name });
        if let Some(description) = description {
            body.insert("description".into(), description.into());
        }
        let request = Request::post(format!("/guilds/{guild_id}/templates")).json(&body)?;
        self.request(request).await
    }

    /// Updates a template with the current channels, roles and settings of its guild.
    ///
    /// `PUT /guilds/{guild.id}/templates/{template.code}`
    pub async fn sync_guild_template(
        &self,
        guild_id: Snowflake,
        code: &str,
    ) -> Result<GuildTemplate> {
        let path = format!("/guilds/{guild_id}/templates/{}", percent_encode(code));
        self.request(Request::put(path)).await
    }

    /// Edits the name and description of a template.
    ///
    /// `PATCH /guilds/{guild.id}/templates/{template.code}`
    pub async fn modify_guild_template(
        &self,
        guild_id: Snowflake,
        code: &str,
        name: Option<&str>,
        description: Option<Option<&str>>,
    ) -> Result<GuildTemplate> {
        let mut body = serde_json::Map::new();
        if let Some(name) = name {
            body.insert("name".into(), name.into());
        }
        if let Some(description) = description {
            body.insert("description".into(), description.into());
        }
        let path = format!("/guilds/{guild_id}/templates/{}", percent_encode(code));
        self.request(Request::patch(path).json(&body)?).await
    }

    /// Deletes a template.
    ///
    /// `DELETE /guilds/{guild.id}/templates/{template.code}`
    pub async fn delete_guild_template(
        &self,
        guild_id: Snowflake,
        code: &str,
    ) -> Result<GuildTemplate> {
        let path = format!("/guilds/{guild_id}/templates/{}", percent_encode(code));
        self.request(Request::delete(path)).await
    }
}
