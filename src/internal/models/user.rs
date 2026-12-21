//! User Resource.

use crate::internal::macros::{api_model, attachable};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::Snowflake;
use crate::internal::macros::{flags, int_enum};

/// A Discord user.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    /// The user's ID.
    pub id: Snowflake,
    /// The user's username.
    pub username: String,
    /// The user's discriminator. This is ``"0"`` for users with a unique username.
    #[serde(default)]
    pub discriminator: String,
    /// The user's display name. For bots, this is the application's name.
    pub global_name: Option<String>,
    /// The hash of the user's avatar, if it has one.
    #[serde(rename = "avatar")]
    pub avatar_hash: Option<String>,
    /// Whether the user is a bot.
    #[serde(default)]
    pub bot: bool,
    /// Whether the user is an official Discord system user.
    #[serde(default)]
    pub system: bool,
    /// Whether the user has multi-factor authentication enabled.
    pub mfa_enabled: Option<bool>,
    /// The hash of the user's banner, if it has one.
    #[serde(rename = "banner")]
    pub banner_hash: Option<String>,
    /// The user's banner colour as an RGB integer.
    pub accent_color: Option<u32>,
    /// The user's selected language.
    pub locale: Option<String>,
    /// Whether the user's email address is verified.
    pub verified: Option<bool>,
    /// The user's email address. This requires the ``email`` OAuth2 scope.
    pub email: Option<String>,
    /// The user's flags.
    pub flags: Option<UserFlags>,
    /// The type of Nitro subscription the user has.
    pub premium_type: Option<PremiumType>,
    /// The flags that are visible on the user's account.
    pub public_flags: Option<UserFlags>,
    /// The user's avatar decoration.
    pub avatar_decoration_data: Option<AvatarDecorationData>,
    /// The user's collectibles.
    pub collectibles: Option<Collectibles>,
    /// The guild tag displayed by the user.
    pub primary_guild: Option<UserPrimaryGuild>,
}

impl User {
    /// The name shown in the client: global name, falling back to username.
    pub fn display_name(&self) -> &str {
        self.global_name.as_deref().unwrap_or(&self.username)
    }

    /// `<@id>` mention string.
    pub fn mention(&self) -> String {
        format!("<@{}>", self.id)
    }
}

flags! {
    /// The flags of a user, most of which are shown as profile badges.
    pub struct UserFlags: u64 as int {
        /// The user is a Discord employee.
        const STAFF = 1 << 0;
        /// The user owns a partnered guild.
        const PARTNER = 1 << 1;
        /// The user is a member of HypeSquad Events.
        const HYPESQUAD = 1 << 2;
        /// The user is a level 1 bug hunter.
        const BUG_HUNTER_LEVEL_1 = 1 << 3;
        /// The user is a member of HypeSquad Bravery.
        const HYPESQUAD_ONLINE_HOUSE_1 = 1 << 6;
        /// The user is a member of HypeSquad Brilliance.
        const HYPESQUAD_ONLINE_HOUSE_2 = 1 << 7;
        /// The user is a member of HypeSquad Balance.
        const HYPESQUAD_ONLINE_HOUSE_3 = 1 << 8;
        /// The user subscribed to Nitro before tiers were introduced.
        const PREMIUM_EARLY_SUPPORTER = 1 << 9;
        /// The user represents a team.
        const TEAM_PSEUDO_USER = 1 << 10;
        /// The user is a level 2 bug hunter.
        const BUG_HUNTER_LEVEL_2 = 1 << 14;
        /// The user is a verified bot.
        const VERIFIED_BOT = 1 << 16;
        /// The user is an early verified bot developer.
        const VERIFIED_DEVELOPER = 1 << 17;
        /// The user is a Moderator Programs alumnus.
        const CERTIFIED_MODERATOR = 1 << 18;
        /// The bot only uses HTTP interactions and is shown as online in the member list.
        const BOT_HTTP_INTERACTIONS = 1 << 19;
    }
}

int_enum! {
    /// The type of Nitro subscription a user has.
    pub enum PremiumType: u8 {
        /// The user does not have Nitro.
        None = 0,
        /// The user has Nitro Classic.
        NitroClassic = 1,
        /// The user has Nitro.
        Nitro = 2,
        /// The user has Nitro Basic.
        NitroBasic = 3,
    }
}

/// The guild whose tag a user displays.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPrimaryGuild {
    /// The ID of the guild.
    pub identity_guild_id: Option<Snowflake>,
    /// Whether the user displays the guild's tag. This is not set if the tag was cleared by
    /// Discord.
    pub identity_enabled: Option<bool>,
    /// The text of the tag, up to four characters.
    pub tag: Option<String>,
    /// The hash of the tag's badge.
    #[serde(rename = "badge")]
    pub badge_hash: Option<String>,
}

/// A user's avatar decoration.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvatarDecorationData {
    /// The hash of the decoration's image.
    #[serde(rename = "asset")]
    pub asset_hash: String,
    /// The ID of the decoration's SKU.
    pub sku_id: Snowflake,
}

/// The collectibles of a user, excluding avatar decorations and profile effects.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Collectibles {
    /// The user's nameplate.
    pub nameplate: Option<Nameplate>,
}

/// A user's nameplate.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Nameplate {
    /// The ID of the nameplate's SKU.
    pub sku_id: Snowflake,
    /// The path of the nameplate's asset.
    pub asset: String,
    /// The label of the nameplate.
    pub label: String,
    /// The background colour of the nameplate.
    pub palette: String,
}

/// An account a user has connected to their profile. Fetching connections requires the
/// ``connections`` OAuth2 scope.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    /// The ID of the connected account.
    pub id: String,
    /// The name of the connected account.
    pub name: String,
    /// The service the account belongs to.
    #[serde(rename = "type")]
    pub kind: String,
    /// Whether the connection has been revoked.
    pub revoked: Option<bool>,
    /// The partial integrations of the connection.
    #[serde(default)]
    pub integrations: Vec<serde_json::Value>,
    /// Whether the connection is verified.
    pub verified: bool,
    /// Whether friend sync is enabled.
    pub friend_sync: bool,
    /// Whether activities of the service are shown in the user's presence.
    pub show_activity: bool,
    /// Whether the connection has a corresponding OAuth2 token at the service.
    pub two_way_link: bool,
    /// Who can see the connection.
    pub visibility: ConnectionVisibility,
}

int_enum! {
    /// The visibility of a connection on a user's profile.
    pub enum ConnectionVisibility: u8 {
        /// The connection is only visible to the user.
        None = 0,
        /// The connection is visible to everyone.
        Everyone = 1,
    }
}

/// A user of which only the ID is guaranteed to be set.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartialUser {
    /// The user's ID.
    pub id: Snowflake,
    /// The remaining fields, as sent by Discord.
    #[serde(flatten)]
    pub fields: serde_json::Map<String, serde_json::Value>,
}
