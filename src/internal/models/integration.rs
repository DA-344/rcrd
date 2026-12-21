//! Integrations (Guild Resource, Integration Object).

use crate::internal::macros::{attachable, child_model, int_enum, string_enum};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Snowflake, Timestamp, User};

/// A connection of a guild to an app or to a service such as Twitch.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Integration {
    /// The integration's ID.
    pub id: Snowflake,
    /// The ID of the guild the integration belongs to. This is filled in by the library when
    /// Discord does not send it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The integration's name.
    pub name: String,
    /// The type of the integration.
    #[serde(rename = "type")]
    pub kind: IntegrationType,
    /// Whether the integration is enabled.
    #[serde(default)]
    pub enabled: bool,
    /// Whether the integration is syncing. This is not set for apps.
    pub syncing: Option<bool>,
    /// The ID of the role given to subscribers. This is not set for apps.
    pub role_id: Option<Snowflake>,
    /// Whether emojis are synced, which is only possible for Twitch. This is not set for apps.
    pub enable_emoticons: Option<bool>,
    /// What happens to members whose subscription expires. This is not set for apps.
    pub expire_behavior: Option<IntegrationExpireBehavior>,
    /// The number of days before a subscription expires. This is not set for apps.
    pub expire_grace_period: Option<u32>,
    /// The user who added the integration. This is not sent by the gateway.
    pub user: Option<User>,
    /// The account of the integration.
    pub account: IntegrationAccount,
    /// When the integration was last synced. This is not set for apps.
    pub synced_at: Option<Timestamp>,
    /// The number of subscribers. This is not set for apps.
    pub subscriber_count: Option<u64>,
    /// Whether the integration was revoked. This is not set for apps.
    pub revoked: Option<bool>,
    /// The application of the integration, if it is an app.
    pub application: Option<IntegrationApplication>,
    /// The OAuth2 scopes the application was authorised for.
    #[serde(default)]
    pub scopes: Vec<String>,
}

string_enum! {
    /// The type of an integration.
    pub enum IntegrationType {
        /// The integration is a Twitch channel.
        Twitch = "twitch",
        /// The integration is a YouTube channel.
        Youtube = "youtube",
        /// The integration is an app.
        Discord = "discord",
        /// The integration is for the subscriptions of the guild.
        GuildSubscription = "guild_subscription",
    }
}

int_enum! {
    /// What happens to members whose subscription expires.
    pub enum IntegrationExpireBehavior: u8 {
        /// The role is removed from the member.
        RemoveRole = 0,
        /// The member is kicked.
        Kick = 1,
    }
}

/// The account of an integration.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationAccount {
    /// The account's ID, which is not always a Discord ID.
    pub id: String,
    /// The account's name.
    pub name: String,
}

/// The application of an integration.
#[apply(crate::internal::macros::api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationApplication {
    /// The application's ID.
    pub id: Snowflake,
    /// The application's name.
    pub name: String,
    /// The hash of the application's icon, if it has one.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The application's description.
    #[serde(default)]
    pub description: String,
    /// The bot of the application.
    pub bot: Option<User>,
}

/// An integration in an audit log, with only some of its fields.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartialIntegration {
    /// The integration's ID.
    pub id: Snowflake,
    /// The integration's name.
    pub name: String,
    /// The type of the integration.
    #[serde(rename = "type")]
    pub kind: IntegrationType,
    /// The account of the integration.
    pub account: IntegrationAccount,
    /// The ID of the application of the integration, if it is an app.
    pub application_id: Option<Snowflake>,
}
