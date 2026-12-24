//! Sticker Resource endpoints (read + guild sticker management).

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Body, FileField, FileUpload, Http, Request};
use crate::internal::models::{Attach, Snowflake, Sticker, StickerPack};

/// The parameters used to edit a custom sticker.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyGuildSticker {
    /// The name, between 2 and 30 characters.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The description. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub description: Option<Option<String>>,
    /// The autocomplete tags of the sticker, separated by commas.
    #[serde(skip_serializing_if = "is_none")]
    pub tags: Option<String>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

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

    /// Edits a custom sticker of a guild.
    ///
    /// `PATCH /guilds/{guild.id}/stickers/{sticker.id}`
    pub async fn modify_guild_sticker(
        &self,
        guild_id: Snowflake,
        sticker_id: Snowflake,
        params: &ModifyGuildSticker,
    ) -> Result<Sticker> {
        let request = Request::patch(format!("/guilds/{guild_id}/stickers/{sticker_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Fetches the packs of standard stickers.
    ///
    /// `GET /sticker-packs`
    pub async fn list_sticker_packs(&self) -> Result<Vec<StickerPack>> {
        #[derive(serde::Deserialize)]
        struct Packs {
            sticker_packs: Vec<StickerPack>,
        }
        impl Attach for Packs {
            fn attach(&mut self, http: &Http) {
                self.sticker_packs.attach(http);
            }
        }
        let packs: Packs = self.request(Request::get("/sticker-packs")).await?;
        Ok(packs.sticker_packs)
    }

    /// Fetches a pack of standard stickers.
    ///
    /// `GET /sticker-packs/{pack.id}`
    pub async fn get_sticker_pack(&self, pack_id: Snowflake) -> Result<StickerPack> {
        self.request(Request::get(format!("/sticker-packs/{pack_id}")))
            .await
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
