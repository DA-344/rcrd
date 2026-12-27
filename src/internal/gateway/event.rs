//! Gateway receive events.
//!
//! [`Event`] has one variant per documented dispatch (`op 0`) event plus a few
//! connection lifecycle variants emitted by the shard itself. Events that are
//! not known are passed through as raw [`serde_json::Value`].

use macro_rules_attribute::apply;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::internal::macros::{api_model, attachable, received_model};
use crate::internal::models::{
    AuditLogEntry, AutoModerationActionExecution, AutoModerationRule, Channel, ChannelType, Emoji,
    Entitlement, Guild, GuildApplicationCommandPermissions, GuildScheduledEvent, Integration,
    InviteCreate, Member, Message, PartialApplication, Presence, ReactionType, Role, Snowflake,
    SoundboardSound, StageInstance, Sticker, Subscription, ThreadMember, Timestamp,
    UnavailableGuild, User, VoiceState,
};

/// The data sent when the gateway connection is ready.
#[apply(received_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ready {
    /// The version of the gateway.
    pub v: u8,
    /// The current user.
    pub user: User,
    /// The guilds the user is in. They are unavailable until their guild create events arrive.
    pub guilds: Vec<UnavailableGuild>,
    /// The ID of the session, used to resume the connection.
    pub session_id: String,
    /// The gateway URL used to resume the connection.
    pub resume_gateway_url: String,
    /// The ID of the shard and the total number of shards.
    pub shard: Option<[u32; 2]>,
    /// The partial application of the bot.
    pub application: PartialApplication,
}

/// A guild that became available, along with data that is only sent by the gateway.
#[apply(received_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildCreate {
    /// The guild itself.
    #[serde(flatten)]
    pub guild: Guild,
    /// When the current user joined the guild.
    pub joined_at: Option<Timestamp>,
    /// Whether the guild is considered large.
    #[serde(default)]
    pub large: bool,
    /// The number of members in the guild.
    pub member_count: Option<u64>,
    /// The states of members in voice channels. Their guild IDs are not set.
    #[serde(default)]
    pub voice_states: Vec<VoiceState>,
    /// The members of the guild. Large guilds only include a subset of them.
    #[serde(default)]
    pub members: Vec<Member>,
    /// The channels in the guild.
    #[serde(default)]
    pub channels: Vec<Channel>,
    /// The active threads the current user can view.
    #[serde(default)]
    pub threads: Vec<Channel>,
    /// The presences of the guild's members. Large guilds only include members that are not
    /// offline.
    #[serde(default)]
    pub presences: Vec<Presence>,
    /// The live stages in the guild.
    #[serde(default)]
    pub stage_instances: Vec<StageInstance>,
    /// The scheduled events in the guild.
    #[serde(default)]
    pub guild_scheduled_events: Vec<GuildScheduledEvent>,
    /// The soundboard sounds in the guild.
    #[serde(default)]
    pub soundboard_sounds: Vec<SoundboardSound>,
}

/// The answer to a request for channel information.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelInfo {
    /// The ID of the guild the channels belong to.
    pub guild_id: Snowflake,
    /// The requested information for each channel.
    pub channels: Vec<ChannelInfoChannel>,
}

/// The additional information of a channel.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelInfoChannel {
    /// The channel's ID.
    pub id: Snowflake,
    /// The status of the voice channel.
    pub status: Option<String>,
    /// When the voice session of the channel started, as a Unix timestamp.
    pub voice_start_time: Option<i64>,
}

/// A change to the status of a voice channel.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceChannelStatusUpdate {
    /// The channel's ID.
    pub id: Snowflake,
    /// The ID of the guild the channel belongs to.
    pub guild_id: Snowflake,
    /// The new status of the voice channel.
    pub status: Option<String>,
}

/// A change to the start time of a voice channel's session.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceChannelStartTimeUpdate {
    /// The channel's ID.
    pub id: Snowflake,
    /// The ID of the guild the channel belongs to.
    pub guild_id: Snowflake,
    /// When the voice session of the channel started, as a Unix timestamp.
    pub voice_start_time: Option<i64>,
}

/// The active threads of channels the current user gained access to.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadListSync {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The IDs of the parent channels whose threads are synced. All threads of the guild are
    /// synced when this is not set.
    pub channel_ids: Option<Vec<Snowflake>>,
    /// The active threads the current user can access in the channels.
    pub threads: Vec<Channel>,
    /// The current user's membership of the synced threads.
    pub members: Vec<ThreadMember>,
}

/// Members that were added to or removed from a thread.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadMembersUpdate {
    /// The ID of the thread.
    pub id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The approximate number of members in the thread. Counting stops at 50.
    pub member_count: u32,
    /// The members that were added to the thread.
    #[serde(default)]
    pub added_members: Vec<ThreadMember>,
    /// The IDs of the users that were removed from the thread.
    #[serde(default)]
    pub removed_member_ids: Vec<Snowflake>,
}

/// A change to the pinned messages of a channel.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelPinsUpdate {
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// When the last pinned message was pinned.
    pub last_pin_timestamp: Option<Timestamp>,
}

/// A user affected by a guild event, such as a ban or a member leaving.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildUser {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The affected user.
    pub user: User,
}

/// A change to the emojis of a guild.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildEmojisUpdate {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The new emojis of the guild.
    pub emojis: Vec<Emoji>,
}

/// A change to the stickers of a guild.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildStickersUpdate {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The new stickers of the guild.
    pub stickers: Vec<Sticker>,
}

/// An event that only contains the ID of a guild.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildIdOnly {
    /// The ID of the guild.
    pub guild_id: Snowflake,
}

/// A part of the answer to a request for guild members.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildMembersChunk {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The members in this chunk.
    pub members: Vec<Member>,
    /// The index of this chunk, starting from 0.
    pub chunk_index: u32,
    /// The total number of chunks in the answer.
    pub chunk_count: u32,
    /// The requested IDs that were not found.
    #[serde(default)]
    pub not_found: Vec<Value>,
    /// The presences of the members, if they were requested.
    #[serde(default)]
    pub presences: Vec<Presence>,
    /// The nonce sent with the request.
    pub nonce: Option<String>,
}

impl GuildMembersChunk {
    /// Whether this is the final chunk in the member request.
    pub fn is_last(&self) -> bool {
        self.chunk_index + 1 >= self.chunk_count
    }
}

/// A role that was created or updated.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildRole {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The role.
    pub role: Role,
}

/// A role that was deleted.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildRoleDelete {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The ID of the deleted role.
    pub role_id: Snowflake,
}

/// A user that subscribed to or unsubscribed from a scheduled event.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildScheduledEventUser {
    /// The ID of the scheduled event.
    pub guild_scheduled_event_id: Snowflake,
    /// The ID of the user.
    pub user_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Snowflake,
}

/// A soundboard sound that was deleted.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildSoundboardSoundDelete {
    /// The ID of the deleted sound.
    pub sound_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Snowflake,
}

/// The soundboard sounds of a guild.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoundboardSounds {
    /// The sounds.
    pub soundboard_sounds: Vec<SoundboardSound>,
    /// The ID of the guild.
    pub guild_id: Snowflake,
}

/// An integration that was deleted.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrationDelete {
    /// The ID of the integration.
    pub id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The ID of the application of the integration, if it has one.
    pub application_id: Option<Snowflake>,
}

/// An invite that was deleted.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InviteDelete {
    /// The ID of the channel the invite was for.
    pub channel_id: Snowflake,
    /// The ID of the guild the invite was for.
    pub guild_id: Option<Snowflake>,
    /// The invite's code.
    pub code: String,
}

/// A message that was deleted.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageDelete {
    /// The ID of the deleted message.
    pub id: Snowflake,
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
}

/// Multiple messages that were deleted at once.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageDeleteBulk {
    /// The IDs of the deleted messages.
    pub ids: Vec<Snowflake>,
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
}

/// A reaction that was added to or removed from a message.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageReaction {
    /// The ID of the user who reacted.
    pub user_id: Snowflake,
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the message.
    pub message_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
    /// The member who reacted. This is only sent when a reaction is added in a guild.
    pub member: Option<Member>,
    /// The partial emoji of the reaction.
    pub emoji: Emoji,
    /// The ID of the author of the message. This is only sent when a reaction is added.
    pub message_author_id: Option<Snowflake>,
    /// Whether the reaction is a super reaction.
    #[serde(default)]
    pub burst: bool,
    /// The colours used for the super reaction animation. This is only sent when a reaction is
    /// added.
    #[serde(default)]
    pub burst_colors: Vec<String>,
    /// The type of the reaction.
    #[serde(rename = "type")]
    pub kind: ReactionType,
}

/// A message whose reactions were all removed.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageReactionRemoveAll {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the message.
    pub message_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
}

/// A message whose reactions for an emoji were all removed.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageReactionRemoveEmoji {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
    /// The ID of the message.
    pub message_id: Snowflake,
    /// The partial emoji that was removed.
    pub emoji: Emoji,
}

/// A vote that was added to or removed from a poll.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessagePollVote {
    /// The ID of the user who voted.
    pub user_id: Snowflake,
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the message.
    pub message_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
    /// The ID of the answer.
    pub answer_id: u32,
}

/// A user who started typing.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TypingStart {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Option<Snowflake>,
    /// The ID of the user.
    pub user_id: Snowflake,
    /// When the user started typing, as a Unix timestamp in seconds.
    pub timestamp: u64,
    /// The member who started typing, if this happened in a guild.
    pub member: Option<Member>,
}

/// An effect, such as an emoji or a soundboard sound, sent in a voice channel.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceChannelEffectSend {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The ID of the user who sent the effect.
    pub user_id: Snowflake,
    /// The emoji that was sent.
    pub emoji: Option<Emoji>,
    /// The type of emoji animation. This is 0 for premium animations and 1 for basic ones.
    pub animation_type: Option<u8>,
    /// The ID of the emoji animation.
    pub animation_id: Option<u64>,
    /// The ID of the soundboard sound.
    pub sound_id: Option<Value>,
    /// The volume of the soundboard sound, from 0 to 1.
    pub sound_volume: Option<f64>,
}

/// The voice server used to connect to a guild's voice channels.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceServerUpdate {
    /// The token used to connect to the voice server.
    pub token: String,
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The host of the voice server. When this is not set, the server became unavailable and a
    /// new update follows.
    pub endpoint: Option<String>,
}

/// A change to the webhooks of a channel.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhooksUpdate {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The ID of the channel.
    pub channel_id: Snowflake,
}

/// A gateway command that was rate limited.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimited {
    /// The opcode of the command.
    pub opcode: u8,
    /// The number of seconds to wait before sending the command again.
    pub retry_after: f64,
    /// Additional information about the command.
    pub meta: Value,
}

/// A thread that was deleted.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreadDelete {
    /// The thread's ID.
    pub id: Snowflake,
    /// The ID of the guild the thread belongs to.
    pub guild_id: Option<Snowflake>,
    /// The ID of the channel the thread was created in.
    pub parent_id: Option<Snowflake>,
    /// The type of the thread.
    #[serde(rename = "type")]
    pub kind: ChannelType,
}

/// An event received from the gateway, or a change to the state of the connection.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Event {
    /// The connection is ready.
    Ready(Box<Ready>),
    /// The session was resumed after a reconnect.
    Resumed,
    /// The connection was closed. ``reconnecting`` is false if the shard does not try to
    /// connect again.
    Disconnected {
        code: Option<u16>,
        reason: String,
        reconnecting: bool,
    },

    /// The permissions of an application command were updated.
    ApplicationCommandPermissionsUpdate(GuildApplicationCommandPermissions),
    /// An auto moderation rule was created.
    AutoModerationRuleCreate(Box<AutoModerationRule>),
    /// An auto moderation rule was updated.
    AutoModerationRuleUpdate(Box<AutoModerationRule>),
    /// An auto moderation rule was deleted.
    AutoModerationRuleDelete(Box<AutoModerationRule>),
    /// An auto moderation rule was triggered and an action was taken.
    AutoModerationActionExecution(Box<AutoModerationActionExecution>),
    /// A channel was created.
    ChannelCreate(Box<Channel>),
    /// A channel was updated.
    ChannelUpdate(Box<Channel>),
    /// A channel was deleted.
    ChannelDelete(Box<Channel>),
    /// The requested channel information was received.
    ChannelInfo(ChannelInfo),
    /// A message was pinned or unpinned in a channel.
    ChannelPinsUpdate(ChannelPinsUpdate),
    /// A thread was created, or the current user was added to a private thread.
    ThreadCreate(Box<Channel>),
    /// A thread was updated.
    ThreadUpdate(Box<Channel>),
    /// A thread was deleted.
    ThreadDelete(ThreadDelete),
    /// The current user gained access to a channel with active threads.
    ThreadListSync(ThreadListSync),
    /// The current user's membership of a thread was updated.
    ThreadMemberUpdate(Box<ThreadMember>),
    /// Users were added to or removed from a thread.
    ThreadMembersUpdate(ThreadMembersUpdate),
    /// An entitlement was created.
    EntitlementCreate(Box<Entitlement>),
    /// An entitlement was updated.
    EntitlementUpdate(Box<Entitlement>),
    /// An entitlement was deleted.
    EntitlementDelete(Box<Entitlement>),
    /// A guild became available, or the current user joined a guild.
    GuildCreate(Box<GuildCreate>),
    /// A guild is unavailable due to an outage.
    GuildUnavailable(UnavailableGuild),
    /// A guild was updated.
    GuildUpdate(Box<Guild>),
    /// A guild became unavailable, or the current user left or was removed from a guild.
    GuildDelete(UnavailableGuild),
    /// An audit log entry was created.
    GuildAuditLogEntryCreate(Box<AuditLogEntry>),
    /// A user was banned from a guild.
    GuildBanAdd(Box<GuildUser>),
    /// A user was unbanned from a guild.
    GuildBanRemove(Box<GuildUser>),
    /// The emojis of a guild were updated.
    GuildEmojisUpdate(GuildEmojisUpdate),
    /// The stickers of a guild were updated.
    GuildStickersUpdate(GuildStickersUpdate),
    /// The integrations of a guild were updated.
    GuildIntegrationsUpdate(GuildIdOnly),
    /// A user joined a guild.
    GuildMemberAdd(Box<Member>),
    /// A user left or was removed from a guild.
    GuildMemberRemove(Box<GuildUser>),
    /// A guild member was updated.
    GuildMemberUpdate(Box<Member>),
    /// A chunk of requested guild members was received.
    GuildMembersChunk(GuildMembersChunk),
    /// A role was created.
    GuildRoleCreate(Box<GuildRole>),
    /// A role was updated.
    GuildRoleUpdate(Box<GuildRole>),
    /// A role was deleted.
    GuildRoleDelete(GuildRoleDelete),
    /// A scheduled event was created.
    GuildScheduledEventCreate(Box<GuildScheduledEvent>),
    /// A scheduled event was updated.
    GuildScheduledEventUpdate(Box<GuildScheduledEvent>),
    /// A scheduled event was deleted.
    GuildScheduledEventDelete(Box<GuildScheduledEvent>),
    /// A user subscribed to a scheduled event.
    GuildScheduledEventUserAdd(GuildScheduledEventUser),
    /// A user unsubscribed from a scheduled event.
    GuildScheduledEventUserRemove(GuildScheduledEventUser),
    /// A soundboard sound was created.
    GuildSoundboardSoundCreate(Box<SoundboardSound>),
    /// A soundboard sound was updated.
    GuildSoundboardSoundUpdate(Box<SoundboardSound>),
    /// A soundboard sound was deleted.
    GuildSoundboardSoundDelete(GuildSoundboardSoundDelete),
    /// Multiple soundboard sounds of a guild were updated.
    GuildSoundboardSoundsUpdate(SoundboardSounds),
    /// The requested soundboard sounds were received.
    SoundboardSounds(SoundboardSounds),
    /// An integration was created.
    IntegrationCreate(Box<Integration>),
    /// An integration was updated.
    IntegrationUpdate(Box<Integration>),
    /// An integration was deleted.
    IntegrationDelete(IntegrationDelete),
    /// A user interacted with the app.
    InteractionCreate(Box<crate::internal::models::Interaction>),
    /// An invite was created.
    InviteCreate(Box<InviteCreate>),
    /// An invite was deleted.
    InviteDelete(InviteDelete),
    /// A message was sent.
    MessageCreate(Box<Message>),
    /// A message was edited.
    MessageUpdate(Box<Message>),
    /// A message was deleted.
    MessageDelete(MessageDelete),
    /// Multiple messages were deleted at once.
    MessageDeleteBulk(MessageDeleteBulk),
    /// A reaction was added to a message.
    MessageReactionAdd(Box<MessageReaction>),
    /// A reaction was removed from a message.
    MessageReactionRemove(Box<MessageReaction>),
    /// All reactions were removed from a message.
    MessageReactionRemoveAll(MessageReactionRemoveAll),
    /// All reactions for an emoji were removed from a message.
    MessageReactionRemoveEmoji(Box<MessageReactionRemoveEmoji>),
    /// A user voted on a poll.
    MessagePollVoteAdd(MessagePollVote),
    /// A user removed their vote from a poll.
    MessagePollVoteRemove(MessagePollVote),
    /// The presence of a user was updated.
    PresenceUpdate(Box<Presence>),
    /// A gateway command was rate limited.
    RateLimited(RateLimited),
    /// A stage started.
    StageInstanceCreate(StageInstance),
    /// A stage was updated.
    StageInstanceUpdate(StageInstance),
    /// A stage ended.
    StageInstanceDelete(StageInstance),
    /// A premium app subscription was created.
    SubscriptionCreate(Box<Subscription>),
    /// A premium app subscription was updated.
    SubscriptionUpdate(Box<Subscription>),
    /// A premium app subscription was deleted.
    SubscriptionDelete(Box<Subscription>),
    /// A user started typing in a channel.
    TypingStart(Box<TypingStart>),
    /// The current user was updated.
    UserUpdate(Box<User>),
    /// An effect was sent in the voice channel the current user is connected to.
    VoiceChannelEffectSend(Box<VoiceChannelEffectSend>),
    /// The start time of a voice channel's session changed.
    VoiceChannelStartTimeUpdate(VoiceChannelStartTimeUpdate),
    /// The status of a voice channel changed.
    VoiceChannelStatusUpdate(VoiceChannelStatusUpdate),
    /// A user joined, left or moved between voice channels, or their voice state changed.
    VoiceStateUpdate(Box<VoiceState>),
    /// The voice server of a guild changed.
    VoiceServerUpdate(VoiceServerUpdate),
    /// A webhook of a channel was created, updated or deleted.
    WebhooksUpdate(WebhooksUpdate),

    /// An event that is not known to this version of the library.
    Unknown { name: String, data: Value },
    /// A known event whose data could not be parsed. The data is kept as sent by Discord.
    Malformed {
        name: String,
        error: String,
        data: Value,
    },
}

#[cfg(feature = "http")]
impl crate::internal::models::Attach for Event {
    #[allow(clippy::needless_borrow, unused_imports)]
    fn attach(&mut self, http: &crate::internal::http::Http) {
        use crate::internal::models::attach::{AttachFallback, Probe, ProbeAttach};
        match self {
            Self::Ready(value) => (&Probe::new(value)).probe_attach(http),
            Self::ApplicationCommandPermissionsUpdate(value) => {
                (&Probe::new(value)).probe_attach(http)
            }
            Self::AutoModerationRuleCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::AutoModerationRuleUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::AutoModerationRuleDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::AutoModerationActionExecution(value) => (&Probe::new(value)).probe_attach(http),
            Self::ChannelCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::ChannelUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::ChannelDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::ChannelInfo(value) => (&Probe::new(value)).probe_attach(http),
            Self::ChannelPinsUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::ThreadCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::ThreadUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::ThreadDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::ThreadListSync(value) => (&Probe::new(value)).probe_attach(http),
            Self::ThreadMemberUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::ThreadMembersUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::EntitlementCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::EntitlementUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::EntitlementDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildUnavailable(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildAuditLogEntryCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildBanAdd(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildBanRemove(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildEmojisUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildStickersUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildIntegrationsUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildMemberAdd(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildMemberRemove(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildMemberUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildMembersChunk(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildRoleCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildRoleUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildRoleDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildScheduledEventCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildScheduledEventUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildScheduledEventDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildScheduledEventUserAdd(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildScheduledEventUserRemove(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildSoundboardSoundCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildSoundboardSoundUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildSoundboardSoundDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::GuildSoundboardSoundsUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::SoundboardSounds(value) => (&Probe::new(value)).probe_attach(http),
            Self::IntegrationCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::IntegrationUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::IntegrationDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::InteractionCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::InviteCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::InviteDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageDeleteBulk(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageReactionAdd(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageReactionRemove(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageReactionRemoveAll(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessageReactionRemoveEmoji(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessagePollVoteAdd(value) => (&Probe::new(value)).probe_attach(http),
            Self::MessagePollVoteRemove(value) => (&Probe::new(value)).probe_attach(http),
            Self::PresenceUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::RateLimited(value) => (&Probe::new(value)).probe_attach(http),
            Self::StageInstanceCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::StageInstanceUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::StageInstanceDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::SubscriptionCreate(value) => (&Probe::new(value)).probe_attach(http),
            Self::SubscriptionUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::SubscriptionDelete(value) => (&Probe::new(value)).probe_attach(http),
            Self::TypingStart(value) => (&Probe::new(value)).probe_attach(http),
            Self::UserUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::VoiceChannelEffectSend(value) => (&Probe::new(value)).probe_attach(http),
            Self::VoiceChannelStartTimeUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::VoiceChannelStatusUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::VoiceStateUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::VoiceServerUpdate(value) => (&Probe::new(value)).probe_attach(http),
            Self::WebhooksUpdate(value) => (&Probe::new(value)).probe_attach(http),
            _ => {}
        }
    }
}

#[cfg(feature = "http")]
mod scope {
    use super::*;
    use crate::internal::models::AfterAttach;

    impl AfterAttach for GuildCreate {
        fn after_attach(&mut self) {
            let id = self.guild.id;
            self.members.iter_mut().for_each(|m| m.guild_id = Some(id));
            self.channels
                .iter_mut()
                .chain(&mut self.threads)
                .for_each(|channel| {
                    let data = channel.data_mut();
                    data.guild_id = data.guild_id.or(Some(id));
                });
            self.voice_states
                .iter_mut()
                .for_each(|v| v.guild_id = v.guild_id.or(Some(id)));
            self.soundboard_sounds
                .iter_mut()
                .for_each(|s| s.guild_id = Some(id));
            self.presences
                .iter_mut()
                .for_each(|p| p.guild_id = Some(id));
        }
    }

    impl AfterAttach for GuildRole {
        fn after_attach(&mut self) {
            self.role.guild_id = Some(self.guild_id);
        }
    }

    impl AfterAttach for GuildEmojisUpdate {
        fn after_attach(&mut self) {
            self.emojis
                .iter_mut()
                .for_each(|e| e.guild_id = Some(self.guild_id));
        }
    }

    impl AfterAttach for GuildStickersUpdate {
        fn after_attach(&mut self) {
            self.stickers
                .iter_mut()
                .for_each(|s| s.guild_id = Some(self.guild_id));
        }
    }

    impl AfterAttach for SoundboardSounds {
        fn after_attach(&mut self) {
            self.soundboard_sounds
                .iter_mut()
                .for_each(|s| s.guild_id = Some(self.guild_id));
        }
    }

    impl AfterAttach for GuildMembersChunk {
        fn after_attach(&mut self) {
            self.members
                .iter_mut()
                .for_each(|m| m.guild_id = Some(self.guild_id));
        }
    }

    impl AfterAttach for MessageReaction {
        fn after_attach(&mut self) {
            if let Some(member) = &mut self.member {
                member.guild_id = member.guild_id.or(self.guild_id);
            }
        }
    }

    impl AfterAttach for TypingStart {
        fn after_attach(&mut self) {
            if let Some(member) = &mut self.member {
                member.guild_id = member.guild_id.or(self.guild_id);
            }
        }
    }
}

fn de<T: DeserializeOwned>(json: &str) -> serde_json::Result<T> {
    serde_json::from_str(json)
}

fn de_box<T: DeserializeOwned>(json: &str) -> serde_json::Result<Box<T>> {
    serde_json::from_str(json).map(Box::new)
}

fn guild_create(json: &str) -> serde_json::Result<Event> {
    #[derive(Deserialize)]
    struct Probe {
        #[serde(default)]
        unavailable: bool,
        name: Option<IgnoredAny>,
    }
    let probe: Probe = de(json)?;
    if probe.unavailable || probe.name.is_none() {
        de(json).map(Event::GuildUnavailable)
    } else {
        de_box(json).map(Event::GuildCreate)
    }
}

impl Event {
    /// Builds an event from a dispatch name (`t`) and its raw `d` JSON.
    pub fn from_dispatch(name: &str, data: &str) -> Event {
        use Event as E;
        let parsed: serde_json::Result<Event> = match name {
            "READY" => de_box(data).map(E::Ready),
            "RESUMED" => Ok(E::Resumed),
            "APPLICATION_COMMAND_PERMISSIONS_UPDATE" => {
                de(data).map(E::ApplicationCommandPermissionsUpdate)
            }
            "AUTO_MODERATION_RULE_CREATE" => de_box(data).map(E::AutoModerationRuleCreate),
            "AUTO_MODERATION_RULE_UPDATE" => de_box(data).map(E::AutoModerationRuleUpdate),
            "AUTO_MODERATION_RULE_DELETE" => de_box(data).map(E::AutoModerationRuleDelete),
            "AUTO_MODERATION_ACTION_EXECUTION" => {
                de_box(data).map(E::AutoModerationActionExecution)
            }
            "CHANNEL_CREATE" => de_box(data).map(E::ChannelCreate),
            "CHANNEL_UPDATE" => de_box(data).map(E::ChannelUpdate),
            "CHANNEL_DELETE" => de_box(data).map(E::ChannelDelete),
            "CHANNEL_INFO" => de(data).map(E::ChannelInfo),
            "CHANNEL_PINS_UPDATE" => de(data).map(E::ChannelPinsUpdate),
            "THREAD_CREATE" => de_box(data).map(E::ThreadCreate),
            "THREAD_UPDATE" => de_box(data).map(E::ThreadUpdate),
            "THREAD_DELETE" => de(data).map(E::ThreadDelete),
            "THREAD_LIST_SYNC" => de(data).map(E::ThreadListSync),
            "THREAD_MEMBER_UPDATE" => de_box(data).map(E::ThreadMemberUpdate),
            "THREAD_MEMBERS_UPDATE" => de(data).map(E::ThreadMembersUpdate),
            "ENTITLEMENT_CREATE" => de_box(data).map(E::EntitlementCreate),
            "ENTITLEMENT_UPDATE" => de_box(data).map(E::EntitlementUpdate),
            "ENTITLEMENT_DELETE" => de_box(data).map(E::EntitlementDelete),
            "GUILD_CREATE" => guild_create(data),
            "GUILD_UPDATE" => de_box(data).map(E::GuildUpdate),
            "GUILD_DELETE" => de(data).map(E::GuildDelete),
            "GUILD_AUDIT_LOG_ENTRY_CREATE" => de_box(data).map(E::GuildAuditLogEntryCreate),
            "GUILD_BAN_ADD" => de_box(data).map(E::GuildBanAdd),
            "GUILD_BAN_REMOVE" => de_box(data).map(E::GuildBanRemove),
            "GUILD_EMOJIS_UPDATE" => de(data).map(E::GuildEmojisUpdate),
            "GUILD_STICKERS_UPDATE" => de(data).map(E::GuildStickersUpdate),
            "GUILD_INTEGRATIONS_UPDATE" => de(data).map(E::GuildIntegrationsUpdate),
            "GUILD_MEMBER_ADD" => de_box(data).map(E::GuildMemberAdd),
            "GUILD_MEMBER_REMOVE" => de_box(data).map(E::GuildMemberRemove),
            "GUILD_MEMBER_UPDATE" => de_box(data).map(E::GuildMemberUpdate),
            "GUILD_MEMBERS_CHUNK" => de(data).map(E::GuildMembersChunk),
            "GUILD_ROLE_CREATE" => de_box(data).map(E::GuildRoleCreate),
            "GUILD_ROLE_UPDATE" => de_box(data).map(E::GuildRoleUpdate),
            "GUILD_ROLE_DELETE" => de(data).map(E::GuildRoleDelete),
            "GUILD_SCHEDULED_EVENT_CREATE" => de_box(data).map(E::GuildScheduledEventCreate),
            "GUILD_SCHEDULED_EVENT_UPDATE" => de_box(data).map(E::GuildScheduledEventUpdate),
            "GUILD_SCHEDULED_EVENT_DELETE" => de_box(data).map(E::GuildScheduledEventDelete),
            "GUILD_SCHEDULED_EVENT_USER_ADD" => de(data).map(E::GuildScheduledEventUserAdd),
            "GUILD_SCHEDULED_EVENT_USER_REMOVE" => de(data).map(E::GuildScheduledEventUserRemove),
            "GUILD_SOUNDBOARD_SOUND_CREATE" => de_box(data).map(E::GuildSoundboardSoundCreate),
            "GUILD_SOUNDBOARD_SOUND_UPDATE" => de_box(data).map(E::GuildSoundboardSoundUpdate),
            "GUILD_SOUNDBOARD_SOUND_DELETE" => de(data).map(E::GuildSoundboardSoundDelete),
            "GUILD_SOUNDBOARD_SOUNDS_UPDATE" => de(data).map(E::GuildSoundboardSoundsUpdate),
            "SOUNDBOARD_SOUNDS" => de(data).map(E::SoundboardSounds),
            "INTEGRATION_CREATE" => de_box(data).map(E::IntegrationCreate),
            "INTEGRATION_UPDATE" => de_box(data).map(E::IntegrationUpdate),
            "INTEGRATION_DELETE" => de(data).map(E::IntegrationDelete),
            "INTERACTION_CREATE" => de(data).map(E::InteractionCreate),
            "INVITE_CREATE" => de_box(data).map(E::InviteCreate),
            "INVITE_DELETE" => de(data).map(E::InviteDelete),
            "MESSAGE_CREATE" => de_box(data).map(E::MessageCreate),
            "MESSAGE_UPDATE" => de_box(data).map(E::MessageUpdate),
            "MESSAGE_DELETE" => de(data).map(E::MessageDelete),
            "MESSAGE_DELETE_BULK" => de(data).map(E::MessageDeleteBulk),
            "MESSAGE_REACTION_ADD" => de_box(data).map(E::MessageReactionAdd),
            "MESSAGE_REACTION_REMOVE" => de_box(data).map(E::MessageReactionRemove),
            "MESSAGE_REACTION_REMOVE_ALL" => de(data).map(E::MessageReactionRemoveAll),
            "MESSAGE_REACTION_REMOVE_EMOJI" => de_box(data).map(E::MessageReactionRemoveEmoji),
            "MESSAGE_POLL_VOTE_ADD" => de(data).map(E::MessagePollVoteAdd),
            "MESSAGE_POLL_VOTE_REMOVE" => de(data).map(E::MessagePollVoteRemove),
            "PRESENCE_UPDATE" => de_box(data).map(E::PresenceUpdate),
            "RATE_LIMITED" => de(data).map(E::RateLimited),
            "STAGE_INSTANCE_CREATE" => de(data).map(E::StageInstanceCreate),
            "STAGE_INSTANCE_UPDATE" => de(data).map(E::StageInstanceUpdate),
            "STAGE_INSTANCE_DELETE" => de(data).map(E::StageInstanceDelete),
            "SUBSCRIPTION_CREATE" => de_box(data).map(E::SubscriptionCreate),
            "SUBSCRIPTION_UPDATE" => de_box(data).map(E::SubscriptionUpdate),
            "SUBSCRIPTION_DELETE" => de_box(data).map(E::SubscriptionDelete),
            "TYPING_START" => de_box(data).map(E::TypingStart),
            "USER_UPDATE" => de_box(data).map(E::UserUpdate),
            "VOICE_CHANNEL_EFFECT_SEND" => de_box(data).map(E::VoiceChannelEffectSend),
            "VOICE_CHANNEL_START_TIME_UPDATE" => de(data).map(E::VoiceChannelStartTimeUpdate),
            "VOICE_CHANNEL_STATUS_UPDATE" => de(data).map(E::VoiceChannelStatusUpdate),
            "VOICE_STATE_UPDATE" => de_box(data).map(E::VoiceStateUpdate),
            "VOICE_SERVER_UPDATE" => de(data).map(E::VoiceServerUpdate),
            "WEBHOOKS_UPDATE" => de(data).map(E::WebhooksUpdate),
            _ => {
                return E::Unknown {
                    name: name.to_owned(),
                    data: serde_json::from_str(data).unwrap_or(Value::Null),
                };
            }
        };
        parsed.unwrap_or_else(|error| E::Malformed {
            name: name.to_owned(),
            error: error.to_string(),
            data: serde_json::from_str(data).unwrap_or(Value::Null),
        })
    }

    /// The guild an event belongs to, when it is obvious from the payload.
    pub fn guild_id(&self) -> Option<Snowflake> {
        match self {
            Self::ChannelCreate(c) | Self::ChannelUpdate(c) | Self::ChannelDelete(c) => c.guild_id,
            Self::ThreadCreate(c) | Self::ThreadUpdate(c) => c.guild_id,
            Self::GuildCreate(g) => Some(g.guild.id),
            Self::GuildUpdate(g) => Some(g.id),
            Self::GuildUnavailable(g) | Self::GuildDelete(g) => Some(g.id),
            Self::GuildMemberAdd(m) | Self::GuildMemberUpdate(m) => m.guild_id,
            Self::GuildMemberRemove(u) | Self::GuildBanAdd(u) | Self::GuildBanRemove(u) => {
                Some(u.guild_id)
            }
            Self::GuildMembersChunk(c) => Some(c.guild_id),
            Self::GuildRoleCreate(r) | Self::GuildRoleUpdate(r) => Some(r.guild_id),
            Self::GuildRoleDelete(r) => Some(r.guild_id),
            Self::MessageCreate(m) | Self::MessageUpdate(m) => m.guild_id,
            Self::MessageDelete(m) => m.guild_id,
            Self::MessageReactionAdd(r) | Self::MessageReactionRemove(r) => r.guild_id,
            Self::PresenceUpdate(p) => p.guild_id,
            Self::TypingStart(t) => t.guild_id,
            Self::VoiceStateUpdate(v) => v.guild_id,
            Self::VoiceServerUpdate(v) => Some(v.guild_id),
            Self::AutoModerationRuleCreate(r)
            | Self::AutoModerationRuleUpdate(r)
            | Self::AutoModerationRuleDelete(r) => Some(r.guild_id),
            Self::AutoModerationActionExecution(a) => Some(a.guild_id),
            Self::EntitlementCreate(e)
            | Self::EntitlementUpdate(e)
            | Self::EntitlementDelete(e) => e.guild_id,
            Self::GuildAuditLogEntryCreate(e) => e.guild_id,
            Self::GuildScheduledEventCreate(e)
            | Self::GuildScheduledEventUpdate(e)
            | Self::GuildScheduledEventDelete(e) => Some(e.guild_id),
            Self::GuildScheduledEventUserAdd(e) | Self::GuildScheduledEventUserRemove(e) => {
                Some(e.guild_id)
            }
            Self::GuildSoundboardSoundCreate(s) | Self::GuildSoundboardSoundUpdate(s) => s.guild_id,
            Self::GuildSoundboardSoundDelete(s) => Some(s.guild_id),
            Self::GuildSoundboardSoundsUpdate(s) | Self::SoundboardSounds(s) => Some(s.guild_id),
            Self::IntegrationCreate(i) | Self::IntegrationUpdate(i) => i.guild_id,
            Self::IntegrationDelete(i) => Some(i.guild_id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_guild_create() {
        let event = Event::from_dispatch(
            "GUILD_CREATE",
            r#"{"id":"41771983423143937","unavailable":true}"#,
        );
        assert!(
            matches!(event, Event::GuildUnavailable(g) if g.id == Snowflake(41771983423143937) && g.unavailable)
        );
    }

    #[test]
    fn voice_server_update() {
        let event = Event::from_dispatch(
            "VOICE_SERVER_UPDATE",
            r#"{"token":"my_token","guild_id":"41771983423143937","endpoint":"sweetwater-12345.discord.media:2048"}"#,
        );
        let Event::VoiceServerUpdate(update) = event else {
            panic!("{event:?}")
        };
        assert_eq!(
            update.endpoint.as_deref(),
            Some("sweetwater-12345.discord.media:2048")
        );
    }

    #[test]
    fn unknown_and_malformed() {
        assert!(matches!(
            Event::from_dispatch("SOMETHING_NEW", "{}"),
            Event::Unknown { .. }
        ));
        assert!(matches!(
            Event::from_dispatch("MESSAGE_DELETE", "{}"),
            Event::Malformed { .. }
        ));
    }

    #[test]
    fn objects_have_a_type() {
        let sound = r#"{"name":"Yay","sound_id":"1","volume":0.5,"emoji_id":null,"emoji_name":null,"available":true}"#;
        let events = [
            ("AUTO_MODERATION_RULE_CREATE", r#"{"id":"1","guild_id":"4","name":"r","creator_id":"2","event_type":1,"trigger_type":1,"trigger_metadata":{"keyword_filter":["cat*"]},"actions":[{"type":1,"metadata":{"custom_message":"no"}},{"type":4}],"enabled":true,"exempt_roles":[],"exempt_channels":["3"]}"#.to_owned()),
            ("AUTO_MODERATION_ACTION_EXECUTION", r#"{"guild_id":"4","action":{"type":3,"metadata":{"duration_seconds":60}},"rule_id":"1","rule_trigger_type":3,"user_id":"2","content":"a","matched_keyword":null,"matched_content":null}"#.to_owned()),
            ("ENTITLEMENT_CREATE", r#"{"id":"1","sku_id":"2","application_id":"3","user_id":"5","type":8,"deleted":false,"starts_at":null,"ends_at":null,"guild_id":"4"}"#.to_owned()),
            ("GUILD_AUDIT_LOG_ENTRY_CREATE", r#"{"id":"1","guild_id":"4","target_id":"2","user_id":"3","action_type":20,"reason":"spam"}"#.to_owned()),
            ("GUILD_SCHEDULED_EVENT_CREATE", r#"{"id":"1","guild_id":"4","channel_id":null,"creator_id":"2","name":"e","description":null,"scheduled_start_time":"2030-01-01T00:00:00Z","scheduled_end_time":"2030-01-01T01:00:00Z","privacy_level":2,"status":1,"entity_type":3,"entity_id":null,"entity_metadata":{"location":"here"},"image":"h","recurrence_rule":{"start":"2030-01-01T00:00:00Z","end":null,"frequency":2,"interval":1,"by_weekday":[0],"by_n_weekday":null,"by_month":null,"by_month_day":null,"by_year_day":null,"count":null}}"#.to_owned()),
            ("SOUNDBOARD_SOUNDS", format!(r#"{{"guild_id":"4","soundboard_sounds":[{sound}]}}"#)),
            ("INTEGRATION_CREATE", r#"{"id":"1","guild_id":"4","name":"i","type":"twitch","enabled":true,"account":{"id":"a","name":"a"},"expire_behavior":0}"#.to_owned()),
            ("SUBSCRIPTION_CREATE", r#"{"id":"1","user_id":"2","sku_ids":["3"],"entitlement_ids":["4"],"renewal_sku_ids":null,"current_period_start":"2030-01-01T00:00:00Z","current_period_end":"2030-02-01T00:00:00Z","status":0,"canceled_at":null}"#.to_owned()),
        ];
        for (name, json) in events {
            let event = Event::from_dispatch(name, &json);
            assert!(
                !matches!(event, Event::Malformed { .. } | Event::Unknown { .. }),
                "{event:?}"
            );
            let guild = (name != "SUBSCRIPTION_CREATE").then_some(Snowflake(4));
            assert_eq!(event.guild_id(), guild, "{name}");
        }
    }

    #[test]
    fn reaction_add() {
        let json = r#"{"user_id":"1","channel_id":"2","message_id":"3","guild_id":"4","emoji":{"id":null,"name":"🔥"},"burst":false,"type":0}"#;
        let Event::MessageReactionAdd(reaction) =
            Event::from_dispatch("MESSAGE_REACTION_ADD", json)
        else {
            panic!()
        };
        assert_eq!(reaction.emoji.name.as_deref(), Some("🔥"));
    }
}
