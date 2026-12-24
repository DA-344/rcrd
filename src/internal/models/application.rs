//! Application Identity Profile Resource, plus the partial application object
//! found in `READY`.
//!
//! Ported from the original `internal/application.rs`. The update endpoint now
//! lives in `http::endpoints::application`; models no longer carry a client.

use crate::internal::macros::{api_model, attachable};
use macro_rules_attribute::apply;
use serde::de::{self, Deserializer};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use std::collections::HashMap;

use super::{Permissions, Snowflake, Timestamp, User};
use crate::internal::macros::{int_enum, string_enum};

/// A partial application, sent when the gateway connection is ready.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartialApplication {
    /// The application's ID.
    pub id: Snowflake,
    /// The application's flags.
    pub flags: Option<u64>,
    /// The application's flags as a decimal string, which can hold more than 53 bits.
    pub flags_new: Option<String>,
}

/// The application of the bot, with the settings of the developer portal.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Application {
    /// The application's ID.
    pub id: Snowflake,
    /// The application's name.
    pub name: String,
    /// The hash of the application's icon, if it has one.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The hash of the application's cover image, if it has one.
    #[serde(rename = "cover_image")]
    pub cover_image_hash: Option<String>,
    /// The application's description.
    #[serde(default)]
    pub description: String,
    /// The user who owns the application. If the application belongs to a team, this is a user that
    /// represents the team, and the members are in ``team``.
    pub owner: Option<User>,
    /// The team the application belongs to.
    pub team: Option<Team>,
    /// The user of the bot.
    pub bot: Option<User>,
    /// Whether anyone can add the bot to a guild.
    pub bot_public: Option<bool>,
    /// Whether adding the bot requires the whole OAuth2 code grant.
    pub bot_require_code_grant: Option<bool>,
    /// The ID of the guild linked to the application.
    pub guild_id: Option<Snowflake>,
    /// The ID of the SKU of the game, if the application is a game sold on Discord.
    pub primary_sku_id: Option<Snowflake>,
    /// The end of the URL of the store page, if the application is a game sold on Discord.
    pub slug: Option<String>,
    /// The application's flags.
    pub flags: Option<u64>,
    /// The application's flags as a decimal string, which can hold more than 53 bits.
    pub flags_new: Option<String>,
    /// The key used to verify interactions that are received over HTTP.
    pub verify_key: Option<String>,
    /// The approximate number of guilds the application was added to.
    pub approximate_guild_count: Option<u64>,
    /// The approximate number of users who added the application to their account.
    pub approximate_user_install_count: Option<u64>,
    /// The approximate number of users who authorized the application with OAuth2.
    pub approximate_user_authorization_count: Option<u64>,
    /// The URLs OAuth2 can redirect to.
    #[serde(default)]
    pub redirect_uris: Vec<String>,
    /// The origins that can use RPC.
    #[serde(default)]
    pub rpc_origins: Vec<String>,
    /// The URL that receives interactions, if they are not received by the gateway.
    pub interactions_endpoint_url: Option<String>,
    /// The URL users open to connect their account for linked roles.
    pub role_connections_verification_url: Option<String>,
    /// The URL that receives webhook events.
    pub event_webhooks_url: Option<String>,
    /// Whether webhook events are enabled.
    pub event_webhooks_status: Option<EventWebhooksStatus>,
    /// The types of webhook events the application receives.
    #[serde(default)]
    pub event_webhooks_types: Vec<String>,
    /// The tags that describe the application, up to 5.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The scopes and permissions the application asks for when it is added.
    pub install_params: Option<InstallParams>,
    /// The settings of each way to install the application. The key is ``"0"`` for guilds and
    /// ``"1"`` for users.
    #[serde(default)]
    pub integration_types_config: HashMap<String, serde_json::Value>,
    /// The URL used to add the application, if it is not the default one.
    pub custom_install_url: Option<String>,
    /// The URL of the terms of service.
    pub terms_of_service_url: Option<String>,
    /// The URL of the privacy policy.
    pub privacy_policy_url: Option<String>,
}

int_enum! {
    /// Whether an application receives webhook events.
    pub enum EventWebhooksStatus: u8 {
        /// The events are disabled.
        Disabled = 1,
        /// The events are enabled.
        Enabled = 2,
        /// The events were disabled by Discord, usually because the URL did not work.
        DisabledByDiscord = 3,
    }
}

/// The scopes and permissions an application asks for when it is added.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallParams {
    /// The OAuth2 scopes.
    #[serde(default)]
    pub scopes: Vec<String>,
    /// The permissions of the bot's role.
    pub permissions: Permissions,
}

/// A group of users who own applications together.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    /// The team's ID.
    pub id: Snowflake,
    /// The team's name.
    pub name: String,
    /// The hash of the team's icon, if it has one.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The ID of the user who owns the team.
    pub owner_user_id: Snowflake,
    /// The members of the team, including the owner and users who were only invited.
    #[serde(default)]
    pub members: Vec<TeamMember>,
}

/// A member of a team.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamMember {
    /// The user.
    pub user: User,
    /// The ID of the team.
    pub team_id: Snowflake,
    /// Whether the user accepted the invitation to the team.
    pub membership_state: TeamMembershipState,
    /// The role of the member, which is ``admin``, ``developer`` or ``read_only``. It does not tell
    /// who the owner is.
    #[serde(default)]
    pub role: String,
}

int_enum! {
    /// Whether a user is already a member of a team.
    pub enum TeamMembershipState: u8 {
        /// The user was invited to the team.
        Invited = 1,
        /// The user is a member of the team.
        Accepted = 2,
    }
}

/// A value an application stores about its users, which guilds can use as a requirement for linked
/// roles.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleConnectionMetadata {
    /// How the value is compared.
    #[serde(rename = "type")]
    pub kind: RoleConnectionMetadataType,
    /// The key of the value, up to 50 characters.
    pub key: String,
    /// The name of the value, up to 100 characters.
    pub name: String,
    /// The translations of the name, mapped by locale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name_localizations: Option<HashMap<String, String>>,
    /// The description of the value, up to 200 characters.
    pub description: String,
    /// The translations of the description, mapped by locale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description_localizations: Option<HashMap<String, String>>,
}

int_enum! {
    /// How the value of a user is compared with the one chosen by the guild.
    pub enum RoleConnectionMetadataType: u8 {
        /// The number is less than or equal to the one of the guild.
        IntegerLessThanOrEqual = 1,
        /// The number is greater than or equal to the one of the guild.
        IntegerGreaterThanOrEqual = 2,
        /// The number is equal to the one of the guild.
        IntegerEqual = 3,
        /// The number is not equal to the one of the guild.
        IntegerNotEqual = 4,
        /// The date is at least the given number of days ago.
        DatetimeLessThanOrEqual = 5,
        /// The date is at most the given number of days ago.
        DatetimeGreaterThanOrEqual = 6,
        /// The value is true.
        BooleanEqual = 7,
        /// The value is not true.
        BooleanNotEqual = 8,
    }
}

/// The link between a Discord user and their account at an identity provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationIdentity {
    /// The ID of the Discord user.
    pub user_id: Snowflake,
    /// The type of identity provider the account belongs to.
    pub provider_type: String,
    /// The ID of the identity provider.
    pub provider_id: Option<String>,
    /// The ID the identity provider issued to the user.
    pub provider_issued_user_id: String,
}

/// The profile an application stores for one of its users.
#[apply(api_model)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplicationIdentityProfile {
    /// The ID of the user the profile belongs to. This is filled in by the library when the
    /// profile is fetched.
    #[serde(skip)]
    pub user_id: Option<Snowflake>,
    /// The ID the identity provider issued to the user.
    #[serde(skip)]
    pub provider_issued_user_id: Option<String>,
    /// The user's name in the application.
    pub username: Option<String>,
    /// Additional data stored with the profile.
    pub metadata: Option<serde_json::Value>,
    /// The data displayed on the profile.
    pub data: Option<ApplicationIdentityProfileData>,
}

/// The data displayed on an application profile. Updating a profile replaces the stored data.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplicationIdentityProfileData {
    /// The main statistics of the profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<ApplicationPrimaryProfile>,
    /// Additional fields defined by the application.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<Vec<DynamicField>>,
}

/// The main statistics of an application profile. Every field is optional.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplicationPrimaryProfile {
    /// The season the statistics belong to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub season: Option<String>,
    /// The name of the player's current rank.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank_name: Option<String>,
    /// The image of the player's current rank.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank_image: Option<Media>,
    /// The name of the highest rank the player has reached.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highest_rank: Option<String>,
    /// The image of the highest rank the player has reached.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highest_rank_image: Option<Media>,
    /// The name of the character featured on the profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub featured_played_character: Option<String>,
    /// The image of the character featured on the profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub featured_played_character_image: Option<Media>,
    /// The number of hours the player has played.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub playtime_hours: Option<f64>,
    /// The total number of wins.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_wins: Option<u64>,
    /// The number of wins in the current period.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_period_wins: Option<u64>,
    /// The total number of games played.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_games: Option<u64>,
    /// The number of games played in the current period.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_period_games: Option<u64>,
    /// The total number of kills.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_kills: Option<u64>,
    /// The number of kills in the current period.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_period_kills: Option<u64>,
    /// The total number of deaths.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_deaths: Option<u64>,
    /// The number of deaths in the current period.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_period_deaths: Option<u64>,
    /// The total number of assists.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_assists: Option<u64>,
    /// The number of assists in the current period.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_period_assists: Option<u64>,
}

int_enum! {
    /// The type of value held by a dynamic profile field.
    pub enum DynamicFieldType: u8 {
        /// The field holds text.
        String = 1,
        /// The field holds a number.
        Number = 2,
        /// The field holds a media object.
        Media = 3,
    }
}

/// A field defined by the application on a profile.
#[derive(Debug, Clone, PartialEq)]
pub enum DynamicField {
    /// A field that holds text.
    String { name: String, value: String },
    /// A field that holds a number.
    Number { name: String, value: f64 },
    /// A field that holds a media object.
    Media { name: String, value: Media },
}

impl DynamicField {
    /// Returns the type of the field.
    pub fn kind(&self) -> DynamicFieldType {
        match self {
            Self::String { .. } => DynamicFieldType::String,
            Self::Number { .. } => DynamicFieldType::Number,
            Self::Media { .. } => DynamicFieldType::Media,
        }
    }

    /// Returns the name of the field.
    pub fn name(&self) -> &str {
        match self {
            Self::String { name, .. } | Self::Number { name, .. } | Self::Media { name, .. } => {
                name
            }
        }
    }
}

impl Serialize for DynamicField {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(3))?;
        map.serialize_entry("type", &self.kind())?;
        map.serialize_entry("name", self.name())?;
        match self {
            Self::String { value, .. } => map.serialize_entry("value", value)?,
            Self::Number { value, .. } => map.serialize_entry("value", value)?,
            Self::Media { value, .. } => map.serialize_entry("value", value)?,
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for DynamicField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(rename = "type")]
            kind: DynamicFieldType,
            name: String,
            value: serde_json::Value,
        }

        let raw = Raw::deserialize(deserializer)?;
        let value = raw.value;
        Ok(match raw.kind {
            DynamicFieldType::String => Self::String {
                name: raw.name,
                value: serde_json::from_value(value).map_err(de::Error::custom)?,
            },
            DynamicFieldType::Number => Self::Number {
                name: raw.name,
                value: serde_json::from_value(value).map_err(de::Error::custom)?,
            },
            DynamicFieldType::Media => Self::Media {
                name: raw.name,
                value: serde_json::from_value(value).map_err(de::Error::custom)?,
            },
            DynamicFieldType::Unknown(other) => {
                return Err(de::Error::custom(format!(
                    "unknown dynamic field type {other}"
                )));
            }
        })
    }
}

/// A piece of media referenced by URL.
#[apply(attachable)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Media {
    /// The media's URL, which must be publicly reachable.
    pub url: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dynamic_field_uses_integer_type() {
        let field = DynamicField::Number {
            name: "elo".into(),
            value: 1500.0,
        };
        let json = serde_json::to_value(&field).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"type": 2, "name": "elo", "value": 1500.0})
        );
        let back: DynamicField = serde_json::from_value(json).unwrap();
        assert_eq!(back, field);
    }
}

/// An activity that is running in a channel.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityInstance {
    /// The ID of the application.
    pub application_id: Snowflake,
    /// The ID of the instance.
    pub instance_id: String,
    /// The ID of the launch.
    pub launch_id: String,
    /// Where the activity is running.
    pub location: ActivityLocation,
    /// The IDs of the users who are in the activity.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub users: Vec<Snowflake>,
}

/// Where an activity is running.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityLocation {
    /// The ID of the location.
    pub id: String,
    /// The type of the location.
    pub kind: ActivityLocationKind,
    /// The ID of the channel.
    pub channel_id: Option<Snowflake>,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
}

string_enum! {
    /// The type of the place where an activity is running.
    pub enum ActivityLocationKind {
        /// The activity is running in a channel of a guild.
        GuildChannel = "gc",
        /// The activity is running in a direct message.
        PrivateChannel = "pc",
        /// The activity is running in a party.
        Party = "party",
    }
}

/// The values a user has connected to an application for linked roles.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleConnection {
    /// The name of the platform.
    pub platform_name: Option<String>,
    /// The user's name on the platform.
    pub platform_username: Option<String>,
    /// The values by their key, as text.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub metadata: HashMap<String, String>,
}

/// What an access token can be used for.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthorizationInfo {
    /// The application, which only has some of its fields.
    pub application: serde_json::Value,
    /// The scopes the user has authorized.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub scopes: Vec<String>,
    /// When the access token expires.
    pub expires: Timestamp,
    /// The user, if the token has the scope ``identify``.
    pub user: Option<User>,
}

/// The OpenID Connect data of a user.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenIdUser {
    /// The user's ID.
    pub sub: Snowflake,
    /// The user's email address, if the token has the scope ``email``.
    pub email: Option<String>,
    /// Whether the email address is verified.
    pub email_verified: Option<bool>,
    /// The user's username.
    pub preferred_username: Option<String>,
    /// The user's display name.
    pub nickname: Option<String>,
    /// The URL of the user's avatar.
    pub picture: Option<String>,
    /// The user's language.
    pub locale: Option<String>,
}
