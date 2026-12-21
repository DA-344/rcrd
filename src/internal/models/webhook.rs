//! Webhook Resource (channel webhooks; outgoing "webhook events" are not
//! covered).

use crate::internal::macros::child_model;
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Snowflake, User};
use crate::internal::macros::int_enum;

/// A webhook, which can post messages without a bot user.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Webhook {
    /// The webhook's ID.
    pub id: Snowflake,
    /// The type of the webhook.
    #[serde(rename = "type")]
    pub kind: WebhookType,
    /// The ID of the guild the webhook belongs to.
    pub guild_id: Option<Snowflake>,
    /// The ID of the channel the webhook posts to.
    pub channel_id: Option<Snowflake>,
    /// The user who created the webhook. This is not set when fetching a webhook with its
    /// token.
    pub user: Option<User>,
    /// The webhook's name.
    pub name: Option<String>,
    /// The hash of the webhook's avatar, if it has one.
    #[serde(rename = "avatar")]
    pub avatar_hash: Option<String>,
    /// The webhook's token. This is only set for incoming webhooks.
    pub token: Option<String>,
    /// The ID of the application that created the webhook.
    pub application_id: Option<Snowflake>,
    /// The partial guild of the followed channel.
    pub source_guild: Option<serde_json::Value>,
    /// The partial channel that is followed.
    pub source_channel: Option<serde_json::Value>,
    /// The URL used to execute the webhook. This is only returned by the webhook OAuth2 flow.
    pub url: Option<String>,
}

impl Webhook {
    /// `(id, token)` if this webhook can be executed without a bot token.
    pub fn credentials(&self) -> Option<(Snowflake, &str)> {
        self.token.as_deref().map(|token| (self.id, token))
    }
}

int_enum! {
    /// The type of a webhook.
    pub enum WebhookType: u8 {
        /// A webhook that can post messages to a channel with a token.
        Incoming = 1,
        /// An internal webhook that posts messages from a followed channel.
        ChannelFollower = 2,
        /// A webhook used to respond to interactions.
        Application = 3,
    }
}

/// Parses a webhook URL (`https://discord.com/api/webhooks/{id}/{token}`)
/// into `(id, token)`.
pub fn parse_webhook_url(url: &str) -> Option<(Snowflake, String)> {
    let rest = url.split("/webhooks/").nth(1)?;
    let mut parts = rest.split(['/', '?']);
    let id = parts.next()?.parse().ok()?;
    let token = parts.next().filter(|t| !t.is_empty())?;
    Some((Snowflake(id), token.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_webhook_url() {
        let (id, token) =
            parse_webhook_url("https://discord.com/api/webhooks/123/abc-DEF?wait=true").unwrap();
        assert_eq!(id, Snowflake(123));
        assert_eq!(token, "abc-DEF");
        assert!(parse_webhook_url("https://discord.com/api/webhooks/123").is_none());
    }
}
