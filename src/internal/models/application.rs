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

use super::Snowflake;
use crate::internal::macros::int_enum;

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
    /// Serializes the value in the format used by Discord.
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
    /// Deserializes the value from the format used by Discord.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// The data of a dynamic field before its type is known.
        #[derive(Deserialize)]
        struct Raw {
            /// The type of the field.
            #[serde(rename = "type")]
            kind: DynamicFieldType,
            /// The name of the field.
            name: String,
            /// The value of the field.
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

    /// Checks dynamic field uses integer type.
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
