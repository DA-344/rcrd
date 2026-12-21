//! Auto Moderation Resource.

use crate::internal::macros::{api_model, attachable, child_model, int_enum};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::Snowflake;

/// A rule that checks the content of a guild and acts on what it matches.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoModerationRule {
    /// The rule's ID.
    pub id: Snowflake,
    /// The ID of the guild the rule belongs to.
    pub guild_id: Snowflake,
    /// The rule's name.
    pub name: String,
    /// The ID of the user who created the rule.
    pub creator_id: Snowflake,
    /// What the rule checks.
    pub event_type: AutoModerationEventType,
    /// The type of content that triggers the rule.
    pub trigger_type: AutoModerationTriggerType,
    /// The settings of the trigger. Which fields are used depends on the type of the trigger.
    #[serde(default)]
    pub trigger_metadata: AutoModerationTriggerMetadata,
    /// The actions that are taken when the rule is triggered.
    #[serde(default)]
    pub actions: Vec<AutoModerationAction>,
    /// Whether the rule is enabled.
    #[serde(default)]
    pub enabled: bool,
    /// The IDs of the roles that are not affected by the rule.
    #[serde(default)]
    pub exempt_roles: Vec<Snowflake>,
    /// The IDs of the channels that are not affected by the rule.
    #[serde(default)]
    pub exempt_channels: Vec<Snowflake>,
}

int_enum! {
    /// The content an auto moderation rule checks.
    pub enum AutoModerationEventType: u8 {
        /// The rule checks messages that are sent or edited.
        MessageSend = 1,
        /// The rule checks the profiles of members when they are edited.
        MemberUpdate = 2,
    }
}

int_enum! {
    /// The type of content that triggers an auto moderation rule.
    pub enum AutoModerationTriggerType: u8 {
        /// The content contains words from a list of keywords.
        Keyword = 1,
        /// The content is generic spam.
        Spam = 3,
        /// The content contains words from a list made by Discord.
        KeywordPreset = 4,
        /// The content contains more unique mentions than allowed.
        MentionSpam = 5,
        /// The profile of the member contains words from a list of keywords.
        MemberProfile = 6,
    }
}

int_enum! {
    /// A list of words made by Discord.
    pub enum AutoModerationKeywordPreset: u8 {
        /// Words that are considered swearing or cursing.
        Profanity = 1,
        /// Words that refer to sexually explicit behaviour or activity.
        SexualContent = 2,
        /// Personal insults, or words that are considered hate speech.
        Slurs = 3,
    }
}

/// The settings of the trigger of an auto moderation rule.
#[apply(attachable)]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AutoModerationTriggerMetadata {
    /// The texts that trigger the rule, up to 1000. A text can start or end with ``*`` to match
    /// parts of words. This is used by keyword and member profile triggers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keyword_filter: Vec<String>,
    /// The regular expressions that trigger the rule, up to 10. This is used by keyword and member
    /// profile triggers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regex_patterns: Vec<String>,
    /// The lists of words that trigger the rule. This is used by keyword preset triggers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<AutoModerationKeywordPreset>,
    /// The texts that do not trigger the rule. This is used by keyword, keyword preset and member
    /// profile triggers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allow_list: Vec<String>,
    /// The number of unique role and user mentions that are allowed in a message, up to 50. This
    /// is used by mention spam triggers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention_total_limit: Option<u32>,
    /// Whether mention raids are detected automatically. This is used by mention spam triggers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mention_raid_protection_enabled: Option<bool>,
}

/// An action that is taken when an auto moderation rule is triggered.
#[apply(attachable)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoModerationAction {
    /// The type of the action.
    #[serde(rename = "type")]
    pub kind: AutoModerationActionType,
    /// The settings of the action. Which fields are used depends on the type of the action.
    #[serde(default)]
    pub metadata: AutoModerationActionMetadata,
}

impl AutoModerationAction {
    fn new(kind: AutoModerationActionType, metadata: AutoModerationActionMetadata) -> Self {
        Self { kind, metadata }
    }

    /// Creates an action that blocks the message, and shows an explanation of up to 150 characters
    /// to its author.
    pub fn block_message(custom_message: Option<String>) -> Self {
        Self::new(
            AutoModerationActionType::BlockMessage,
            AutoModerationActionMetadata {
                custom_message,
                ..Default::default()
            },
        )
    }

    /// Creates an action that sends the content to a channel.
    pub fn send_alert(channel_id: Snowflake) -> Self {
        Self::new(
            AutoModerationActionType::SendAlertMessage,
            AutoModerationActionMetadata {
                channel_id: Some(channel_id),
                ..Default::default()
            },
        )
    }

    /// Creates an action that times out the member, for up to 2419200 seconds (4 weeks).
    pub fn timeout(duration_seconds: u32) -> Self {
        Self::new(
            AutoModerationActionType::Timeout,
            AutoModerationActionMetadata {
                duration_seconds: Some(duration_seconds),
                ..Default::default()
            },
        )
    }

    /// Creates an action that prevents the member from interacting with the guild.
    pub fn block_member_interaction() -> Self {
        Self::new(
            AutoModerationActionType::BlockMemberInteraction,
            Default::default(),
        )
    }
}

int_enum! {
    /// The type of an auto moderation action.
    pub enum AutoModerationActionType: u8 {
        /// The message is blocked.
        BlockMessage = 1,
        /// The content is sent to a channel.
        SendAlertMessage = 2,
        /// The member is timed out.
        Timeout = 3,
        /// The member can not use text, voice or other interactions.
        BlockMemberInteraction = 4,
    }
}

/// The settings of an auto moderation action.
#[apply(attachable)]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AutoModerationActionMetadata {
    /// The ID of the channel alerts are sent to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Snowflake>,
    /// The duration of the timeout, in seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u32>,
    /// The explanation shown to members whose message is blocked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_message: Option<String>,
}

/// An action that was taken because an auto moderation rule was triggered.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoModerationActionExecution {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The action that was taken.
    pub action: AutoModerationAction,
    /// The ID of the rule that was triggered.
    pub rule_id: Snowflake,
    /// The type of the trigger of the rule.
    pub rule_trigger_type: AutoModerationTriggerType,
    /// The ID of the user whose content triggered the rule.
    pub user_id: Snowflake,
    /// The ID of the channel the content was sent in.
    pub channel_id: Option<Snowflake>,
    /// The ID of the message, if it was not blocked and the content is from a message.
    pub message_id: Option<Snowflake>,
    /// The ID of the alert sent by the rule, if the action sends one.
    pub alert_system_message_id: Option<Snowflake>,
    /// The content that triggered the rule. This is empty if the message content intent is not
    /// enabled.
    #[serde(default)]
    pub content: String,
    /// The keyword or regular expression that was matched.
    pub matched_keyword: Option<String>,
    /// The part of the content that was matched. This is empty if the message content intent is
    /// not enabled.
    pub matched_content: Option<String>,
}
