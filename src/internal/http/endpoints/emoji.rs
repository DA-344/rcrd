//! Emoji Resource endpoints (emojis of guilds and applications).

use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{Attach, Emoji, Snowflake};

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

    async fn application_emojis_path(&self) -> Result<String> {
        let application_id = self.application_id().await?;
        Ok(format!("/applications/{application_id}/emojis"))
    }

    /// Fetches the emojis of the application, which it can use everywhere.
    ///
    /// `GET /applications/{application.id}/emojis`
    pub async fn list_application_emojis(&self) -> Result<Vec<Emoji>> {
        #[derive(serde::Deserialize)]
        struct Emojis {
            items: Vec<Emoji>,
        }
        impl Attach for Emojis {
            fn attach(&mut self, http: &Http) {
                self.items.attach(http);
            }
        }
        let path = self.application_emojis_path().await?;
        Ok(self.request::<Emojis>(Request::get(path)).await?.items)
    }

    /// Fetches an emoji of the application.
    ///
    /// `GET /applications/{application.id}/emojis/{emoji.id}`
    pub async fn get_application_emoji(&self, emoji_id: Snowflake) -> Result<Emoji> {
        let path = self.application_emojis_path().await?;
        self.request(Request::get(format!("{path}/{emoji_id}")))
            .await
    }

    /// Creates an emoji of the application. The image is given as a data URI.
    ///
    /// `POST /applications/{application.id}/emojis`
    pub async fn create_application_emoji(&self, name: &str, image: &str) -> Result<Emoji> {
        let path = self.application_emojis_path().await?;
        let body = crate::internal::macros::json_map!({ "name": name, "image": image });
        self.request(Request::post(path).json(&body)?).await
    }

    /// Changes the name of an emoji of the application.
    ///
    /// `PATCH /applications/{application.id}/emojis/{emoji.id}`
    pub async fn modify_application_emoji(&self, emoji_id: Snowflake, name: &str) -> Result<Emoji> {
        let path = self.application_emojis_path().await?;
        let body = crate::internal::macros::json_map!({ "name": name });
        self.request(Request::patch(format!("{path}/{emoji_id}")).json(&body)?)
            .await
    }

    /// Deletes an emoji of the application.
    ///
    /// `DELETE /applications/{application.id}/emojis/{emoji.id}`
    pub async fn delete_application_emoji(&self, emoji_id: Snowflake) -> Result<()> {
        let path = self.application_emojis_path().await?;
        self.request(Request::delete(format!("{path}/{emoji_id}")))
            .await
    }
}
