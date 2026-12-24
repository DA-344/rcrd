//! Sticker Resource.

use crate::internal::macros::{api_model, child_model};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Snowflake, User};
use crate::internal::macros::int_enum;

/// A sticker that can be sent in messages.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sticker {
    /// The sticker's ID.
    pub id: Snowflake,
    /// The ID of the pack a standard sticker belongs to.
    pub pack_id: Option<Snowflake>,
    /// The sticker's name.
    pub name: String,
    /// The sticker's description.
    pub description: Option<String>,
    /// The autocomplete tags of the sticker, separated by commas.
    #[serde(default)]
    pub tags: String,
    /// The sticker's type.
    #[serde(rename = "type")]
    pub kind: StickerType,
    /// The sticker's file format.
    pub format_type: StickerFormatType,
    /// Whether the sticker can be used. This can be false when the guild loses boosts.
    pub available: Option<bool>,
    /// The ID of the guild the sticker belongs to.
    pub guild_id: Option<Snowflake>,
    /// The user who uploaded the sticker.
    pub user: Option<User>,
    /// The sticker's position within its pack.
    pub sort_value: Option<i64>,
}

/// A pack of standard stickers.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickerPack {
    /// The pack's ID.
    pub id: Snowflake,
    /// The stickers of the pack.
    #[serde(default)]
    pub stickers: Vec<Sticker>,
    /// The pack's name.
    pub name: String,
    /// The ID of the SKU of the pack.
    pub sku_id: Snowflake,
    /// The ID of the sticker shown as the icon of the pack.
    pub cover_sticker_id: Option<Snowflake>,
    /// The pack's description.
    pub description: Option<String>,
    /// The ID of the banner of the pack.
    pub banner_asset_id: Option<Snowflake>,
}

/// The minimal information needed to display a sticker.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickerItem {
    /// The sticker's ID.
    pub id: Snowflake,
    /// The sticker's name.
    pub name: String,
    /// The sticker's file format.
    pub format_type: StickerFormatType,
}

int_enum! {
    /// The type of a sticker.
    pub enum StickerType: u8 {
        /// An official sticker that belongs to a pack.
        Standard = 1,
        /// A sticker uploaded to a guild.
        Guild = 2,
    }
}

int_enum! {
    /// The file format of a sticker.
    pub enum StickerFormatType: u8 {
        /// A PNG image.
        Png = 1,
        /// An animated PNG image.
        Apng = 2,
        /// A Lottie animation.
        Lottie = 3,
        /// A GIF image.
        Gif = 4,
    }
}
