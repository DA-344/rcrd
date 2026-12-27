//! Message Resource.
//!
//! Types used in requests (`Embed`, `AllowedMentions`, `MessageReference`,
//! `AttachmentRequest`) skip `None` fields when serialized so only what you set
//! is sent.

use crate::internal::macros::{api_model, attachable, received_model};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Channel, ChannelType, Emoji, Member, Snowflake, StickerItem, Timestamp, User};
use crate::internal::macros::{flags, int_enum, string_enum};

/// A message sent in a channel.
///
/// The content, embeds, attachments and components are empty if the message content intent is
/// not enabled, unless the message mentions the bot or was sent in a direct message.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    /// The message's ID.
    pub id: Snowflake,
    /// The ID of the channel the message was sent in.
    pub channel_id: Snowflake,
    /// The author of the message. This is not a real user if the message was sent by a webhook.
    pub author: User,
    /// The message's content.
    #[serde(default)]
    pub content: String,
    /// When the message was sent.
    pub timestamp: Timestamp,
    /// When the message was last edited.
    pub edited_timestamp: Option<Timestamp>,
    /// Whether the message is a text-to-speech message.
    #[serde(default)]
    pub tts: bool,
    /// Whether the message mentions everyone.
    #[serde(default)]
    pub mention_everyone: bool,
    /// The users mentioned in the message.
    #[serde(default)]
    pub mentions: Vec<User>,
    /// The IDs of the roles mentioned in the message.
    #[serde(default)]
    pub mention_roles: Vec<Snowflake>,
    /// The channels mentioned in the message.
    #[serde(default)]
    pub mention_channels: Vec<ChannelMention>,
    /// The attachments of the message.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// The message's embeds.
    #[serde(default)]
    pub embeds: Vec<Embed>,
    /// The message's reactions.
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    /// The value used to check that the message was sent.
    pub nonce: Option<Nonce>,
    /// Whether the message is pinned.
    #[serde(default)]
    pub pinned: bool,
    /// The ID of the webhook that sent the message.
    pub webhook_id: Option<Snowflake>,
    /// The type of the message.
    #[serde(rename = "type", default = "default_message_type")]
    pub kind: MessageType,
    /// The activity sent with Rich Presence chat embeds.
    pub activity: Option<MessageActivity>,
    /// The partial application sent with Rich Presence chat embeds.
    pub application: Option<serde_json::Value>,
    /// The ID of the application, if the message is an interaction response or was sent by an
    /// application-owned webhook.
    pub application_id: Option<Snowflake>,
    /// The message's flags.
    #[serde(default)]
    pub flags: MessageFlags,
    /// The reference to another message, set for replies, forwards, crossposts and some system
    /// messages.
    pub message_reference: Option<MessageReference>,
    /// The snapshots of the forwarded message.
    #[serde(default)]
    pub message_snapshots: Vec<MessageSnapshot>,
    /// The message that was replied to. This is not set if that message was deleted.
    pub referenced_message: Option<Box<Message>>,
    /// The metadata of the interaction the message is a response to.
    pub interaction_metadata: Option<serde_json::Value>,
    /// The interaction the message is a response to. This is deprecated in favour of
    /// ``interaction_metadata``.
    pub interaction: Option<serde_json::Value>,
    /// The thread that was started from the message.
    pub thread: Option<Box<Channel>>,
    /// The message's components.
    #[serde(default)]
    pub components: Vec<super::component::Component>,
    /// The message's stickers.
    #[serde(default)]
    pub sticker_items: Vec<StickerItem>,
    /// The approximate position of the message in a thread.
    pub position: Option<i64>,
    /// The role subscription that triggered the message.
    pub role_subscription_data: Option<RoleSubscriptionData>,
    /// The entities referenced by the select menus of the message.
    pub resolved: Option<serde_json::Value>,
    /// The message's poll.
    pub poll: Option<serde_json::Value>,
    /// The call associated with the message.
    pub call: Option<MessageCall>,
    /// The client theme shared in the message.
    pub shared_client_theme: Option<SharedClientTheme>,
    /// The user who performed the action described by the message.
    pub actor: Option<User>,

    /// The ID of the guild the message was sent in. This is only sent by the gateway.
    pub guild_id: Option<Snowflake>,
    /// The member who sent the message. This is only sent by the gateway.
    pub member: Option<Member>,
    /// The type of the channel the message was sent in. This is only sent by the gateway.
    pub channel_type: Option<ChannelType>,
}

fn default_message_type() -> MessageType {
    MessageType::Default
}

impl Message {
    /// Whether the message was sent by a webhook.
    pub fn is_webhook(&self) -> bool {
        self.webhook_id.is_some()
    }

    /// Returns the URL that jumps to the message.
    pub fn link(&self) -> String {
        match self.guild_id {
            Some(guild) => format!(
                "https://discord.com/channels/{guild}/{}/{}",
                self.channel_id, self.id
            ),
            None => format!(
                "https://discord.com/channels/@me/{}/{}",
                self.channel_id, self.id
            ),
        }
    }
}

/// A value used to check that a message was sent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Nonce {
    /// An integer nonce.
    Int(i64),
    /// A string nonce.
    Str(String),
}

int_enum! {
    /// The type of a message.
    pub enum MessageType: u8 {
        /// A regular message.
        Default = 0,
        /// A user was added to a group or thread.
        RecipientAdd = 1,
        /// A user was removed from a group or thread.
        RecipientRemove = 2,
        /// A call was started in a direct message or group.
        Call = 3,
        /// The name of the group or thread was changed.
        ChannelNameChange = 4,
        /// The icon of the group was changed.
        ChannelIconChange = 5,
        /// A message was pinned in the channel.
        ChannelPinnedMessage = 6,
        /// A member joined the guild.
        UserJoin = 7,
        /// A member boosted the guild.
        GuildBoost = 8,
        /// A member boosted the guild and it reached level 1.
        GuildBoostTier1 = 9,
        /// A member boosted the guild and it reached level 2.
        GuildBoostTier2 = 10,
        /// A member boosted the guild and it reached level 3.
        GuildBoostTier3 = 11,
        /// An announcement channel was followed into the channel.
        ChannelFollowAdd = 12,
        /// The guild no longer qualifies for Server Discovery.
        GuildDiscoveryDisqualified = 14,
        /// The guild qualifies for Server Discovery again.
        GuildDiscoveryRequalified = 15,
        /// The guild has failed the Server Discovery requirements and received its first
        /// warning.
        GuildDiscoveryGracePeriodInitialWarning = 16,
        /// The guild has failed the Server Discovery requirements and received its final
        /// warning.
        GuildDiscoveryGracePeriodFinalWarning = 17,
        /// A thread was created in the channel.
        ThreadCreated = 18,
        /// A reply to another message.
        Reply = 19,
        /// A response to a slash command.
        ChatInputCommand = 20,
        /// The first message of a thread that was created from an existing message.
        ThreadStarterMessage = 21,
        /// A reminder to invite people to the guild.
        GuildInviteReminder = 22,
        /// A response to a user or message command.
        ContextMenuCommand = 23,
        /// An alert sent by auto moderation.
        AutoModerationAction = 24,
        /// A role subscription was purchased or renewed.
        RoleSubscriptionPurchase = 25,
        /// A prompt to purchase the premium features of an app.
        InteractionPremiumUpsell = 26,
        /// A stage started.
        StageStart = 27,
        /// A stage ended.
        StageEnd = 28,
        /// A user became a speaker on the stage.
        StageSpeaker = 29,
        /// The topic of the stage was changed.
        StageTopic = 31,
        /// An app subscription was purchased for the guild.
        GuildApplicationPremiumSubscription = 32,
        /// Security actions were enabled for the guild.
        GuildIncidentAlertModeEnabled = 36,
        /// Security actions were disabled for the guild.
        GuildIncidentAlertModeDisabled = 37,
        /// A raid was reported in the guild.
        GuildIncidentReportRaid = 38,
        /// A raid report was marked as a false alarm.
        GuildIncidentReportFalseAlarm = 39,
        /// A purchase was made in the guild.
        PurchaseNotification = 44,
        /// The results of a poll that has ended.
        PollResult = 46,
    }
}

flags! {
    /// The flags of a message.
    pub struct MessageFlags: u64 as int {
        /// The message has been published to channels that follow its channel.
        const CROSSPOSTED = 1 << 0;
        /// The message originates from a message in another channel, through Channel Following.
        const IS_CROSSPOST = 1 << 1;
        /// The embeds of the message are hidden.
        const SUPPRESS_EMBEDS = 1 << 2;
        /// The source message of this crosspost has been deleted.
        const SOURCE_MESSAGE_DELETED = 1 << 3;
        /// The message comes from Discord's urgent message system.
        const URGENT = 1 << 4;
        /// The message has an associated thread, which shares its ID.
        const HAS_THREAD = 1 << 5;
        /// The message is only visible to the user who triggered the interaction.
        const EPHEMERAL = 1 << 6;
        /// The message is a deferred interaction response that shows a loading state.
        const LOADING = 1 << 7;
        /// The message failed to mention some roles and add their members to the thread.
        const FAILED_TO_MENTION_SOME_ROLES_IN_THREAD = 1 << 8;
        /// The message does not trigger push or desktop notifications.
        const SUPPRESS_NOTIFICATIONS = 1 << 12;
        /// The message is a voice message.
        const IS_VOICE_MESSAGE = 1 << 13;
        /// The message contains a snapshot of a forwarded message.
        const HAS_SNAPSHOT = 1 << 14;
        /// The message is made up entirely of components. Content, embeds, polls and stickers
        /// cannot be used with this flag.
        const IS_COMPONENTS_V2 = 1 << 15;
    }
}

/// The activity attached to a message.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageActivity {
    /// The type of the activity.
    #[serde(rename = "type")]
    pub kind: MessageActivityType,
    /// The ID of the party from a Rich Presence event.
    pub party_id: Option<String>,
}

int_enum! {
    /// The type of activity attached to a message.
    pub enum MessageActivityType: u8 {
        /// An invitation to join a party.
        Join = 1,
        /// An invitation to spectate a game.
        Spectate = 2,
        /// An invitation to listen along.
        Listen = 3,
        /// A request to join a party.
        JoinRequest = 5,
        /// A request to stream a game.
        StreamRequest = 6,
    }
}

/// A call associated with a message.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageCall {
    /// The IDs of the users that took part in the call.
    pub participants: Vec<Snowflake>,
    /// When the call ended.
    pub ended_timestamp: Option<Timestamp>,
}

/// A reference to another message, used for replies and forwards.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MessageReference {
    /// The type of the reference.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<MessageReferenceType>,
    /// The ID of the message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<Snowflake>,
    /// The ID of the channel the message was sent in. This is required for forwards.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Snowflake>,
    /// The ID of the guild the message was sent in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// Whether sending fails if the message does not exist. If this is false, a regular message
    /// is sent instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fail_if_not_exists: Option<bool>,
}

impl MessageReference {
    /// Creates a reference that replies to a message.
    pub fn reply(message_id: Snowflake) -> Self {
        Self {
            kind: Some(MessageReferenceType::Default),
            message_id: Some(message_id),
            ..Self::default()
        }
    }

    /// Creates a reference that forwards a message.
    pub fn forward(channel_id: Snowflake, message_id: Snowflake) -> Self {
        Self {
            kind: Some(MessageReferenceType::Forward),
            message_id: Some(message_id),
            channel_id: Some(channel_id),
            ..Self::default()
        }
    }
}

int_enum! {
    /// The way a message refers to another message.
    pub enum MessageReferenceType: u8 {
        /// A standard reference, used by replies.
        Default = 0,
        /// A reference to a forwarded message.
        Forward = 1,
    }
}

/// A copy of a message at the time it was forwarded.
#[apply(received_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageSnapshot {
    /// The forwarded message, with a subset of its fields.
    pub message: serde_json::Value,
}

/// A reaction on a message.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reaction {
    /// The total number of times the emoji was used, including super reactions.
    pub count: u64,
    /// The number of regular and super reactions.
    pub count_details: ReactionCountDetails,
    /// Whether the current user reacted with the emoji.
    pub me: bool,
    /// Whether the current user super reacted with the emoji.
    #[serde(default)]
    pub me_burst: bool,
    /// The emoji of the reaction.
    pub emoji: Emoji,
    /// The colours used for super reactions, as hexadecimal strings.
    #[serde(default)]
    pub burst_colors: Vec<String>,
}

/// The number of regular and super reactions on a message.
#[apply(attachable)]
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ReactionCountDetails {
    /// The number of super reactions.
    pub burst: u64,
    /// The number of regular reactions.
    pub normal: u64,
}

int_enum! {
    /// The type of a reaction.
    pub enum ReactionType: u8 {
        /// A regular reaction.
        Normal = 0,
        /// A super reaction.
        Burst = 1,
    }
}

/// A block of rich content in a message.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Embed {
    /// The embed's title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The embed's type. This is always ``rich`` for embeds sent by webhooks and bots.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The embed's description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The embed's URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The time shown in the footer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<Timestamp>,
    /// The colour of the embed as an RGB integer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u32>,
    /// The embed's footer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<EmbedFooter>,
    /// The embed's image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<EmbedMedia>,
    /// The embed's thumbnail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<EmbedMedia>,
    /// The embed's video.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub video: Option<EmbedMedia>,
    /// The embed's audio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<EmbedAudio>,
    /// The provider of the embedded content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<EmbedProvider>,
    /// The embed's author.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<EmbedAuthor>,
    /// The embed's fields, up to 25.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<EmbedField>,
    /// The components of a link preview that is made of components.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<super::component::Component>>,
    /// The embed's flags.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u64>,
}

impl Embed {
    /// Creates an empty embed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the title of the embed.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the description of the embed.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the URL of the embed, which is opened by clicking on the title.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    /// Sets the timestamp shown in the footer, in the ISO 8601 format.
    pub fn timestamp(mut self, timestamp: impl Into<String>) -> Self {
        self.timestamp = Some(timestamp.into());
        self
    }

    /// Sets the colour of the embed, such as ``0x5865F2``.
    pub fn color(mut self, color: u32) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the footer of the embed.
    pub fn footer(mut self, text: impl Into<String>, icon_url: Option<String>) -> Self {
        self.footer = Some(EmbedFooter {
            text: text.into(),
            icon_url,
            proxy_icon_url: None,
        });
        self
    }

    /// Sets the image of the embed.
    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image = Some(EmbedMedia {
            url: Some(url.into()),
            ..EmbedMedia::default()
        });
        self
    }

    /// Sets the thumbnail of the embed.
    pub fn thumbnail(mut self, url: impl Into<String>) -> Self {
        self.thumbnail = Some(EmbedMedia {
            url: Some(url.into()),
            ..EmbedMedia::default()
        });
        self
    }

    /// Sets the author of the embed.
    pub fn author(
        mut self,
        name: impl Into<String>,
        url: Option<String>,
        icon_url: Option<String>,
    ) -> Self {
        self.author = Some(EmbedAuthor {
            name: name.into(),
            url,
            icon_url,
            proxy_icon_url: None,
        });
        self
    }

    /// Adds a field to the embed.
    pub fn field(
        mut self,
        name: impl Into<String>,
        value: impl Into<String>,
        inline: bool,
    ) -> Self {
        self.fields.push(EmbedField {
            name: name.into(),
            value: value.into(),
            inline: Some(inline),
        });
        self
    }

    /// Returns the number of characters in the embed. Discord allows up to 6000 for all embeds of a
    /// message.
    pub fn text_len(&self) -> usize {
        let count = |s: &Option<String>| s.as_deref().map_or(0, |s| s.trim().chars().count());
        count(&self.title)
            + count(&self.description)
            + self
                .fields
                .iter()
                .map(|f| f.name.trim().chars().count() + f.value.trim().chars().count())
                .sum::<usize>()
            + self
                .footer
                .as_ref()
                .map_or(0, |f| f.text.trim().chars().count())
            + self
                .author
                .as_ref()
                .map_or(0, |a| a.name.trim().chars().count())
    }
}

/// The footer of an embed.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmbedFooter {
    /// The footer's text.
    pub text: String,
    /// The URL of the footer's icon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    /// The proxied URL of the footer's icon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_icon_url: Option<String>,
}

/// An image, thumbnail or video of an embed.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmbedMedia {
    /// The URL of the media.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The proxied URL of the media.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// The height of the media in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// The width of the media in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The media type of the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// The ThumbHash placeholder of the media.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The version of the placeholder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder_version: Option<u32>,
    /// The alternative text of the media.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The flags of the media.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u64>,
}

/// The audio of an embed.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmbedAudio {
    /// The URL of the audio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The proxied URL of the audio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// The media type of the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// The description of the audio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// The provider of embedded content.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmbedProvider {
    /// The provider's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The provider's URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// The author of an embed.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmbedAuthor {
    /// The author's name.
    pub name: String,
    /// The author's URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The URL of the author's icon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    /// The proxied URL of the author's icon.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy_icon_url: Option<String>,
}

/// A field of an embed.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmbedField {
    /// The field's name.
    pub name: String,
    /// The field's value.
    pub value: String,
    /// Whether the field is displayed next to other inline fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline: Option<bool>,
}

/// A file attached to a message.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    /// The attachment's ID.
    pub id: Snowflake,
    /// The name of the file.
    pub filename: String,
    /// The title of the file.
    pub title: Option<String>,
    /// The alternative text of the file, up to 1024 characters.
    pub description: Option<String>,
    /// The media type of the file.
    pub content_type: Option<String>,
    /// The size of the file in bytes.
    pub size: u64,
    /// The attachment's URL.
    pub url: String,
    /// The proxied URL of the attachment.
    pub proxy_url: String,
    /// The height of the image or video in pixels.
    pub height: Option<u32>,
    /// The width of the image or video in pixels.
    pub width: Option<u32>,
    /// The ThumbHash placeholder of the image or video.
    pub placeholder: Option<String>,
    /// The version of the placeholder.
    pub placeholder_version: Option<u32>,
    /// Whether the attachment is ephemeral. Ephemeral attachments are removed after a period of
    /// time.
    pub ephemeral: Option<bool>,
    /// The duration of the voice message, in seconds.
    pub duration_secs: Option<f64>,
    /// The waveform of the voice message, encoded as base64.
    pub waveform: Option<String>,
    /// The attachment's flags.
    #[serde(default)]
    pub flags: AttachmentFlags,
}

impl Attachment {
    fn parameter(&self, name: &str) -> Option<&str> {
        let (_, query) = self.url.split_once('?')?;
        query
            .split('&')
            .filter_map(|parameter| parameter.split_once('='))
            .find_map(|(key, value)| (key == name).then_some(value))
    }

    /// Returns when the URL was signed, as a Unix timestamp in seconds. This is ``None`` if the URL
    /// is not signed.
    pub fn issued_at(&self) -> Option<u64> {
        u64::from_str_radix(self.parameter("is")?, 16).ok()
    }

    /// Returns when the URL stops working, as a Unix timestamp in seconds. This is ``None`` if the
    /// URL is not signed.
    pub fn expires_at(&self) -> Option<u64> {
        u64::from_str_radix(self.parameter("ex")?, 16).ok()
    }

    /// Returns the signature of the URL, if it is signed.
    pub fn signature(&self) -> Option<&str> {
        self.parameter("hm")
    }

    /// Returns whether the URL has stopped working. Fetching the message again returns a new URL.
    pub fn is_expired(&self) -> bool {
        self.expires_at().is_some_and(|expires_at| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .is_ok_and(|now| now.as_secs() >= expires_at)
        })
    }
}

#[cfg(feature = "http")]
impl Attachment {
    /// Downloads the attachment.
    pub async fn read(&self) -> crate::internal::Result<Vec<u8>> {
        self.http()?.download(&self.url).await
    }

    /// Downloads the attachment to a path and returns its size in bytes.
    pub async fn save(&self, path: impl Into<std::path::PathBuf>) -> crate::internal::Result<u64> {
        self.http()?.download_to(&self.url, path).await
    }

    /// Downloads the attachment as a file that can be sent. The name defaults to the one of the
    /// attachment.
    pub async fn to_file(
        &self,
        filename: Option<String>,
    ) -> crate::internal::Result<crate::internal::http::FileUpload> {
        Ok(crate::internal::http::FileUpload {
            filename: filename.unwrap_or_else(|| self.filename.clone()),
            data: self.read().await?,
            content_type: self.content_type.clone(),
        })
    }
}

flags! {
    /// The flags of an attachment.
    pub struct AttachmentFlags: u64 as int {
        /// The attachment is a clip from a stream.
        const IS_CLIP = 1 << 0;
        /// The attachment is the thumbnail of a thread in a media channel.
        const IS_THUMBNAIL = 1 << 1;
        /// The attachment has been edited with the remix feature.
        const IS_REMIX = 1 << 2;
        /// The attachment is marked as a spoiler.
        const IS_SPOILER = 1 << 3;
        /// The attachment was detected as explicit content.
        const CONTAINS_EXPLICIT_CONTENT = 1 << 4;
        /// The attachment is an animated image.
        const IS_ANIMATED = 1 << 5;
        /// The attachment was detected as gore.
        const CONTAINS_GORE_CONTENT = 1 << 6;
        /// The attachment was detected as self-harm content.
        const CONTAINS_SELF_HARM_CONTENT = 1 << 7;
    }
}

/// The attachments kept or uploaded when sending or editing a message, along with their
/// metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttachmentRequest {
    /// The ID of an existing attachment, or the index of an uploaded file.
    pub id: AttachmentId,
    /// The name of the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// The title of the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The alternative text of the file, up to 1024 characters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The duration of the voice message, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<f64>,
    /// The waveform of the voice message, encoded as base64.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waveform: Option<String>,
    /// Whether the attachment is marked as a spoiler.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_spoiler: Option<bool>,
}

impl AttachmentRequest {
    /// Keeps an existing attachment when a message is edited.
    pub fn keep(id: Snowflake) -> Self {
        Self::with_id(AttachmentId::Existing(id))
    }

    /// Describes the uploaded file at the given position.
    pub fn new_file(index: u64) -> Self {
        Self::with_id(AttachmentId::New(index))
    }

    fn with_id(id: AttachmentId) -> Self {
        Self {
            id,
            filename: None,
            title: None,
            description: None,
            duration_secs: None,
            waveform: None,
            is_spoiler: None,
        }
    }
}

/// The identifier of an attachment in a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AttachmentId {
    /// The index of a newly uploaded file.
    New(u64),
    /// The ID of an existing attachment.
    Existing(Snowflake),
}

/// A channel mentioned in a message.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelMention {
    /// The channel's ID.
    pub id: Snowflake,
    /// The ID of the guild the channel belongs to.
    pub guild_id: Snowflake,
    /// The type of the channel.
    #[serde(rename = "type")]
    pub kind: ChannelType,
    /// The channel's name.
    pub name: String,
}

/// The mentions that are allowed to notify users. A type of mention cannot be both parsed and
/// listed explicitly.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AllowedMentions {
    /// The types of mentions parsed from the content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse: Option<Vec<AllowedMentionType>>,
    /// The IDs of the roles that can be mentioned, up to 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roles: Option<Vec<Snowflake>>,
    /// The IDs of the users that can be mentioned, up to 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub users: Option<Vec<Snowflake>>,
    /// Whether a reply mentions the author of the message being replied to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replied_user: Option<bool>,
}

impl AllowedMentions {
    /// Creates an object that does not allow any mentions.
    pub fn none() -> Self {
        Self {
            parse: Some(Vec::new()),
            ..Self::default()
        }
    }

    /// Creates an object that allows every mention.
    pub fn all() -> Self {
        Self {
            parse: Some(vec![
                AllowedMentionType::Roles,
                AllowedMentionType::Users,
                AllowedMentionType::Everyone,
            ]),
            replied_user: Some(true),
            ..Self::default()
        }
    }
}

string_enum! {
    /// The types of mentions that can be parsed from the content of a message.
    pub enum AllowedMentionType {
        /// Role mentions are parsed.
        Roles = "roles",
        /// User mentions are parsed.
        Users = "users",
        /// ``@everyone`` and ``@here`` mentions are parsed.
        Everyone = "everyone",
    }
}

/// The role subscription that triggered a message.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleSubscriptionData {
    /// The ID of the SKU and listing the user is subscribed to.
    pub role_subscription_listing_id: Snowflake,
    /// The name of the tier the user is subscribed to.
    pub tier_name: String,
    /// The total number of months the user has been subscribed for.
    pub total_months_subscribed: u32,
    /// Whether the message is for a renewal rather than a new purchase.
    pub is_renewal: bool,
}

/// A pinned message.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessagePin {
    /// When the message was pinned.
    pub pinned_at: Timestamp,
    /// The pinned message.
    pub message: Message,
}

/// The messages of a guild that match a search.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageSearch {
    /// The messages that were found. Each one is in a list of its own.
    pub messages: Vec<Vec<Message>>,
    /// The threads of the messages.
    #[serde(default, deserialize_with = "null_as_default")]
    pub threads: Vec<super::Channel>,
    /// The current user's membership of each thread they have joined.
    #[serde(default, deserialize_with = "null_as_default")]
    pub members: Vec<super::ThreadMember>,
    /// The number of messages that match the search.
    #[serde(default)]
    pub total_results: u64,
    /// Whether Discord is still indexing old messages, so that some can be missing.
    #[serde(default)]
    pub doing_deep_historical_index: bool,
}

pub(super) fn null_as_default<'de, D: serde::Deserializer<'de>, T: Default + Deserialize<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    Option::deserialize(deserializer).map(Option::unwrap_or_default)
}

/// A list of pinned messages.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelPins {
    /// The pinned messages.
    pub items: Vec<MessagePin>,
    /// Whether there are more pinned messages that could be returned.
    pub has_more: bool,
}

/// A client theme shared in a message.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedClientTheme {
    /// The theme's colours as hexadecimal strings.
    pub colors: Vec<String>,
    /// The direction of the theme's gradient, in degrees.
    pub gradient_angle: u16,
    /// The intensity of the theme's colours.
    pub base_mix: u8,
    /// The theme the colours are applied to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_theme: Option<BaseTheme>,
}

int_enum! {
    /// The base theme of a shared client theme.
    pub enum BaseTheme: u8 {
        /// No base theme is set.
        Unset = 0,
        /// The dark theme.
        Dark = 1,
        /// The light theme.
        Light = 2,
        /// The darker theme.
        Darker = 3,
        /// The midnight theme.
        Midnight = 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embed_serializes_only_set_fields() {
        let embed = Embed::new().title("hi").field("a", "b", true);
        let value = serde_json::to_value(&embed).unwrap();
        assert_eq!(
            value,
            serde_json::json!({"title": "hi", "fields": [{"name": "a", "value": "b", "inline": true}]})
        );
        assert_eq!(embed.text_len(), 4);
    }

    #[test]
    fn attachment_ids() {
        assert_eq!(serde_json::to_string(&AttachmentId::New(0)).unwrap(), "0");
        assert_eq!(
            serde_json::to_string(&AttachmentId::Existing(Snowflake(5))).unwrap(),
            "\"5\""
        );
    }

    #[test]
    fn minimal_message() {
        let raw = r#"{
            "id": "1", "channel_id": "2", "type": 19,
            "author": {"id": "3", "username": "nelly", "discriminator": "0", "global_name": null, "avatar": null},
            "content": "hey", "timestamp": "2026-01-01T00:00:00+00:00", "edited_timestamp": null,
            "tts": false, "mention_everyone": false, "mentions": [], "mention_roles": [],
            "attachments": [], "embeds": [], "pinned": false, "flags": 4096,
            "referenced_message": null, "nonce": "abc"
        }"#;
        let msg: Message = serde_json::from_str(raw).unwrap();
        assert_eq!(msg.kind, MessageType::Reply);
        assert!(msg.flags.contains(MessageFlags::SUPPRESS_NOTIFICATIONS));
        assert_eq!(msg.nonce, Some(Nonce::Str("abc".into())));
    }
}
