//! Sticker Resource endpoints (read + guild sticker management).

use crate::internal::error::Result;
use crate::internal::http::{Body, FileField, FileUpload, Http, Request};
use crate::internal::models::{Snowflake, Sticker};

impl Http {
    /// Fetches a sticker.
    ///
    /// `GET /stickers/{sticker.id}`
    pub async fn get_sticker(&self, sticker_id: Snowflake) -> Result<Sticker> {
        self.request(Request::get(format!("/stickers/{sticker_id}")))
            .await
    }

    /// Fetches the custom stickers of a guild.
    ///
    /// `GET /guilds/{guild.id}/stickers`
    pub async fn list_guild_stickers(&self, guild_id: Snowflake) -> Result<Vec<Sticker>> {
        self.request(Request::get(format!("/guilds/{guild_id}/stickers")))
            .await
    }

    /// Fetches a custom sticker of a guild.
    ///
    /// `GET /guilds/{guild.id}/stickers/{sticker.id}`
    pub async fn get_guild_sticker(
        &self,
        guild_id: Snowflake,
        sticker_id: Snowflake,
    ) -> Result<Sticker> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/stickers/{sticker_id}"
        )))
        .await
    }

    /// Creates a custom sticker in a guild.
    ///
    /// `POST /guilds/{guild.id}/stickers` (multipart form: `name`,
    /// `description`, `tags`, `file`; PNG/APNG/GIF/Lottie, max 512 KiB).
    pub async fn create_guild_sticker(
        &self,
        guild_id: Snowflake,
        name: &str,
        description: &str,
        tags: &str,
        file: FileUpload,
        reason: Option<&str>,
    ) -> Result<Sticker> {
        let mut request = Request::post(format!("/guilds/{guild_id}/stickers")).reason(reason);
        request.body = Body::Multipart {
            payload_json: None,
            fields: vec![
                ("name".into(), name.into()),
                ("description".into(), description.into()),
                ("tags".into(), tags.into()),
            ],
            files: vec![file],
            file_field: FileField::Named("file"),
        };
        self.request(request).await
    }

    /// Deletes a custom sticker.
    ///
    /// `DELETE /guilds/{guild.id}/stickers/{sticker.id}`
    pub async fn delete_guild_sticker(
        &self,
        guild_id: Snowflake,
        sticker_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        self.request(
            Request::delete(format!("/guilds/{guild_id}/stickers/{sticker_id}")).reason(reason),
        )
        .await
    }
}
