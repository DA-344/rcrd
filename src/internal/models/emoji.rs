//! Emoji Resource.

use crate::internal::macros::api_model;
use macro_rules_attribute::apply;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{Snowflake, User};

/// An emoji. Emojis of reactions can be partial, in which case only the ID and name are set.
/// The name can be missing if a custom emoji was deleted.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Emoji {
    /// The emoji's ID. This is not set for Unicode emojis.
    pub id: Option<Snowflake>,
    /// The ID of the guild the custom emoji belongs to. This is filled in by the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The emoji's name, or the Unicode character itself.
    pub name: Option<String>,
    /// The IDs of the roles that can use the emoji.
    #[serde(default)]
    pub roles: Vec<Snowflake>,
    /// The user who created the emoji.
    pub user: Option<User>,
    /// Whether the emoji must be wrapped in colons.
    pub require_colons: Option<bool>,
    /// Whether the emoji is managed by an integration.
    pub managed: Option<bool>,
    /// Whether the emoji is animated.
    #[serde(default)]
    pub animated: bool,
    /// Whether the emoji can be used. This can be false when the guild loses boosts.
    pub available: Option<bool>,
}

impl Emoji {
    /// Returns the string used to write the emoji in a message.
    pub fn mention(&self) -> String {
        match (self.id, &self.name) {
            (Some(id), Some(name)) if self.animated => format!("<a:{name}:{id}>"),
            (Some(id), Some(name)) => format!("<:{name}:{id}>"),
            (Some(id), None) => format!("<:_:{id}>"),
            (None, Some(name)) => name.clone(),
            (None, None) => String::new(),
        }
    }

    /// Returns the emoji as a reaction, if it has a name.
    pub fn as_reaction(&self) -> Option<ReactionEmoji> {
        match (self.id, &self.name) {
            (Some(id), name) => Some(ReactionEmoji::Custom {
                name: name.clone().unwrap_or_else(|| "_".into()),
                id,
            }),
            (None, Some(name)) => Some(ReactionEmoji::Unicode(name.clone())),
            (None, None) => None,
        }
    }
}

/// The identifier of an emoji used in a reaction.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReactionEmoji {
    /// A Unicode emoji.
    Unicode(String),
    /// A custom emoji, identified by its name and ID.
    Custom { name: String, id: Snowflake },
}

impl ReactionEmoji {
    /// Returns the emoji as it is written in a URL.
    pub fn to_path_segment(&self) -> String {
        match self {
            Self::Unicode(emoji) => percent_encode(emoji),
            Self::Custom { name, id } => format!("{}:{id}", percent_encode(name)),
        }
    }
}

impl fmt::Display for ReactionEmoji {
    /// Formats the value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unicode(emoji) => f.write_str(emoji),
            Self::Custom { name, id } => write!(f, "{name}:{id}"),
        }
    }
}

impl From<String> for ReactionEmoji {
    /// Converts the given value.
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

impl From<&String> for ReactionEmoji {
    /// Converts the given value.
    fn from(value: &String) -> Self {
        Self::from(value.as_str())
    }
}

impl From<&str> for ReactionEmoji {
    /// Parses a Unicode emoji, or a custom emoji string such as ``name:id`` or ``<:name:id>``.
    fn from(value: &str) -> Self {
        let trimmed = value.trim_start_matches('<').trim_end_matches('>');
        let trimmed = trimmed.strip_prefix("a:").unwrap_or(trimmed);
        let trimmed = trimmed.strip_prefix(':').unwrap_or(trimmed);
        if let Some((name, id)) = trimmed.rsplit_once(':')
            && let Ok(id) = id.parse::<u64>()
        {
            return Self::Custom {
                name: name.to_owned(),
                id: Snowflake(id),
            };
        }
        Self::Unicode(value.to_owned())
    }
}

/// Encodes text for use in a URL.
pub(crate) fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks reaction parsing and encoding.
    #[test]
    fn reaction_parsing_and_encoding() {
        assert_eq!(
            ReactionEmoji::from("<a:wave:123>"),
            ReactionEmoji::Custom {
                name: "wave".into(),
                id: Snowflake(123)
            }
        );
        assert_eq!(
            ReactionEmoji::from("wave:123").to_path_segment(),
            "wave:123"
        );
        assert_eq!(ReactionEmoji::from("🔥").to_path_segment(), "%F0%9F%94%A5");
    }
}
