//! Gateway events to Python: `(name, payload)` pairs, e.g.
//! `("MESSAGE_CREATE", Message)`, ready to dispatch to `on_message_create`
//! style handlers. Payload models are the generated classes, so
//! `payload.reply(...)` works on them directly.
//!
//! The match is over the variants that existed when this was written; a new
//! `Event` variant falls into the last arm (its payload as `None`) instead of
//! breaking the build. Add an arm for it here.

use pyo3::prelude::*;
use pyo3::types::PyDict;

#[allow(unused_imports)]
use super::convert::{Probe, ProbeToPy, ToPyFallback, to_py_serde};
use crate::internal::gateway::Event;

pub const EVENTS: &[(&str, &str)] = &[
    ("READY", "Box<Ready>"),
    (
        "APPLICATION_COMMAND_PERMISSIONS_UPDATE",
        "GuildApplicationCommandPermissions",
    ),
    ("AUTO_MODERATION_RULE_CREATE", "Box<AutoModerationRule>"),
    ("AUTO_MODERATION_RULE_UPDATE", "Box<AutoModerationRule>"),
    ("AUTO_MODERATION_RULE_DELETE", "Box<AutoModerationRule>"),
    (
        "AUTO_MODERATION_ACTION_EXECUTION",
        "Box<AutoModerationActionExecution>",
    ),
    ("CHANNEL_CREATE", "Box<Channel>"),
    ("CHANNEL_UPDATE", "Box<Channel>"),
    ("CHANNEL_DELETE", "Box<Channel>"),
    ("CHANNEL_INFO", "ChannelInfo"),
    ("CHANNEL_PINS_UPDATE", "ChannelPinsUpdate"),
    ("THREAD_CREATE", "Box<Channel>"),
    ("THREAD_UPDATE", "Box<Channel>"),
    ("THREAD_DELETE", "ThreadDelete"),
    ("THREAD_LIST_SYNC", "ThreadListSync"),
    ("THREAD_MEMBER_UPDATE", "Box<ThreadMember>"),
    ("THREAD_MEMBERS_UPDATE", "ThreadMembersUpdate"),
    ("ENTITLEMENT_CREATE", "Box<Entitlement>"),
    ("ENTITLEMENT_UPDATE", "Box<Entitlement>"),
    ("ENTITLEMENT_DELETE", "Box<Entitlement>"),
    ("GUILD_CREATE", "Box<GuildCreate>"),
    ("GUILD_UNAVAILABLE", "UnavailableGuild"),
    ("GUILD_UPDATE", "Box<Guild>"),
    ("GUILD_DELETE", "UnavailableGuild"),
    ("GUILD_AUDIT_LOG_ENTRY_CREATE", "Box<AuditLogEntry>"),
    ("GUILD_BAN_ADD", "Box<GuildUser>"),
    ("GUILD_BAN_REMOVE", "Box<GuildUser>"),
    ("GUILD_EMOJIS_UPDATE", "GuildEmojisUpdate"),
    ("GUILD_STICKERS_UPDATE", "GuildStickersUpdate"),
    ("GUILD_INTEGRATIONS_UPDATE", "GuildIdOnly"),
    ("GUILD_MEMBER_ADD", "Box<Member>"),
    ("GUILD_MEMBER_REMOVE", "Box<GuildUser>"),
    ("GUILD_MEMBER_UPDATE", "Box<Member>"),
    ("GUILD_MEMBERS_CHUNK", "GuildMembersChunk"),
    ("GUILD_ROLE_CREATE", "Box<GuildRole>"),
    ("GUILD_ROLE_UPDATE", "Box<GuildRole>"),
    ("GUILD_ROLE_DELETE", "GuildRoleDelete"),
    ("GUILD_SCHEDULED_EVENT_CREATE", "Box<GuildScheduledEvent>"),
    ("GUILD_SCHEDULED_EVENT_UPDATE", "Box<GuildScheduledEvent>"),
    ("GUILD_SCHEDULED_EVENT_DELETE", "Box<GuildScheduledEvent>"),
    ("GUILD_SCHEDULED_EVENT_USER_ADD", "GuildScheduledEventUser"),
    (
        "GUILD_SCHEDULED_EVENT_USER_REMOVE",
        "GuildScheduledEventUser",
    ),
    ("GUILD_SOUNDBOARD_SOUND_CREATE", "Box<SoundboardSound>"),
    ("GUILD_SOUNDBOARD_SOUND_UPDATE", "Box<SoundboardSound>"),
    (
        "GUILD_SOUNDBOARD_SOUND_DELETE",
        "GuildSoundboardSoundDelete",
    ),
    ("GUILD_SOUNDBOARD_SOUNDS_UPDATE", "SoundboardSounds"),
    ("SOUNDBOARD_SOUNDS", "SoundboardSounds"),
    ("INTEGRATION_CREATE", "Box<Integration>"),
    ("INTEGRATION_UPDATE", "Box<Integration>"),
    ("INTEGRATION_DELETE", "IntegrationDelete"),
    ("INTERACTION_CREATE", "Interaction"),
    ("INVITE_CREATE", "Box<InviteCreate>"),
    ("INVITE_DELETE", "InviteDelete"),
    ("MESSAGE_CREATE", "Box<Message>"),
    ("MESSAGE_UPDATE", "Box<Message>"),
    ("MESSAGE_DELETE", "MessageDelete"),
    ("MESSAGE_DELETE_BULK", "MessageDeleteBulk"),
    ("MESSAGE_REACTION_ADD", "Box<MessageReaction>"),
    ("MESSAGE_REACTION_REMOVE", "Box<MessageReaction>"),
    ("MESSAGE_REACTION_REMOVE_ALL", "MessageReactionRemoveAll"),
    (
        "MESSAGE_REACTION_REMOVE_EMOJI",
        "Box<MessageReactionRemoveEmoji>",
    ),
    ("MESSAGE_POLL_VOTE_ADD", "MessagePollVote"),
    ("MESSAGE_POLL_VOTE_REMOVE", "MessagePollVote"),
    ("PRESENCE_UPDATE", "Box<Presence>"),
    ("RATE_LIMITED", "RateLimited"),
    ("STAGE_INSTANCE_CREATE", "StageInstance"),
    ("STAGE_INSTANCE_UPDATE", "StageInstance"),
    ("STAGE_INSTANCE_DELETE", "StageInstance"),
    ("SUBSCRIPTION_CREATE", "Box<Subscription>"),
    ("SUBSCRIPTION_UPDATE", "Box<Subscription>"),
    ("SUBSCRIPTION_DELETE", "Box<Subscription>"),
    ("TYPING_START", "Box<TypingStart>"),
    ("USER_UPDATE", "Box<User>"),
    ("VOICE_CHANNEL_EFFECT_SEND", "Box<VoiceChannelEffectSend>"),
    (
        "VOICE_CHANNEL_START_TIME_UPDATE",
        "VoiceChannelStartTimeUpdate",
    ),
    ("VOICE_CHANNEL_STATUS_UPDATE", "VoiceChannelStatusUpdate"),
    ("VOICE_STATE_UPDATE", "Box<VoiceState>"),
    ("VOICE_SERVER_UPDATE", "VoiceServerUpdate"),
    ("WEBHOOKS_UPDATE", "WebhooksUpdate"),
    ("RESUMED", "Unit"),
    ("DISCONNECTED", "HashMap<String, Value>"),
];

#[allow(clippy::needless_borrow, unused_imports)]
pub fn event_to_py<'py>(py: Python<'py>, event: &Event) -> PyResult<(String, Bound<'py, PyAny>)> {
    let (name, payload): (&str, Bound<'py, PyAny>) = match event {
        Event::Ready(value) => ("READY", (&Probe(value)).probe_to_py(py)?),
        Event::ApplicationCommandPermissionsUpdate(value) => (
            "APPLICATION_COMMAND_PERMISSIONS_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::AutoModerationRuleCreate(value) => (
            "AUTO_MODERATION_RULE_CREATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::AutoModerationRuleUpdate(value) => (
            "AUTO_MODERATION_RULE_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::AutoModerationRuleDelete(value) => (
            "AUTO_MODERATION_RULE_DELETE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::AutoModerationActionExecution(value) => (
            "AUTO_MODERATION_ACTION_EXECUTION",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::ChannelCreate(value) => ("CHANNEL_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::ChannelUpdate(value) => ("CHANNEL_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::ChannelDelete(value) => ("CHANNEL_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::ChannelInfo(value) => ("CHANNEL_INFO", (&Probe(value)).probe_to_py(py)?),
        Event::ChannelPinsUpdate(value) => {
            ("CHANNEL_PINS_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::ThreadCreate(value) => ("THREAD_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::ThreadUpdate(value) => ("THREAD_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::ThreadDelete(value) => ("THREAD_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::ThreadListSync(value) => ("THREAD_LIST_SYNC", (&Probe(value)).probe_to_py(py)?),
        Event::ThreadMemberUpdate(value) => {
            ("THREAD_MEMBER_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::ThreadMembersUpdate(value) => {
            ("THREAD_MEMBERS_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::EntitlementCreate(value) => ("ENTITLEMENT_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::EntitlementUpdate(value) => ("ENTITLEMENT_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::EntitlementDelete(value) => ("ENTITLEMENT_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildCreate(value) => ("GUILD_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildUnavailable(value) => ("GUILD_UNAVAILABLE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildUpdate(value) => ("GUILD_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildDelete(value) => ("GUILD_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildAuditLogEntryCreate(value) => (
            "GUILD_AUDIT_LOG_ENTRY_CREATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildBanAdd(value) => ("GUILD_BAN_ADD", (&Probe(value)).probe_to_py(py)?),
        Event::GuildBanRemove(value) => ("GUILD_BAN_REMOVE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildEmojisUpdate(value) => {
            ("GUILD_EMOJIS_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::GuildStickersUpdate(value) => {
            ("GUILD_STICKERS_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::GuildIntegrationsUpdate(value) => (
            "GUILD_INTEGRATIONS_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildMemberAdd(value) => ("GUILD_MEMBER_ADD", (&Probe(value)).probe_to_py(py)?),
        Event::GuildMemberRemove(value) => {
            ("GUILD_MEMBER_REMOVE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::GuildMemberUpdate(value) => {
            ("GUILD_MEMBER_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::GuildMembersChunk(value) => {
            ("GUILD_MEMBERS_CHUNK", (&Probe(value)).probe_to_py(py)?)
        }
        Event::GuildRoleCreate(value) => ("GUILD_ROLE_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildRoleUpdate(value) => ("GUILD_ROLE_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildRoleDelete(value) => ("GUILD_ROLE_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::GuildScheduledEventCreate(value) => (
            "GUILD_SCHEDULED_EVENT_CREATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildScheduledEventUpdate(value) => (
            "GUILD_SCHEDULED_EVENT_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildScheduledEventDelete(value) => (
            "GUILD_SCHEDULED_EVENT_DELETE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildScheduledEventUserAdd(value) => (
            "GUILD_SCHEDULED_EVENT_USER_ADD",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildScheduledEventUserRemove(value) => (
            "GUILD_SCHEDULED_EVENT_USER_REMOVE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildSoundboardSoundCreate(value) => (
            "GUILD_SOUNDBOARD_SOUND_CREATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildSoundboardSoundUpdate(value) => (
            "GUILD_SOUNDBOARD_SOUND_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildSoundboardSoundDelete(value) => (
            "GUILD_SOUNDBOARD_SOUND_DELETE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::GuildSoundboardSoundsUpdate(value) => (
            "GUILD_SOUNDBOARD_SOUNDS_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::SoundboardSounds(value) => ("SOUNDBOARD_SOUNDS", (&Probe(value)).probe_to_py(py)?),
        Event::IntegrationCreate(value) => ("INTEGRATION_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::IntegrationUpdate(value) => ("INTEGRATION_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::IntegrationDelete(value) => ("INTEGRATION_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::InteractionCreate(value) => ("INTERACTION_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::InviteCreate(value) => ("INVITE_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::InviteDelete(value) => ("INVITE_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::MessageCreate(value) => ("MESSAGE_CREATE", (&Probe(value)).probe_to_py(py)?),
        Event::MessageUpdate(value) => ("MESSAGE_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::MessageDelete(value) => ("MESSAGE_DELETE", (&Probe(value)).probe_to_py(py)?),
        Event::MessageDeleteBulk(value) => {
            ("MESSAGE_DELETE_BULK", (&Probe(value)).probe_to_py(py)?)
        }
        Event::MessageReactionAdd(value) => {
            ("MESSAGE_REACTION_ADD", (&Probe(value)).probe_to_py(py)?)
        }
        Event::MessageReactionRemove(value) => {
            ("MESSAGE_REACTION_REMOVE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::MessageReactionRemoveAll(value) => (
            "MESSAGE_REACTION_REMOVE_ALL",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::MessageReactionRemoveEmoji(value) => (
            "MESSAGE_REACTION_REMOVE_EMOJI",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::MessagePollVoteAdd(value) => {
            ("MESSAGE_POLL_VOTE_ADD", (&Probe(value)).probe_to_py(py)?)
        }
        Event::MessagePollVoteRemove(value) => {
            ("MESSAGE_POLL_VOTE_REMOVE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::PresenceUpdate(value) => ("PRESENCE_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::RateLimited(value) => ("RATE_LIMITED", (&Probe(value)).probe_to_py(py)?),
        Event::StageInstanceCreate(value) => {
            ("STAGE_INSTANCE_CREATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::StageInstanceUpdate(value) => {
            ("STAGE_INSTANCE_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::StageInstanceDelete(value) => {
            ("STAGE_INSTANCE_DELETE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::SubscriptionCreate(value) => {
            ("SUBSCRIPTION_CREATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::SubscriptionUpdate(value) => {
            ("SUBSCRIPTION_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::SubscriptionDelete(value) => {
            ("SUBSCRIPTION_DELETE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::TypingStart(value) => ("TYPING_START", (&Probe(value)).probe_to_py(py)?),
        Event::UserUpdate(value) => ("USER_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::VoiceChannelEffectSend(value) => (
            "VOICE_CHANNEL_EFFECT_SEND",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::VoiceChannelStartTimeUpdate(value) => (
            "VOICE_CHANNEL_START_TIME_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::VoiceChannelStatusUpdate(value) => (
            "VOICE_CHANNEL_STATUS_UPDATE",
            (&Probe(value)).probe_to_py(py)?,
        ),
        Event::VoiceStateUpdate(value) => ("VOICE_STATE_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::VoiceServerUpdate(value) => {
            ("VOICE_SERVER_UPDATE", (&Probe(value)).probe_to_py(py)?)
        }
        Event::WebhooksUpdate(value) => ("WEBHOOKS_UPDATE", (&Probe(value)).probe_to_py(py)?),
        Event::Resumed => ("RESUMED", py.None().into_bound(py)),
        Event::Disconnected {
            code,
            reason,
            reconnecting,
        } => {
            let data = PyDict::new(py);
            data.set_item("code", code)?;
            data.set_item("reason", reason)?;
            data.set_item("reconnecting", reconnecting)?;
            ("DISCONNECTED", data.into_any())
        }
        Event::Unknown { name, data } | Event::Malformed { name, data, .. } => {
            return Ok((name.clone(), to_py_serde(py, data)?));
        }
        #[allow(unreachable_patterns)]
        _ => ("UNKNOWN", py.None().into_bound(py)),
    };
    Ok((name.to_owned(), payload))
}
