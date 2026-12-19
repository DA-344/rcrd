//! Emoji Resource endpoints (guild emojis).

use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{Emoji, Snowflake};

impl Http {
    /// Fetches the custom emojis of a guild.
    ///
    /// `GET /guilds/{guild.id}/emojis`
    pub async fn list_guild_emojis(&self, guild_id: Snowflake) -> Result<Vec<Emoji>> {
        self.request(Request::get(format!("/guilds/{guild_id}/emojis")))
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Fetches a custom emoji of a guild.
    ///
    /// `GET /guilds/{guild.id}/emojis/{emoji.id}`
    pub async fn get_guild_emoji(&self, guild_id: Snowflake, emoji_id: Snowflake) -> Result<Emoji> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/emojis/{emoji_id}"
        )))
        .await
        .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Creates a custom emoji in a guild.
    ///
    /// `POST /guilds/{guild.id}/emojis`; `image` is 128x128 image data.
    pub async fn create_guild_emoji(
        &self,
        guild_id: Snowflake,
        name: &str,
        image: &str,
        roles: &[Snowflake],
        reason: Option<&str>,
    ) -> Result<Emoji> {
        let body = json_map!({ "name": name, "image": image, "roles": roles });
        let request = Request::post(format!("/guilds/{guild_id}/emojis"))
            .json(&body)?
            .reason(reason);
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Edits a custom emoji.
    ///
    /// `PATCH /guilds/{guild.id}/emojis/{emoji.id}`; `roles: Some(None)`
    /// clears the role restriction.
    pub async fn modify_guild_emoji(
        &self,
        guild_id: Snowflake,
        emoji_id: Snowflake,
        name: Option<&str>,
        roles: Option<Option<&[Snowflake]>>,
        reason: Option<&str>,
    ) -> Result<Emoji> {
        let mut body = serde_json::Map::new();
        if let Some(name) = name {
            body.insert("name".into(), name.into());
        }
        if let Some(roles) = roles {
            body.insert("roles".into(), serde_json::to_value(roles)?);
        }
        let request = Request::patch(format!("/guilds/{guild_id}/emojis/{emoji_id}"))
            .json(&body)?
            .reason(reason);
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Deletes a custom emoji.
    ///
    /// `DELETE /guilds/{guild.id}/emojis/{emoji.id}`
    pub async fn delete_guild_emoji(
        &self,
        guild_id: Snowflake,
        emoji_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request =
            Request::delete(format!("/guilds/{guild_id}/emojis/{emoji_id}")).reason(reason);
        self.request(request).await
    }
}
