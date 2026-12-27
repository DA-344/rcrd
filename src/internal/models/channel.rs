//! Channels Resource.

use crate::internal::macros::{api_model, attachable, child_model};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Member, Message, Permissions, Snowflake, Timestamp, User};
use crate::internal::macros::{flags, int_enum, string_enum};

/// The fields shared by every type of channel.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelData {
    /// The channel's ID.
    pub id: Snowflake,
    /// The channel's type.
    #[serde(rename = "type")]
    pub kind: ChannelType,
    /// The ID of the guild the channel belongs to, if any.
    pub guild_id: Option<Snowflake>,
    /// The channel's position in the channel list.
    pub position: Option<i64>,
    /// The permission overwrites for members and roles.
    #[serde(default)]
    pub permission_overwrites: Vec<PermissionOverwrite>,
    /// The channel's name.
    pub name: Option<String>,
    /// The channel's topic.
    pub topic: Option<String>,
    /// Whether the channel is age-restricted.
    pub nsfw: Option<bool>,
    /// The ID of the last message sent in the channel, or of the last thread created in a forum
    /// or media channel. It may not point to an existing message or thread.
    pub last_message_id: Option<Snowflake>,
    /// The bitrate of the voice channel, in bits per second.
    pub bitrate: Option<u32>,
    /// The maximum number of users in the voice channel. A value of 0 means there is no limit.
    pub user_limit: Option<u32>,
    /// The number of seconds a user has to wait between messages.
    pub rate_limit_per_user: Option<u32>,
    /// The users that take part in the direct message.
    #[serde(default)]
    pub recipients: Vec<User>,
    /// The hash of the group's icon.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The ID of the user who created the group or thread.
    pub owner_id: Option<Snowflake>,
    /// The ID of the application that created the group, if it was created by a bot.
    pub application_id: Option<Snowflake>,
    /// Whether the group is managed by an application.
    pub managed: Option<bool>,
    /// The ID of the category the channel belongs to, or of the channel a thread was created
    /// in.
    pub parent_id: Option<Snowflake>,
    /// When the last pinned message was pinned.
    pub last_pin_timestamp: Option<Timestamp>,
    /// The voice region ID of the voice channel. The region is chosen automatically when this
    /// is not set.
    pub rtc_region: Option<String>,
    /// The camera video quality of the voice channel.
    pub video_quality_mode: Option<VideoQualityMode>,
    /// The number of messages in the thread, excluding the initial message and deleted
    /// messages.
    pub message_count: Option<u64>,
    /// An approximate number of members in the thread. Counting stops at 50.
    pub member_count: Option<u64>,
    /// The fields that only apply to threads.
    pub thread_metadata: Option<ThreadMetadata>,
    /// The current user's membership of the thread. This is only sent by some endpoints.
    pub member: Option<ThreadMember>,
    /// The default number of minutes of inactivity after which new threads are archived.
    pub default_auto_archive_duration: Option<u32>,
    /// The computed permissions of the invoking user in the channel. This is only sent in the
    /// resolved data of an interaction.
    pub permissions: Option<Permissions>,
    /// The computed permissions of the app in the channel.
    pub app_permissions: Option<Permissions>,
    /// The channel's flags.
    #[serde(default)]
    pub flags: ChannelFlags,
    /// The number of messages ever sent in the thread. Unlike ``message_count``, it does not
    /// decrease when a message is deleted.
    pub total_message_sent: Option<u64>,
    /// The tags that can be used in the forum or media channel.
    #[serde(default)]
    pub available_tags: Vec<ForumTag>,
    /// The IDs of the tags applied to the thread in a forum or media channel.
    #[serde(default)]
    pub applied_tags: Vec<Snowflake>,
    /// The emoji shown in the reaction button of threads in the forum or media channel.
    pub default_reaction_emoji: Option<DefaultReaction>,
    /// The initial slowmode of new threads, in seconds.
    pub default_thread_rate_limit_per_user: Option<u32>,
    /// The default sort order of posts in the forum or media channel.
    pub default_sort_order: Option<SortOrderType>,
    /// The default layout of posts in the forum channel.
    pub default_forum_layout: Option<ForumLayoutType>,
    /// Which posts are shown when tags are selected in the forum or media channel.
    pub default_tag_setting: Option<ForumTagSetting>,
    /// Whether the thread was just created. This is only sent with the thread create event.
    pub newly_created: Option<bool>,
    /// The first message of a thread created in a forum or media channel.
    pub message: Option<Box<Message>>,
}

/// A reference to a voice or stage channel that only holds its ID.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceChannelRef {
    /// The channel's ID.
    pub id: Snowflake,
    /// The ID of the guild the channel belongs to.
    pub guild_id: Snowflake,
}

impl VoiceChannelRef {
    /// Creates a reference to a voice channel from the IDs of the guild and the channel.
    pub fn new(guild_id: Snowflake, id: Snowflake) -> Self {
        Self {
            id,
            guild_id,
            #[cfg(feature = "http")]
            http: None,
            binding_data: Default::default(),
        }
    }
}

macro_rules! channel_variants {
    ($($(#[$doc:meta])* $variant:ident => $model:ident),* $(,)?) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, Serialize)]
            #[serde(transparent)]
            pub struct $model(ChannelData);

            impl std::ops::Deref for $model {
                /// The type of the inner value.
                type Target = ChannelData;

                /// Returns a reference to the inner value.
                fn deref(&self) -> &ChannelData {
                    &self.0
                }
            }

            impl<'de> Deserialize<'de> for $model {
                /// Deserializes the value from the format used by Discord.
                fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                    let data = ChannelData::deserialize(deserializer)?;
                    if data.kind == ChannelType::$variant {
                        Ok(Self(data))
                    } else {
                        Err(serde::de::Error::custom(concat!("expected channel type ", stringify!($variant))))
                    }
                }
            }

            impl From<$model> for Channel {
                /// Converts the given value.
                fn from(channel: $model) -> Self {
                    Self::$variant(channel)
                }
            }

            #[cfg(feature = "http")]
            impl super::Attach for $model {
                /// Attaches the HTTP client to the value and everything inside it.
                fn attach(&mut self, http: &crate::internal::http::Http) {
                    self.0.attach(http);
                }
            }

            #[cfg(feature = "http")]
            impl $model {
                /// Attaches the HTTP client used to make requests.
                pub fn with_client(mut self, http: &crate::internal::http::Http) -> Self {
                    super::Attach::attach(&mut self, http);
                    self
                }
            }
        )*

        /// A channel with a type that is not recognised by the library.
        #[derive(Debug, Clone, Serialize)]
        #[serde(transparent)]
        pub struct UnknownChannel(ChannelData);

        impl std::ops::Deref for UnknownChannel {
            /// The type of the inner value.
            type Target = ChannelData;

            /// Returns a reference to the inner value.
            fn deref(&self) -> &ChannelData {
                &self.0
            }
        }

        /// A channel of any type.
        #[derive(Debug, Clone, Serialize)]
        #[serde(untagged)]
        pub enum Channel {
            $(
                $(#[$doc])*
                $variant($model),
            )*
            /// A channel with a type that is not recognised by the library.
            Unknown(UnknownChannel),
        }

        impl<'de> Deserialize<'de> for Channel {
            /// Deserializes the value from the format used by Discord.
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let data = ChannelData::deserialize(deserializer)?;
                Ok(match data.kind {
                    $(ChannelType::$variant => Self::$variant($model(data)),)*
                    ChannelType::Unknown(_) => Self::Unknown(UnknownChannel(data)),
                })
            }
        }

        impl std::ops::Deref for Channel {
            /// The type of the inner value.
            type Target = ChannelData;

            /// Returns a reference to the inner value.
            fn deref(&self) -> &ChannelData {
                match self {
                    $(Self::$variant(channel) => channel,)*
                    Self::Unknown(channel) => channel,
                }
            }
        }

        impl Channel {
            /// Returns the data of the channel for editing.
            #[cfg(any(feature = "http", feature = "gateway"))]
            pub(crate) fn data_mut(&mut self) -> &mut ChannelData {
                match self {
                    $(Self::$variant(channel) => &mut channel.0,)*
                    Self::Unknown(channel) => &mut channel.0,
                }
            }
        }
    };
}

channel_variants! {
    /// A text channel in a guild.
    GuildText => TextChannel,
    /// A direct message channel between two users.
    Dm => DMChannel,
    /// A voice channel in a guild.
    GuildVoice => VoiceChannel,
    /// A direct message channel between multiple users.
    GroupDm => GroupDMChannel,
    /// A category that contains other channels.
    GuildCategory => CategoryChannel,
    /// A channel whose messages can be published to the channels that follow it.
    GuildAnnouncement => AnnouncementChannel,
    /// A thread in an announcement channel.
    AnnouncementThread => AnnouncementThread,
    /// A thread that is visible to everyone who can view its parent channel.
    PublicThread => PublicThread,
    /// A thread that is only visible to its members and to moderators.
    PrivateThread => PrivateThread,
    /// A voice channel with speakers and an audience.
    GuildStageVoice => StageChannel,
    /// A channel in a hub that lists its guilds.
    GuildDirectory => DirectoryChannel,
    /// A channel that only contains posts.
    GuildForum => ForumChannel,
    /// A channel that only contains posts with media.
    GuildMedia => MediaChannel,
}

#[cfg(feature = "http")]
impl super::Attach for Channel {
    fn attach(&mut self, http: &crate::internal::http::Http) {
        self.data_mut().attach(http);
    }
}

impl Channel {
    /// Attaches the HTTP client used to make requests.
    #[cfg(feature = "http")]
    pub fn with_client(mut self, http: &crate::internal::http::Http) -> Self {
        super::Attach::attach(&mut self, http);
        self
    }
}

impl ChannelData {
    /// Returns the string used to mention the channel.
    pub fn mention(&self) -> String {
        format!("<#{}>", self.id)
    }

    /// Whether the channel is a thread.
    pub fn is_thread(&self) -> bool {
        matches!(
            self.kind,
            ChannelType::AnnouncementThread
                | ChannelType::PublicThread
                | ChannelType::PrivateThread
        )
    }

    /// Whether the channel can be connected to, which is the case for voice and stage channels.
    pub fn is_voice(&self) -> bool {
        matches!(
            self.kind,
            ChannelType::GuildVoice | ChannelType::GuildStageVoice
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numeric_tags_select_channel_structs() {
        let payload = json!({"id": "42", "type": 2, "guild_id": "20", "bitrate": 64000});
        let channel: Channel = serde_json::from_value(payload.clone()).unwrap();
        let Channel::GuildVoice(voice) = channel else {
            panic!("type 2 should decode as a voice channel");
        };
        assert_eq!(voice.bitrate, Some(64000));
        assert_eq!(
            serde_json::to_value(Channel::from(voice)).unwrap()["type"],
            2
        );
        assert!(serde_json::from_value::<TextChannel>(payload).is_err());
    }

    #[test]
    fn unknown_channel_keeps_its_tag() {
        let channel: Channel = serde_json::from_value(json!({"id": "7", "type": 255})).unwrap();
        assert!(matches!(channel, Channel::Unknown(_)));
        assert_eq!(serde_json::to_value(channel).unwrap()["type"], 255);
        assert!(serde_json::from_value::<Channel>(json!({"id": "7"})).is_err());
    }
}

int_enum! {
    /// The type of a channel.
    pub enum ChannelType: u8 {
        /// A text channel in a guild.
        GuildText = 0,
        /// A direct message between two users.
        Dm = 1,
        /// A voice channel in a guild.
        GuildVoice = 2,
        /// A direct message between multiple users.
        GroupDm = 3,
        /// A category that contains other channels.
        GuildCategory = 4,
        /// A channel whose messages can be followed and crossposted to other guilds.
        GuildAnnouncement = 5,
        /// A thread inside an announcement channel.
        AnnouncementThread = 10,
        /// A thread that is visible to everyone who can view its parent channel.
        PublicThread = 11,
        /// A thread that is only visible to invited members and to members who can manage
        /// threads.
        PrivateThread = 12,
        /// A voice channel for hosting events with an audience.
        GuildStageVoice = 13,
        /// The channel in a hub that lists the guilds it contains.
        GuildDirectory = 14,
        /// A channel that can only contain threads.
        GuildForum = 15,
        /// A channel that can only contain threads, similar to a forum channel but centred on
        /// media.
        GuildMedia = 16,
    }
}

int_enum! {
    /// The camera video quality of a voice channel.
    pub enum VideoQualityMode: u8 {
        /// Discord chooses the quality for optimal performance.
        Auto = 1,
        /// The quality is 720p.
        Full = 2,
    }
}

string_enum! {
    /// Which posts of a forum or media channel are shown when tags are selected.
    pub enum ForumTagSetting {
        /// The posts have every selected tag.
        MatchAll = "match_all",
        /// The posts have at least one of the selected tags.
        MatchSome = "match_some",
    }
}

int_enum! {
    /// The order in which the posts of a forum or media channel are sorted.
    pub enum SortOrderType: u8 {
        /// Posts are sorted by their latest activity.
        LatestActivity = 0,
        /// Posts are sorted by creation time, from newest to oldest.
        CreationDate = 1,
    }
}

int_enum! {
    /// The layout used to display the posts of a forum channel.
    pub enum ForumLayoutType: u8 {
        /// No default layout has been set.
        NotSet = 0,
        /// Posts are displayed as a list.
        ListView = 1,
        /// Posts are displayed as a collection of tiles.
        GalleryView = 2,
    }
}

flags! {
    /// The flags of a channel.
    pub struct ChannelFlags: u64 as int {
        /// The thread is pinned to the top of its parent forum or media channel.
        const PINNED = 1 << 1;
        /// A tag is required when creating a thread in the forum or media channel.
        const REQUIRE_TAG = 1 << 4;
        /// The options to download embedded media are hidden in the media channel.
        const HIDE_MEDIA_DOWNLOAD_OPTIONS = 1 << 15;
        /// The channel's metadata is hidden because the current user cannot view the channel.
        /// This flag is only sent by the gateway.
        const CHANNEL_OBFUSCATED = 1 << 17;
        /// The channel is marked as a spoiler.
        const IS_SPOILER_CHANNEL = 1 << 21;
    }
}

/// The permissions a role or member is allowed or denied in a channel.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionOverwrite {
    /// The ID of the role or member the overwrite applies to.
    pub id: Snowflake,
    /// Whether the overwrite applies to a role or a member.
    #[serde(rename = "type")]
    pub kind: OverwriteType,
    /// The permissions that are allowed.
    #[serde(default)]
    pub allow: Permissions,
    /// The permissions that are denied.
    #[serde(default)]
    pub deny: Permissions,
}

int_enum! {
    /// The target of a permission overwrite.
    pub enum OverwriteType: u8 {
        /// The overwrite applies to a role.
        Role = 0,
        /// The overwrite applies to a member.
        Member = 1,
    }
}

/// The fields of a channel that only apply to threads.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadMetadata {
    /// Whether the thread is archived.
    pub archived: bool,
    /// The number of minutes of inactivity after which the thread is archived.
    pub auto_archive_duration: u32,
    /// When the thread's archive status was last changed.
    pub archive_timestamp: Timestamp,
    /// Whether the thread is locked. Only users who can manage threads can unarchive a locked
    /// thread.
    pub locked: bool,
    /// Whether members who are not moderators can add others to the thread. This only applies
    /// to private threads.
    pub invitable: Option<bool>,
    /// When the thread was created. This is only set for threads created after 9 January 2022.
    pub create_timestamp: Option<Timestamp>,
}

/// A user's membership of a thread.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadMember {
    /// The ID of the thread. This is not sent with the guild create event.
    pub id: Option<Snowflake>,
    /// The ID of the user. This is not sent with the guild create event.
    pub user_id: Option<Snowflake>,
    /// When the user last joined the thread.
    pub join_timestamp: Timestamp,
    /// The thread member's flags.
    #[serde(default)]
    pub flags: u64,
    /// Additional information about the guild member.
    pub member: Option<Member>,
    /// The member's presence. This is only sent with the thread members update event.
    pub presence: Option<serde_json::Value>,
    /// The ID of the guild. This is only sent with the thread member update event.
    pub guild_id: Option<Snowflake>,
}

/// The emoji shown in the reaction button of a forum post.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DefaultReaction {
    /// The ID of the custom emoji.
    pub emoji_id: Option<Snowflake>,
    /// The Unicode character of the emoji.
    pub emoji_name: Option<String>,
}

/// A tag that can be applied to a thread in a forum or media channel.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ForumTag {
    /// The tag's ID. This is not set when creating a new tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Snowflake>,
    /// The tag's name.
    pub name: String,
    /// Whether the tag can only be added or removed by members who can manage threads.
    #[serde(default)]
    pub moderated: bool,
    /// The ID of the custom emoji shown with the tag.
    pub emoji_id: Option<Snowflake>,
    /// The Unicode character of the emoji shown with the tag.
    pub emoji_name: Option<String>,
}

/// The result of following an announcement channel.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FollowedChannel {
    /// The ID of the announcement channel that was followed.
    pub channel_id: Snowflake,
    /// The ID of the webhook created in the target channel.
    pub webhook_id: Snowflake,
}

/// The threads that match a search.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadSearch {
    /// The threads that were found.
    pub threads: Vec<Channel>,
    /// The current user's membership of each thread they have joined.
    #[serde(default)]
    pub members: Vec<ThreadMember>,
    /// The first message of each thread.
    #[serde(default)]
    pub first_messages: Vec<Message>,
    /// Whether there are more threads that could be returned.
    #[serde(default)]
    pub has_more: bool,
    /// The number of threads that match the search.
    #[serde(default)]
    pub total_results: u64,
}

/// A list of threads.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadList {
    /// The threads that were found.
    pub threads: Vec<Channel>,
    /// The current user's membership of each thread they have joined.
    #[serde(default)]
    pub members: Vec<ThreadMember>,
    /// Whether there are more threads that could be returned.
    #[serde(default)]
    pub has_more: bool,
}
