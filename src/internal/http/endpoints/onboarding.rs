//! The onboarding, welcome screen, widget, vanity invite, security actions and message search of
//! guilds.

use serde::Serialize;
use serde_json::Value;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::models::{
    GuildWidget, GuildWidgetSettings, GuildWidgetStyle, IncidentsData, MessageSearch,
    NewMemberWelcome, Onboarding, OnboardingMode, Snowflake, Timestamp, VanityInvite,
    WelcomeScreen, WelcomeScreenChannel,
};

/// The parameters used to edit the onboarding of a guild.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyOnboarding {
    /// The questions, as JSON. The ones that are not in the list are deleted. New questions need an
    /// ID too, which can be any number.
    #[serde(skip_serializing_if = "is_none")]
    pub prompts: Option<Vec<Value>>,
    /// The IDs of the channels every member sees.
    #[serde(skip_serializing_if = "is_none")]
    pub default_channel_ids: Option<Vec<Snowflake>>,
    /// Whether onboarding is enabled.
    #[serde(skip_serializing_if = "is_none")]
    pub enabled: Option<bool>,
    /// What counts towards the number of channels Discord requires.
    #[serde(skip_serializing_if = "is_none")]
    pub mode: Option<OnboardingMode>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to edit the welcome screen of a guild.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyWelcomeScreen {
    /// Whether the welcome screen is enabled.
    #[serde(skip_serializing_if = "is_none")]
    pub enabled: Option<bool>,
    /// The channels shown on the screen, up to 5.
    #[serde(skip_serializing_if = "is_none")]
    pub welcome_channels: Option<Vec<WelcomeScreenChannel>>,
    /// The description of the guild shown on the screen. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub description: Option<Option<String>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to edit the widget of a guild.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyGuildWidget {
    /// Whether the widget is enabled.
    #[serde(skip_serializing_if = "is_none")]
    pub enabled: Option<bool>,
    /// The ID of the channel the widget creates invites to. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub channel_id: Option<Option<Snowflake>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to search the messages of a guild. A message has to match one value of each
/// list that is not empty.
#[derive(Debug, Clone, Default)]
pub struct SearchMessages {
    /// The text to search for.
    pub content: Option<String>,
    /// The IDs of the channels.
    pub channel_ids: Vec<Snowflake>,
    /// The IDs of the authors.
    pub author_ids: Vec<Snowflake>,
    /// The types of the authors: ``user``, ``bot`` or ``webhook``. A ``-`` before the type excludes
    /// it.
    pub author_types: Vec<String>,
    /// The IDs of the users who are mentioned.
    pub mentions: Vec<Snowflake>,
    /// What the messages contain, such as ``link``, ``embed``, ``file``, ``image`` or ``poll``. A
    /// ``-`` before the type excludes it.
    pub has: Vec<String>,
    /// Whether the messages are pinned.
    pub pinned: Option<bool>,
    /// Only return messages whose ID comes after this one.
    pub min_id: Option<Snowflake>,
    /// Only return messages whose ID comes before this one.
    pub max_id: Option<Snowflake>,
    /// Whether to include age-restricted channels.
    pub include_nsfw: Option<bool>,
    /// What the messages are sorted by, ``timestamp`` or ``relevance``.
    pub sort_by: Option<String>,
    /// The order of the messages, ``asc`` or ``desc``.
    pub sort_order: Option<String>,
    /// The number of messages to return, up to 25.
    pub limit: Option<u8>,
    /// The number of messages to skip, up to 9975.
    pub offset: Option<u16>,
}

// Discord returns the emoji of an answer as an object, but expects its fields when it is edited.
fn flatten_emojis(prompts: &mut [Value]) {
    let options = prompts
        .iter_mut()
        .filter_map(|prompt| prompt.get_mut("options")?.as_array_mut())
        .flatten()
        .filter_map(Value::as_object_mut);
    for option in options {
        if let Some(Value::Object(mut emoji)) = option.remove("emoji") {
            for (field, name) in [
                ("emoji_id", "id"),
                ("emoji_name", "name"),
                ("emoji_animated", "animated"),
            ] {
                if let Some(value) = emoji.remove(name) {
                    option.entry(field).or_insert(value);
                }
            }
        }
    }
}

impl Http {
    /// Fetches the onboarding of a guild.
    ///
    /// `GET /guilds/{guild.id}/onboarding`
    pub async fn get_guild_onboarding(&self, guild_id: Snowflake) -> Result<Onboarding> {
        self.request(Request::get(format!("/guilds/{guild_id}/onboarding")))
            .await
    }

    /// Edits the onboarding of a guild.
    ///
    /// `PUT /guilds/{guild.id}/onboarding` (`MANAGE_GUILD` and `MANAGE_ROLES`).
    pub async fn modify_guild_onboarding(
        &self,
        guild_id: Snowflake,
        params: &ModifyOnboarding,
    ) -> Result<Onboarding> {
        let mut body = params.clone();
        flatten_emojis(body.prompts.as_deref_mut().unwrap_or_default());
        let request = Request::put(format!("/guilds/{guild_id}/onboarding"))
            .json(&body)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Fetches the welcome screen of a guild.
    ///
    /// `GET /guilds/{guild.id}/welcome-screen`
    pub async fn get_guild_welcome_screen(&self, guild_id: Snowflake) -> Result<WelcomeScreen> {
        self.request(Request::get(format!("/guilds/{guild_id}/welcome-screen")))
            .await
    }

    /// Edits the welcome screen of a guild.
    ///
    /// `PATCH /guilds/{guild.id}/welcome-screen` (`MANAGE_GUILD`).
    pub async fn modify_guild_welcome_screen(
        &self,
        guild_id: Snowflake,
        params: &ModifyWelcomeScreen,
    ) -> Result<WelcomeScreen> {
        let request = Request::patch(format!("/guilds/{guild_id}/welcome-screen"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Fetches the settings of the widget of a guild.
    ///
    /// `GET /guilds/{guild.id}/widget` (`MANAGE_GUILD`).
    pub async fn get_guild_widget_settings(
        &self,
        guild_id: Snowflake,
    ) -> Result<GuildWidgetSettings> {
        self.request(Request::get(format!("/guilds/{guild_id}/widget")))
            .await
    }

    /// Edits the widget of a guild.
    ///
    /// `PATCH /guilds/{guild.id}/widget` (`MANAGE_GUILD`).
    pub async fn modify_guild_widget(
        &self,
        guild_id: Snowflake,
        params: &ModifyGuildWidget,
    ) -> Result<GuildWidgetSettings> {
        let request = Request::patch(format!("/guilds/{guild_id}/widget"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Fetches the vanity invite of a guild.
    ///
    /// `GET /guilds/{guild.id}/vanity-url` (`MANAGE_GUILD`).
    pub async fn get_guild_vanity_url(&self, guild_id: Snowflake) -> Result<VanityInvite> {
        self.request(Request::get(format!("/guilds/{guild_id}/vanity-url")))
            .await
    }

    /// Disables the invites of a guild, or direct messages between its members, for up to 24 hours.
    /// ``None`` enables them again.
    ///
    /// `PUT /guilds/{guild.id}/incident-actions` (`MANAGE_GUILD`).
    pub async fn modify_guild_incident_actions(
        &self,
        guild_id: Snowflake,
        invites_disabled_until: Option<Option<Timestamp>>,
        dms_disabled_until: Option<Option<Timestamp>>,
    ) -> Result<IncidentsData> {
        let mut body = serde_json::Map::new();
        for (name, value) in [
            ("invites_disabled_until", invites_disabled_until),
            ("dms_disabled_until", dms_disabled_until),
        ] {
            if let Some(value) = value {
                body.insert(name.into(), value.into());
            }
        }
        self.request(Request::put(format!("/guilds/{guild_id}/incident-actions")).json(&body)?)
            .await
    }

    /// Searches the messages of a guild. This waits if Discord has to index them first.
    ///
    /// `GET /guilds/{guild.id}/messages/search`
    pub async fn search_guild_messages(
        &self,
        guild_id: Snowflake,
        params: &SearchMessages,
    ) -> Result<MessageSearch> {
        let mut request = Request::get(format!("/guilds/{guild_id}/messages/search"))
            .query_opt("content", params.content.as_deref())
            .query_opt("pinned", params.pinned)
            .query_opt("min_id", params.min_id)
            .query_opt("max_id", params.max_id)
            .query_opt("include_nsfw", params.include_nsfw)
            .query_opt("sort_by", params.sort_by.as_deref())
            .query_opt("sort_order", params.sort_order.as_deref())
            .query_opt("limit", params.limit)
            .query_opt("offset", params.offset);
        for (name, ids) in [
            ("channel_id", &params.channel_ids),
            ("author_id", &params.author_ids),
            ("mentions", &params.mentions),
        ] {
            for id in ids {
                request = request.query(name, id);
            }
        }
        for (name, values) in [("author_type", &params.author_types), ("has", &params.has)] {
            for value in values {
                request = request.query(name, value);
            }
        }
        self.search(request).await
    }

    /// Fetches the public widget of a guild, which must be enabled.
    ///
    /// `GET /guilds/{guild.id}/widget.json`
    pub async fn get_guild_widget(&self, guild_id: Snowflake) -> Result<GuildWidget> {
        self.request(Request::get(format!("/guilds/{guild_id}/widget.json")).unauthenticated())
            .await
    }

    /// Downloads the image of a guild's widget as a PNG.
    ///
    /// `GET /guilds/{guild.id}/widget.png`
    pub async fn get_guild_widget_image(
        &self,
        guild_id: Snowflake,
        style: Option<&GuildWidgetStyle>,
    ) -> Result<Vec<u8>> {
        let request = Request::get(format!("/guilds/{guild_id}/widget.png"))
            .query_opt("style", style.map(GuildWidgetStyle::as_str))
            .unauthenticated();
        self.request_bytes(request).await
    }

    /// Fetches the guide shown to new members of a guild, if there is one.
    ///
    /// `GET /guilds/{guild.id}/new-member-welcome`
    pub async fn get_guild_new_member_welcome(
        &self,
        guild_id: Snowflake,
    ) -> Result<Option<NewMemberWelcome>> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/new-member-welcome"
        )))
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetched_onboarding_can_be_sent_back() {
        let mut prompts = vec![serde_json::json!({
            "id": "1", "options": [
                {"title": "a", "emoji": {"id": "2", "name": "b", "animated": true}},
                {"title": "c", "emoji": null},
                {"title": "d", "emoji_name": "e"},
            ],
        })];
        flatten_emojis(&mut prompts);
        assert_eq!(
            prompts[0]["options"],
            serde_json::json!([
                {"title": "a", "emoji_id": "2", "emoji_name": "b", "emoji_animated": true},
                {"title": "c"},
                {"title": "d", "emoji_name": "e"},
            ])
        );
    }
}
