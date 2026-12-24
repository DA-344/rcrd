//! The onboarding, welcome screen, widget and vanity invite of a guild.

use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Emoji, PartialEmoji, Snowflake, Status};
use crate::internal::macros::{attachable, int_enum, string_enum};

/// The questions and default channels shown to new members of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Onboarding {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The questions members answer when they join, and in the channel list.
    #[serde(default)]
    pub prompts: Vec<OnboardingPrompt>,
    /// The IDs of the channels every member sees.
    #[serde(default)]
    pub default_channel_ids: Vec<Snowflake>,
    /// Whether onboarding is enabled.
    pub enabled: bool,
    /// What counts towards the number of channels Discord requires.
    pub mode: OnboardingMode,
}

int_enum! {
    /// What counts towards the number of channels that are required to enable onboarding.
    pub enum OnboardingMode: u8 {
        /// Only the default channels count.
        Default = 0,
        /// The default channels and the channels of the questions count.
        Advanced = 1,
    }
}

/// A question of the onboarding of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingPrompt {
    /// The question's ID.
    pub id: Snowflake,
    /// The type of the question.
    #[serde(rename = "type")]
    pub kind: OnboardingPromptType,
    /// The answers that can be chosen.
    #[serde(default)]
    pub options: Vec<OnboardingPromptOption>,
    /// The text of the question.
    pub title: String,
    /// Whether only one answer can be chosen.
    #[serde(default)]
    pub single_select: bool,
    /// Whether the question must be answered before joining.
    #[serde(default)]
    pub required: bool,
    /// Whether the question is shown to new members. It is only in the channel list otherwise.
    #[serde(default)]
    pub in_onboarding: bool,
}

int_enum! {
    /// The type of an onboarding question.
    pub enum OnboardingPromptType: u8 {
        /// The answers are shown as buttons.
        MultipleChoice = 0,
        /// The answers are shown in a menu.
        Dropdown = 1,
    }
}

/// An answer to an onboarding question.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingPromptOption {
    /// The answer's ID.
    pub id: Option<Snowflake>,
    /// The IDs of the channels a member who chooses the answer sees.
    #[serde(default)]
    pub channel_ids: Vec<Snowflake>,
    /// The IDs of the roles a member who chooses the answer gets.
    #[serde(default)]
    pub role_ids: Vec<Snowflake>,
    /// The emoji of the answer.
    pub emoji: Option<Emoji>,
    /// The text of the answer.
    pub title: String,
    /// The description of the answer.
    pub description: Option<String>,
}

/// The screen shown to new members of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WelcomeScreen {
    /// The description of the guild shown on the screen.
    pub description: Option<String>,
    /// The channels shown on the screen, up to 5.
    #[serde(default)]
    pub welcome_channels: Vec<WelcomeScreenChannel>,
}

/// A channel shown on a welcome screen.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WelcomeScreenChannel {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The description shown for the channel.
    pub description: String,
    /// The ID of the custom emoji shown with the channel.
    pub emoji_id: Option<Snowflake>,
    /// The name of the custom emoji, or the Unicode character of the emoji.
    pub emoji_name: Option<String>,
}

/// The settings of a guild's widget.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildWidgetSettings {
    /// Whether the widget is enabled.
    pub enabled: bool,
    /// The ID of the channel the widget creates invites to.
    pub channel_id: Option<Snowflake>,
}

/// The vanity invite of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VanityInvite {
    /// The code of the invite, or ``None`` if none is set.
    pub code: Option<String>,
    /// The number of times the invite has been used.
    #[serde(default)]
    pub uses: u64,
}

/// The public widget of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildWidget {
    /// The ID of the guild.
    pub id: Snowflake,
    /// The name of the guild.
    pub name: String,
    /// The URL of an invite to the guild.
    pub instant_invite: Option<String>,
    /// The voice and stage channels everyone can see.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub channels: Vec<GuildWidgetChannel>,
    /// The online members, up to 100.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub members: Vec<GuildWidgetMember>,
    /// The number of online members.
    #[serde(default)]
    pub presence_count: u64,
}

/// A channel of a guild's widget.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildWidgetChannel {
    /// The ID of the channel.
    pub id: Snowflake,
    /// The name of the channel.
    pub name: String,
    /// The position of the channel.
    #[serde(default)]
    pub position: i64,
}

/// A member in a guild's widget. The member is anonymous, so the ID is not the one of the user.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildWidgetMember {
    /// A number that is only valid in this widget.
    pub id: String,
    /// The name of the member.
    pub username: String,
    /// The status of the member.
    pub status: Status,
    /// The URL of the avatar.
    pub avatar_url: Option<String>,
    /// What the member is doing.
    pub activity: Option<GuildWidgetActivity>,
    /// The ID of the voice channel the member is in.
    pub channel_id: Option<Snowflake>,
    /// Whether the member is deafened by a moderator.
    pub deaf: Option<bool>,
    /// Whether the member is muted by a moderator.
    pub mute: Option<bool>,
    /// Whether the member deafened themselves.
    pub self_deaf: Option<bool>,
    /// Whether the member muted themselves.
    pub self_mute: Option<bool>,
    /// Whether the member cannot speak in a stage.
    pub suppress: Option<bool>,
}

/// The activity of a member in a guild's widget.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildWidgetActivity {
    /// The name of the activity.
    pub name: String,
}

string_enum! {
    /// The style of the image of a guild's widget.
    pub enum GuildWidgetStyle {
        /// A small badge with the number of online members.
        Shield = "shield",
        /// A large image with the icon, the name and the number of online members.
        Banner1 = "banner1",
        /// A smaller image with the icon, the name and the number of online members.
        Banner2 = "banner2",
        /// A large image with the text "Chat now".
        Banner3 = "banner3",
        /// A large image with a button to join.
        Banner4 = "banner4",
    }
}

/// The guide shown to new members of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMemberWelcome {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// Whether the guide is enabled.
    #[serde(default)]
    pub enabled: bool,
    /// The message shown to new members.
    pub welcome_message: Option<NewMemberWelcomeMessage>,
    /// The things new members should do.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub new_member_actions: Vec<NewMemberAction>,
    /// The channels with useful information.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub resource_channels: Vec<NewMemberResourceChannel>,
}

/// The message shown to new members of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMemberWelcomeMessage {
    /// The IDs of the users shown as the authors.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub author_ids: Vec<Snowflake>,
    /// The text of the message.
    pub message: String,
}

/// Something new members of a guild should do.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMemberAction {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// What to do in the channel.
    pub action_type: NewMemberActionType,
    /// The title.
    pub title: String,
    /// The description.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub description: String,
    /// The emoji.
    pub emoji: Option<PartialEmoji>,
    /// The hash of the icon.
    pub icon: Option<String>,
}

int_enum! {
    /// What a new member should do in a channel.
    pub enum NewMemberActionType: u8 {
        /// Open the channel.
        View = 0,
        /// Send a message in the channel.
        Talk = 1,
    }
}

/// A channel with useful information for new members.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMemberResourceChannel {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The title.
    pub title: String,
    /// The description.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub description: String,
    /// The emoji.
    pub emoji: Option<PartialEmoji>,
    /// The hash of the icon.
    pub icon: Option<String>,
}
