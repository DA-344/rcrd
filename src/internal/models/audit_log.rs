//! Audit Logs Resource.
//!
//! The changes of an entry are available as [`AuditLogDiff`]s, whose attributes depend on the
//! action: an updated role has [`Permissions`] and an updated channel has a [`ChannelType`]. They
//! have the names the fields have on the object that was changed.
//!
//! ```
//! use rcrd::internal::models::{AuditLogEntry, Permissions};
//!
//! # let json = r#"{"id": "1", "action_type": 31, "target_id": "2", "user_id": "3", "changes": [
//! #     {"key": "permissions", "old_value": "0", "new_value": "8"}]}"#;
//! let entry: AuditLogEntry = serde_json::from_str(json).unwrap();
//! let permissions = entry.after().get::<Permissions>("permissions");
//! assert_eq!(permissions, Some(&Permissions::ADMINISTRATOR));
//! ```

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use crate::internal::macros::{api_model, attachable, int_enum, received_model, string_enum};
use macro_rules_attribute::apply;
use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use super::{
    ApplicationCommand, ApplicationCommandPermission, Asset, AutoModerationAction,
    AutoModerationEventType, AutoModerationKeywordPreset, AutoModerationRule,
    AutoModerationTriggerMetadata, AutoModerationTriggerType, Channel, ChannelFlags, ChannelType,
    DefaultMessageNotificationLevel, DefaultReaction, ExplicitContentFilterLevel, ForumLayoutType,
    ForumTag, GuildInviteFlags, GuildMemberFlags, GuildScheduledEvent,
    GuildScheduledEventEntityMetadata, GuildScheduledEventEntityType,
    GuildScheduledEventPrivacyLevel, GuildScheduledEventRecurrenceRule, GuildScheduledEventStatus,
    IntegrationExpireBehavior, IntegrationType, InviteTargetType, MfaLevel, NsfwLevel,
    OverwriteType, PartialIntegration, PermissionOverwrite, Permissions, RoleColors, RoleFlags,
    Snowflake, SortOrderType, StagePrivacyLevel, StickerFormatType, StickerType,
    SystemChannelFlags, User, VerificationLevel, VideoQualityMode, Webhook, WebhookType,
};

/// The audit log of a guild, with the objects its entries refer to.
#[apply(received_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLog {
    /// The entries of the audit log.
    #[serde(default, rename = "audit_log_entries")]
    pub entries: Vec<AuditLogEntry>,
    /// The application commands of the entries.
    #[serde(default)]
    pub application_commands: Vec<ApplicationCommand>,
    /// The auto moderation rules of the entries.
    #[serde(default)]
    pub auto_moderation_rules: Vec<AutoModerationRule>,
    /// The scheduled events of the entries.
    #[serde(default)]
    pub guild_scheduled_events: Vec<GuildScheduledEvent>,
    /// The integrations of the entries.
    #[serde(default)]
    pub integrations: Vec<PartialIntegration>,
    /// The threads of the entries.
    #[serde(default)]
    pub threads: Vec<Channel>,
    /// The users of the entries.
    #[serde(default)]
    pub users: Vec<User>,
    /// The webhooks of the entries.
    #[serde(default)]
    pub webhooks: Vec<Webhook>,
}

macro_rules! audit_log_entry {
    ($($item:tt)*) => {
        api_model! {
            @hidden {
                /// The guild the entry was fetched from.
                #[cfg(feature = "http")]
                #[serde(skip)]
                pub(crate) guild: super::ParentGuild,
                /// The user, if it was sent with the audit log.
                #[cfg(feature = "http")]
                #[serde(skip)]
                pub(crate) known_user: ::core::option::Option<Arc<User>>,
                /// The target, if it was sent with the audit log.
                #[cfg(feature = "http")]
                #[serde(skip)]
                pub(crate) known_target: ::core::option::Option<Arc<AuditLogTarget>>,
                /// The parsed changes.
                #[serde(skip)]
                pub(crate) diffs: OnceLock<Arc<[AuditLogDiff; 2]>>,
            }
            $($item)*
        }
    };
}

/// An action that was done in a guild.
#[apply(audit_log_entry)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    /// The entry's ID.
    pub id: Snowflake,
    /// The ID of the guild. This is filled in by the library when Discord does not send it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The ID of the user or app that did the action.
    pub user_id: Option<Snowflake>,
    /// The ID of the object that was affected.
    pub target_id: Option<Snowflake>,
    /// The type of the action.
    pub action_type: AuditLogAction,
    /// The changes, as sent by Discord. The ``before`` and ``after`` namespaces are easier to use.
    #[serde(default)]
    pub changes: Vec<AuditLogChange>,
    /// Additional information about some actions.
    pub options: Option<AuditLogOptions>,
    /// The reason for the action.
    pub reason: Option<String>,
}

/// A change of an audit log entry, as sent by Discord.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogChange {
    /// The name of the changed field. A few objects use other names.
    pub key: String,
    /// The value before the change. This is not set if there was none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub old_value: Option<Value>,
    /// The value after the change. This is not set if it was removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub new_value: Option<Value>,
}

/// Additional information about an audit log entry. Which fields are set depends on the action.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditLogOptions {
    /// The ID of the application whose command permissions were changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application_id: Option<Snowflake>,
    /// The name of the auto moderation rule that was triggered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_moderation_rule_name: Option<String>,
    /// The type of the trigger of the auto moderation rule.
    #[serde(
        default,
        deserialize_with = "text_or_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub auto_moderation_rule_trigger_type: Option<AutoModerationTriggerType>,
    /// The ID of the channel in which the action happened.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<Snowflake>,
    /// The number of objects that were affected.
    #[serde(
        default,
        deserialize_with = "text_or_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub count: Option<u64>,
    /// The number of days after which inactive members were removed.
    #[serde(
        default,
        deserialize_with = "text_or_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub delete_member_days: Option<u64>,
    /// The ID of the role or member of the permission overwrite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Snowflake>,
    /// The number of members that were removed.
    #[serde(
        default,
        deserialize_with = "text_or_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub members_removed: Option<u64>,
    /// The ID of the message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<Snowflake>,
    /// The name of the role of the permission overwrite.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_name: Option<String>,
    /// Whether the permission overwrite is for a role or a member.
    #[serde(
        rename = "type",
        default,
        deserialize_with = "text_or_number",
        skip_serializing_if = "Option::is_none"
    )]
    pub kind: Option<OverwriteType>,
    /// The type of the integration that did the action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration_type: Option<IntegrationType>,
    /// The new status of the voice channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
}

// Discord sends the numbers of the options as strings.
trait FromNumber: Sized {
    fn from_number(value: u64) -> Option<Self>;
}

impl FromNumber for u64 {
    fn from_number(value: u64) -> Option<Self> {
        Some(value)
    }
}

impl FromNumber for OverwriteType {
    fn from_number(value: u64) -> Option<Self> {
        u8::try_from(value).ok().map(Self::from_value)
    }
}

impl FromNumber for AutoModerationTriggerType {
    fn from_number(value: u64) -> Option<Self> {
        u8::try_from(value).ok().map(Self::from_value)
    }
}

fn text_or_number<'de, T: FromNumber, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let number = match Option::<Value>::deserialize(deserializer)? {
        None => return Ok(None),
        Some(Value::String(text)) => text.parse().ok(),
        Some(value) => value.as_u64(),
    };
    number
        .and_then(T::from_number)
        .map(Some)
        .ok_or_else(|| D::Error::custom("expected a number"))
}

/// A role in the changes of an audit log entry.
#[apply(attachable)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartialRole {
    /// The role's ID.
    pub id: Snowflake,
    /// The role's name.
    pub name: String,
}

int_enum! {
    /// The type of an action in an audit log.
    pub enum AuditLogAction: u16 {
        /// The settings of the guild were changed.
        GuildUpdate = 1,
        /// A channel was created.
        ChannelCreate = 10,
        /// A channel was changed.
        ChannelUpdate = 11,
        /// A channel was deleted.
        ChannelDelete = 12,
        /// A permission overwrite was added to a channel.
        ChannelOverwriteCreate = 13,
        /// A permission overwrite of a channel was changed.
        ChannelOverwriteUpdate = 14,
        /// A permission overwrite was removed from a channel.
        ChannelOverwriteDelete = 15,
        /// Channels were moved.
        ChannelPositionUpdate = 16,
        /// A member was kicked.
        MemberKick = 20,
        /// Inactive members were removed.
        MemberPrune = 21,
        /// A user was banned.
        MemberBanAdd = 22,
        /// A user was unbanned.
        MemberBanRemove = 23,
        /// A member was changed.
        MemberUpdate = 24,
        /// Roles were added to or removed from a member.
        MemberRoleUpdate = 25,
        /// Members were moved to another voice channel.
        MemberMove = 26,
        /// Members were disconnected from a voice channel.
        MemberDisconnect = 27,
        /// An app was added to the guild.
        BotAdd = 28,
        /// A role was created.
        RoleCreate = 30,
        /// A role was changed.
        RoleUpdate = 31,
        /// A role was deleted.
        RoleDelete = 32,
        /// Roles were moved.
        RolePositionUpdate = 33,
        /// An invite was created.
        InviteCreate = 40,
        /// An invite was changed.
        InviteUpdate = 41,
        /// An invite was deleted.
        InviteDelete = 42,
        /// A webhook was created.
        WebhookCreate = 50,
        /// A webhook was changed.
        WebhookUpdate = 51,
        /// A webhook was deleted.
        WebhookDelete = 52,
        /// An emoji was created.
        EmojiCreate = 60,
        /// The name of an emoji was changed.
        EmojiUpdate = 61,
        /// An emoji was deleted.
        EmojiDelete = 62,
        /// Messages of a user were deleted.
        MessageDelete = 72,
        /// Multiple messages were deleted at once.
        MessageBulkDelete = 73,
        /// A message was pinned.
        MessagePin = 74,
        /// A message was unpinned.
        MessageUnpin = 75,
        /// An integration was added.
        IntegrationCreate = 80,
        /// An integration was changed.
        IntegrationUpdate = 81,
        /// An integration was removed.
        IntegrationDelete = 82,
        /// A stage started.
        StageInstanceCreate = 83,
        /// A stage was changed.
        StageInstanceUpdate = 84,
        /// A stage ended.
        StageInstanceDelete = 85,
        /// A sticker was created.
        StickerCreate = 90,
        /// A sticker was changed.
        StickerUpdate = 91,
        /// A sticker was deleted.
        StickerDelete = 92,
        /// A scheduled event was created.
        GuildScheduledEventCreate = 100,
        /// A scheduled event was changed.
        GuildScheduledEventUpdate = 101,
        /// A scheduled event was cancelled.
        GuildScheduledEventDelete = 102,
        /// A thread was created.
        ThreadCreate = 110,
        /// A thread was changed.
        ThreadUpdate = 111,
        /// A thread was deleted.
        ThreadDelete = 112,
        /// The permissions of a command were changed.
        ApplicationCommandPermissionUpdate = 121,
        /// A soundboard sound was created.
        SoundboardSoundCreate = 130,
        /// A soundboard sound was changed.
        SoundboardSoundUpdate = 131,
        /// A soundboard sound was deleted.
        SoundboardSoundDelete = 132,
        /// An auto moderation rule was created.
        AutoModerationRuleCreate = 140,
        /// An auto moderation rule was changed.
        AutoModerationRuleUpdate = 141,
        /// An auto moderation rule was deleted.
        AutoModerationRuleDelete = 142,
        /// A message was blocked by auto moderation.
        AutoModerationBlockMessage = 143,
        /// A message was reported by auto moderation.
        AutoModerationFlagToChannel = 144,
        /// A member was timed out by auto moderation.
        AutoModerationUserCommunicationDisabled = 145,
        /// A member was quarantined by auto moderation.
        AutoModerationQuarantineUser = 146,
        /// A request for creator monetization was created.
        CreatorMonetizationRequestCreated = 150,
        /// The terms of creator monetization were accepted.
        CreatorMonetizationTermsAccepted = 151,
        /// An onboarding question was created.
        OnboardingPromptCreate = 163,
        /// An onboarding question was changed.
        OnboardingPromptUpdate = 164,
        /// An onboarding question was deleted.
        OnboardingPromptDelete = 165,
        /// The onboarding was created.
        OnboardingCreate = 166,
        /// The onboarding was changed.
        OnboardingUpdate = 167,
        /// The server guide was created.
        HomeSettingsCreate = 190,
        /// The server guide was changed.
        HomeSettingsUpdate = 191,
        /// The status of a voice channel was set.
        VoiceChannelStatusCreate = 192,
        /// The status of a voice channel was removed.
        VoiceChannelStatusDelete = 193,
    }
}

string_enum! {
    /// The type of object an action in an audit log affects.
    pub enum AuditLogTargetType {
        /// The target is the guild.
        Guild = "guild",
        /// The target is a channel.
        Channel = "channel",
        /// The target is a thread.
        Thread = "thread",
        /// The target is a user, who can be a member of the guild.
        User = "user",
        /// The target is a role.
        Role = "role",
        /// The target is an invite, which does not have an ID.
        Invite = "invite",
        /// The target is a webhook.
        Webhook = "webhook",
        /// The target is an emoji.
        Emoji = "emoji",
        /// The target is a sticker.
        Sticker = "sticker",
        /// The target is a soundboard sound.
        SoundboardSound = "soundboard_sound",
        /// The target is an integration.
        Integration = "integration",
        /// The target is a stage.
        StageInstance = "stage_instance",
        /// The target is a scheduled event.
        GuildScheduledEvent = "guild_scheduled_event",
        /// The target is a command, or an application if its permissions apply to every command.
        ApplicationCommand = "application_command",
        /// The target is an auto moderation rule.
        AutoModerationRule = "auto_moderation_rule",
        /// The target is an onboarding question.
        OnboardingPrompt = "onboarding_prompt",
    }
}

impl AuditLogAction {
    /// Returns the type of object the action affects, if it is known.
    pub fn target_type(self) -> Option<AuditLogTargetType> {
        use AuditLogTargetType as T;
        Some(match self.value() {
            1 | 150 | 151 | 166 | 167 | 190 | 191 => T::Guild,
            10..=16 | 73 | 192 | 193 => T::Channel,
            20..=28 | 72 | 74 | 75 | 143..=146 => T::User,
            30..=33 => T::Role,
            40..=42 => T::Invite,
            50..=52 => T::Webhook,
            60..=62 => T::Emoji,
            80..=82 => T::Integration,
            83..=85 => T::StageInstance,
            90..=92 => T::Sticker,
            100..=102 => T::GuildScheduledEvent,
            110..=112 => T::Thread,
            121 => T::ApplicationCommand,
            130..=132 => T::SoundboardSound,
            140..=142 => T::AutoModerationRule,
            163..=165 => T::OnboardingPrompt,
            _ => return None,
        })
    }
}

/// The object that was affected by an action in an audit log.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum AuditLogTarget {
    /// The guild.
    Guild(Arc<super::Guild>),
    /// A channel or a thread.
    Channel(Box<Channel>),
    /// A user who is a member of the guild.
    Member(Box<super::Member>),
    /// A user.
    User(Box<User>),
    /// A role.
    Role(Box<super::Role>),
    /// A webhook.
    Webhook(Box<Webhook>),
    /// An emoji.
    Emoji(Box<super::Emoji>),
    /// A sticker.
    Sticker(Box<super::Sticker>),
    /// An integration.
    Integration(Box<PartialIntegration>),
    /// A scheduled event.
    GuildScheduledEvent(Box<GuildScheduledEvent>),
    /// A command.
    ApplicationCommand(Box<ApplicationCommand>),
    /// An auto moderation rule.
    AutoModerationRule(Box<AutoModerationRule>),
}

#[cfg(feature = "http")]
impl AuditLog {
    fn target(&self, entry: &AuditLogEntry) -> Option<AuditLogTarget> {
        use AuditLogTarget as Target;
        use AuditLogTargetType as T;
        macro_rules! find {
            ($field:ident, $target:ident) => {
                self.$field
                    .iter()
                    .find(|object| Some(object.id) == entry.target_id)
                    .cloned()
                    .map(|object| Target::$target(Box::new(object)))
            };
        }
        match entry.target_type()? {
            T::User => find!(users, User),
            T::Webhook => find!(webhooks, Webhook),
            T::Integration => find!(integrations, Integration),
            T::Thread => find!(threads, Channel),
            T::GuildScheduledEvent => find!(guild_scheduled_events, GuildScheduledEvent),
            T::ApplicationCommand => find!(application_commands, ApplicationCommand),
            T::AutoModerationRule => find!(auto_moderation_rules, AutoModerationRule),
            _ => None,
        }
    }
}

#[cfg(feature = "http")]
impl super::AfterAttach for AuditLog {
    fn after_attach(&mut self) {
        let users: std::collections::HashMap<Snowflake, Arc<User>> = self
            .users
            .iter()
            .map(|user| (user.id, Arc::new(user.clone())))
            .collect();
        let mut entries = std::mem::take(&mut self.entries);
        for entry in &mut entries {
            entry.known_user = entry.user_id.and_then(|id| users.get(&id).cloned());
            entry.known_target = self.target(entry).map(Arc::new);
        }
        self.entries = entries;
    }
}

#[cfg(feature = "http")]
impl super::AfterAttach for AuditLogEntry {
    fn after_attach(&mut self) {
        // Images in the changes use the client.
        self.diffs = OnceLock::new();
    }
}

impl AuditLogEntry {
    /// Returns the type of object that was affected, if it is known.
    pub fn target_type(&self) -> Option<AuditLogTargetType> {
        self.action_type.target_type()
    }

    /// Returns the values the changed fields had before the action. The attributes depend on the
    /// action.
    pub fn before(&self) -> &AuditLogDiff {
        &self.diffs()[0]
    }

    /// Returns the values the changed fields have after the action. The attributes depend on the
    /// action.
    pub fn after(&self) -> &AuditLogDiff {
        &self.diffs()[1]
    }

    // The changes are only parsed if they are used.
    pub(crate) fn diffs(&self) -> &Arc<[AuditLogDiff; 2]> {
        self.diffs.get_or_init(|| Arc::new(self.parse_changes()))
    }

    fn parse_changes(&self) -> [AuditLogDiff; 2] {
        let schema = Schema::of(self.action_type);
        let mut before = AuditLogDiff::with_capacity(self.changes.len());
        let mut after = AuditLogDiff::with_capacity(self.changes.len());
        for change in &self.changes {
            let (old, new) = (change.old_value.as_ref(), change.new_value.as_ref());

            // The key is the ID of a role, user or channel.
            if schema == Schema::Command && change.key.starts_with(|c: char| c.is_ascii_digit()) {
                for (diff, value) in [(&mut before, old), (&mut after, new)] {
                    let permission = value.and_then(|value| Deserialize::deserialize(value).ok());
                    let permissions = AuditLogValue::CommandPermissions(Vec::from_iter(permission));
                    diff.extend("permissions".into(), permissions);
                }
                continue;
            }

            // Only the items that were added or removed are sent.
            if let Some((added, list)) = list_change(&change.key) {
                let (name, parse) = if list.is_empty() {
                    ("roles".into(), Vec::<PartialRole>::from_change as Parse)
                } else {
                    schema.field(list)
                };
                let items = self.parse_value(&name, parse, new.or(old));
                let empty = items.emptied();
                let (gained, lost) = if added {
                    (items, empty)
                } else {
                    (empty, items)
                };
                before.extend(name.clone(), lost);
                after.extend(name, gained);
                continue;
            }

            let (name, parse) = schema.field(&change.key);
            before.set(name.clone(), self.parse_value(&name, parse, old));
            let value = self.parse_value(&name, parse, new);
            after.set(name, value);
        }
        [before, after]
    }

    fn parse_value(&self, name: &str, parse: Parse, value: Option<&Value>) -> AuditLogValue {
        match value {
            None | Some(Value::Null) => AuditLogValue::Null,
            Some(value) => parse(self, value).unwrap_or_else(|| AuditLogValue::guess(name, value)),
        }
    }
}

// Splits a key such as `$add` or `$remove_keyword_filter` into whether items were added and the
// name of the list, which is empty for the roles of a member.
fn list_change(key: &str) -> Option<(bool, &str)> {
    let key = key.strip_prefix('$')?;
    let (added, list) = match key.strip_prefix("add") {
        Some(list) => (true, list),
        None => (false, key.strip_prefix("remove")?),
    };
    Some((added, list.strip_prefix('_').unwrap_or(list)))
}

/// The values of the fields that were changed by an action, either before or after it.
///
/// Which fields exist and their types depend on the action. A field exists on both sides, and is
/// [`AuditLogValue::Null`] on the side where it has no value. For lists that are changed item by
/// item, such as the roles of a member, ``before`` has the items that were removed and ``after``
/// the ones that were added.
#[derive(Debug, Clone, Default)]
pub struct AuditLogDiff {
    // There are only a few changes, so searching them is faster than hashing the name.
    values: Vec<(Cow<'static, str>, AuditLogValue)>,
}

impl AuditLogDiff {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            values: Vec::with_capacity(capacity),
        }
    }

    fn set(&mut self, name: Cow<'static, str>, value: AuditLogValue) {
        match self.values.iter_mut().find(|(key, _)| *key == name) {
            Some((_, current)) => *current = value,
            None => self.values.push((name, value)),
        }
    }

    fn extend(&mut self, name: Cow<'static, str>, items: AuditLogValue) {
        match self.values.iter_mut().find(|(key, _)| *key == name) {
            Some((_, current)) => current.append(items),
            None => self.values.push((name, items)),
        }
    }

    /// Returns the value of a field, or nothing if the field was not changed.
    pub fn value(&self, name: &str) -> Option<&AuditLogValue> {
        self.values
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }

    /// Returns the value of a field as a type. This is ``None`` if the field was not changed, has
    /// no value, or has another type. Integers are ``i64``.
    pub fn get<T: AuditLogType>(&self, name: &str) -> Option<&T> {
        self.value(name).and_then(T::from_value)
    }

    /// Whether a field was changed.
    pub fn contains(&self, name: &str) -> bool {
        self.value(name).is_some()
    }

    /// Returns the names and values of the changed fields.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, &AuditLogValue)> {
        self.values
            .iter()
            .map(|(name, value)| (name.as_ref(), value))
    }

    /// Returns the number of changed fields.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Whether no fields were changed.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

impl Serialize for AuditLogDiff {
    /// Serializes the values, mapped by the names of the fields.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.len()))?;
        for (name, value) in self.iter() {
            map.serialize_entry(name, value)?;
        }
        map.end()
    }
}

/// A type that a changed field can have. See [`AuditLogDiff::get`].
pub trait AuditLogType: Sized {
    /// Returns the value if it has this type.
    fn from_value(value: &AuditLogValue) -> Option<&Self>;
}

// The types are listed once, and `$callback!` is called with them.
macro_rules! audit_log_values {
    ($callback:ident) => {
        $callback! {
            /// A boolean.
            Bool(bool),
            /// An integer, such as a number of seconds or a colour.
            Integer(i64),
            /// A number that is not an integer.
            Float(f64),
            /// A text or a timestamp.
            String(String),
            /// The ID of an object.
            Id(Snowflake),
            /// The IDs of multiple objects.
            Ids(Vec<Snowflake>),
            /// Multiple texts.
            Strings(Vec<String>),
            /// An image.
            Asset(Asset),
            /// Permissions.
            Permissions(Permissions),
            /// The roles that were added to or removed from a member.
            Roles(Vec<PartialRole>),
            /// The colours of a role.
            RoleColors(RoleColors),
            /// The flags of a role.
            RoleFlags(RoleFlags),
            /// The flags of a member.
            MemberFlags(GuildMemberFlags),
            /// The permission overwrites of a channel.
            Overwrites(Vec<PermissionOverwrite>),
            /// The type of a permission overwrite.
            OverwriteType(OverwriteType),
            /// The permissions of a command.
            CommandPermissions(Vec<ApplicationCommandPermission>),
            /// The type of a channel.
            ChannelType(ChannelType),
            /// The flags of a channel.
            ChannelFlags(ChannelFlags),
            /// The video quality of a voice channel.
            VideoQualityMode(VideoQualityMode),
            /// The order of posts.
            SortOrder(SortOrderType),
            /// The layout of posts.
            ForumLayout(ForumLayoutType),
            /// The tags of a forum channel.
            ForumTags(Vec<ForumTag>),
            /// The default reaction of posts.
            DefaultReaction(DefaultReaction),
            /// The verification level of the guild.
            VerificationLevel(VerificationLevel),
            /// The content filter of the guild.
            ExplicitContentFilter(ExplicitContentFilterLevel),
            /// The notification level of the guild.
            NotificationLevel(DefaultMessageNotificationLevel),
            /// The multi-factor authentication requirement of the guild.
            MfaLevel(MfaLevel),
            /// The age restriction level of the guild.
            NsfwLevel(NsfwLevel),
            /// The flags of the system channel.
            SystemChannelFlags(SystemChannelFlags),
            /// The type of target of an invite.
            InviteTargetType(InviteTargetType),
            /// The flags of an invite.
            InviteFlags(GuildInviteFlags),
            /// The type of a webhook.
            WebhookType(WebhookType),
            /// The type of a sticker.
            StickerType(StickerType),
            /// The file format of a sticker.
            StickerFormat(StickerFormatType),
            /// The type of an integration.
            IntegrationType(IntegrationType),
            /// What happens to members whose subscription expires.
            ExpireBehavior(IntegrationExpireBehavior),
            /// The privacy level of a stage.
            StagePrivacyLevel(StagePrivacyLevel),
            /// The privacy level of a scheduled event.
            EventPrivacyLevel(GuildScheduledEventPrivacyLevel),
            /// The status of a scheduled event.
            EventStatus(GuildScheduledEventStatus),
            /// The place of a scheduled event.
            EventEntityType(GuildScheduledEventEntityType),
            /// Additional data about the place of a scheduled event.
            EventEntityMetadata(GuildScheduledEventEntityMetadata),
            /// How often a scheduled event repeats.
            RecurrenceRule(GuildScheduledEventRecurrenceRule),
            /// What an auto moderation rule checks.
            RuleEventType(AutoModerationEventType),
            /// The type of trigger of an auto moderation rule.
            RuleTriggerType(AutoModerationTriggerType),
            /// The settings of the trigger of an auto moderation rule.
            RuleTriggerMetadata(AutoModerationTriggerMetadata),
            /// The lists of words of an auto moderation rule.
            RulePresets(Vec<AutoModerationKeywordPreset>),
            /// The actions of an auto moderation rule.
            RuleActions(Vec<AutoModerationAction>),
            /// A value of another type, as sent by Discord.
            Other(Value),
        }
    };
}
#[allow(unused_imports)]
pub(crate) use audit_log_values;

macro_rules! define_values {
    ($($(#[$doc:meta])* $variant:ident($ty:ty),)*) => {
        /// The value of a field that was changed.
        #[derive(Debug, Clone, Serialize)]
        #[serde(untagged)]
        #[non_exhaustive]
        pub enum AuditLogValue {
            /// The field has no value.
            Null,
            $($(#[$doc])* $variant($ty),)*
        }

        $(
            impl AuditLogType for $ty {
                /// Returns the value if it has this type.
                fn from_value(value: &AuditLogValue) -> Option<&Self> {
                    match value {
                        AuditLogValue::$variant(value) => Some(value),
                        _ => None,
                    }
                }
            }

            impl From<$ty> for AuditLogValue {
                /// Converts the given value.
                fn from(value: $ty) -> Self {
                    Self::$variant(value)
                }
            }
        )*
    };
}

audit_log_values!(define_values);

macro_rules! lists {
    ($($variant:ident),*) => {
        impl AuditLogValue {
            // An empty list of the same type.
            fn emptied(&self) -> Self {
                match self {
                    $(Self::$variant(_) => Self::$variant(Vec::new()),)*
                    Self::Other(Value::Array(_)) => Self::Other(Value::Array(Vec::new())),
                    _ => Self::Null,
                }
            }

            fn append(&mut self, other: Self) {
                match (self, other) {
                    $((Self::$variant(items), Self::$variant(other)) => items.extend(other),)*
                    (Self::Other(Value::Array(items)), Self::Other(Value::Array(other))) => {
                        items.extend(other)
                    }
                    (_, Self::Null) => {}
                    (current, other) => *current = other,
                }
            }
        }
    };
}

lists!(
    Ids,
    Strings,
    Roles,
    Overwrites,
    CommandPermissions,
    ForumTags,
    RulePresets,
    RuleActions
);

impl AuditLogValue {
    /// Whether the field has no value.
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    // The value of a field whose type is not in the schema.
    fn guess(name: &str, value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Bool(*value),
            Value::Number(number) => match number.as_i64() {
                Some(value) => Self::Integer(value),
                None => number
                    .as_f64()
                    .map_or_else(|| Self::Other(value.clone()), Self::Float),
            },
            Value::String(text) => match text.parse() {
                Ok(id) if name == "id" || name.ends_with("_id") => Self::Id(id),
                _ => Self::String(text.clone()),
            },
            other => Self::Other(other.clone()),
        }
    }
}

type Parse = fn(&AuditLogEntry, &Value) -> Option<AuditLogValue>;

trait FromChange {
    fn from_change(entry: &AuditLogEntry, value: &Value) -> Option<AuditLogValue>;
}

impl<T> FromChange for T
where
    T: for<'de> Deserialize<'de> + AuditLogType + Into<AuditLogValue>,
{
    fn from_change(_: &AuditLogEntry, value: &Value) -> Option<AuditLogValue> {
        T::deserialize(value).ok().map(Into::into)
    }
}

// Fields that hold the hash of an image.
macro_rules! images {
    ($($name:ident($entry:ident) => $path:expr;)*) => {$(
        fn $name($entry: &AuditLogEntry, value: &Value) -> Option<AuditLogValue> {
            #[allow(unused_mut)]
            let mut image = Asset::new($path, value.as_str()?);
            #[cfg(feature = "http")]
            image.http.clone_from(&$entry.http);
            Some(AuditLogValue::Asset(image))
        }
    )*};
}

images! {
    guild_icon(entry) => format!("icons/{}", entry.guild_id.or(entry.target_id)?);
    guild_splash(entry) => format!("splashes/{}", entry.guild_id.or(entry.target_id)?);
    discovery_splash(entry) => format!("discovery-splashes/{}", entry.guild_id.or(entry.target_id)?);
    guild_banner(entry) => format!("banners/{}", entry.guild_id.or(entry.target_id)?);
    role_icon(entry) => format!("role-icons/{}", entry.target_id?);
    webhook_avatar(entry) => format!("avatars/{}", entry.target_id?);
    event_image(entry) => format!("guild-events/{}", entry.target_id?);
}

// The fields of the objects. The names are the ones of the models, so `type` is `kind` and the
// hash of an image is the image.
macro_rules! schema {
    ($($name:ident { $($($key:literal)|+ => $field:ident: $parse:tt $(<$item:ty>)?,)* })*) => {
        // The type of object that the keys of an entry belong to.
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Schema { $($name,)* }

        impl Schema {
            fn known(self, key: &str) -> Option<(&'static str, Parse)> {
                match self {
                    $(Self::$name => match key {
                        $($($key)|+ => Some((stringify!($field), schema!(@parse $parse $(<$item>)?))),)*
                        _ => None,
                    },)*
                }
            }
        }
    };
    (@parse ($image:ident)) => { $image as Parse };
    (@parse $ty:ident $(<$item:ty>)?) => { <$ty $(<$item>)? as FromChange>::from_change as Parse };
}

schema! {
    Guild {
        "name" => name: String,
        "description" => description: String,
        "icon_hash" | "icon" => icon: (guild_icon),
        "splash_hash" | "splash" => splash: (guild_splash),
        "discovery_splash_hash" | "discovery_splash" => discovery_splash: (discovery_splash),
        "banner_hash" | "banner" => banner: (guild_banner),
        "verification_level" => verification_level: VerificationLevel,
        "explicit_content_filter" => explicit_content_filter: ExplicitContentFilterLevel,
        "default_message_notifications" => default_message_notifications: DefaultMessageNotificationLevel,
        "mfa_level" => mfa_level: MfaLevel,
        "nsfw_level" => nsfw_level: NsfwLevel,
        "system_channel_flags" => system_channel_flags: SystemChannelFlags,
        "features" => features: Vec<String>,
    }
    Channel {
        "name" => name: String,
        "topic" => topic: String,
        "type" => kind: ChannelType,
        "permission_overwrites" => permission_overwrites: Vec<PermissionOverwrite>,
        "flags" => flags: ChannelFlags,
        "video_quality_mode" => video_quality_mode: VideoQualityMode,
        "available_tags" => available_tags: Vec<ForumTag>,
        "applied_tags" => applied_tags: Vec<Snowflake>,
        "default_reaction_emoji" => default_reaction_emoji: DefaultReaction,
        "default_sort_order" => default_sort_order: SortOrderType,
        "default_forum_layout" => default_forum_layout: ForumLayoutType,
    }
    Overwrite {
        "id" => id: Snowflake,
        "type" => kind: OverwriteType,
        "allow" | "allow_new" => allow: Permissions,
        "deny" | "deny_new" => deny: Permissions,
    }
    Member {
        "nick" => nick: String,
        "flags" => flags: GuildMemberFlags,
    }
    Role {
        "name" => name: String,
        "permissions" | "permissions_new" => permissions: Permissions,
        "colors" => colors: RoleColors,
        "icon_hash" | "icon" => icon: (role_icon),
        "flags" => flags: RoleFlags,
    }
    Invite {
        "target_type" => target_type: InviteTargetType,
        "flags" => flags: GuildInviteFlags,
        "role_ids" => role_ids: Vec<Snowflake>,
    }
    Webhook {
        "name" => name: String,
        "type" => kind: WebhookType,
        "avatar_hash" | "avatar" => avatar: (webhook_avatar),
    }
    Emoji {
        "roles" => roles: Vec<Snowflake>,
    }
    Integration {
        "type" => kind: IntegrationType,
        "expire_behavior" => expire_behavior: IntegrationExpireBehavior,
        "scopes" => scopes: Vec<String>,
    }
    Stage {
        "privacy_level" => privacy_level: StagePrivacyLevel,
    }
    Sticker {
        "type" => kind: StickerType,
        "format_type" => format_type: StickerFormatType,
    }
    Event {
        "privacy_level" => privacy_level: GuildScheduledEventPrivacyLevel,
        "status" => status: GuildScheduledEventStatus,
        "entity_type" => entity_type: GuildScheduledEventEntityType,
        "entity_metadata" => entity_metadata: GuildScheduledEventEntityMetadata,
        "image_hash" | "image" => image: (event_image),
        "recurrence_rule" => recurrence_rule: GuildScheduledEventRecurrenceRule,
    }
    Command {}
    Sound {
        "volume" => volume: f64,
        "sound_id" => id: Snowflake,
    }
    Rule {
        "event_type" => event_type: AutoModerationEventType,
        "trigger_type" => trigger_type: AutoModerationTriggerType,
        "trigger_metadata" => trigger_metadata: AutoModerationTriggerMetadata,
        "actions" => actions: Vec<AutoModerationAction>,
        "exempt_roles" => exempt_roles: Vec<Snowflake>,
        "exempt_channels" => exempt_channels: Vec<Snowflake>,
        "keyword_filter" => keyword_filter: Vec<String>,
        "regex_patterns" => regex_patterns: Vec<String>,
        "allow_list" => allow_list: Vec<String>,
        "presets" => presets: Vec<AutoModerationKeywordPreset>,
    }
    Other {}
}

impl Schema {
    fn of(action: AuditLogAction) -> Self {
        use AuditLogTargetType as T;
        if (13..=15).contains(&action.value()) {
            return Self::Overwrite;
        }
        match action.target_type() {
            Some(T::Guild) => Self::Guild,
            Some(T::Channel | T::Thread) => Self::Channel,
            Some(T::User) => Self::Member,
            Some(T::Role) => Self::Role,
            Some(T::Invite) => Self::Invite,
            Some(T::Webhook) => Self::Webhook,
            Some(T::Emoji) => Self::Emoji,
            Some(T::Integration) => Self::Integration,
            Some(T::StageInstance) => Self::Stage,
            Some(T::Sticker) => Self::Sticker,
            Some(T::GuildScheduledEvent) => Self::Event,
            Some(T::ApplicationCommand) => Self::Command,
            Some(T::SoundboardSound) => Self::Sound,
            Some(T::AutoModerationRule) => Self::Rule,
            _ => Self::Other,
        }
    }

    fn field(self, key: &str) -> (Cow<'static, str>, Parse) {
        match self.known(key) {
            Some((name, parse)) => (name.into(), parse),
            None if key == "type" => ("kind".into(), |_, _| None),
            None => (key.to_owned().into(), |_, _| None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(action: u16, changes: Value) -> AuditLogEntry {
        serde_json::from_value(json!({
            "id": "1", "guild_id": "2", "target_id": "3", "user_id": "4",
            "action_type": action, "changes": changes
        }))
        .unwrap()
    }

    #[test]
    fn attributes_depend_on_the_action() {
        let kind = json!([{"key": "type", "new_value": 2}]);
        let channel = entry(10, kind.clone());
        assert_eq!(
            channel.after().get::<ChannelType>("kind"),
            Some(&ChannelType::GuildVoice)
        );
        // Fields without a value still exist.
        assert!(channel.before().value("kind").unwrap().is_null());
        assert!(channel.before().value("name").is_none());

        let webhook = entry(50, kind);
        assert_eq!(
            webhook.after().get::<WebhookType>("kind"),
            Some(&WebhookType::ChannelFollower)
        );
        assert_eq!(webhook.after().get::<ChannelType>("kind"), None);
    }

    #[test]
    fn values_are_typed() {
        let guild = entry(
            1,
            json!([
                {"key": "icon_hash", "old_value": "a_old", "new_value": "new"},
                {"key": "afk_channel_id", "new_value": "9"},
                {"key": "afk_timeout", "old_value": 60, "new_value": 300},
                {"key": "added_later", "new_value": {"a": 1}}
            ]),
        );
        let (before, after) = (guild.before(), guild.after());
        assert!(before.get::<Asset>("icon").unwrap().animated);
        let icon = after.get::<Asset>("icon").unwrap();
        assert!(icon.url.contains("/icons/2/new."));
        assert_eq!(after.get("afk_channel_id"), Some(&Snowflake(9)));
        assert_eq!(after.get("afk_timeout"), Some(&300i64));
        assert!(matches!(
            after.value("added_later"),
            Some(AuditLogValue::Other(_))
        ));
        assert_eq!(after.len(), 4);
    }

    #[test]
    fn unexpected_values_are_kept() {
        let role = entry(31, json!([{"key": "permissions", "new_value": "none"}]));
        let value = role.after().get::<String>("permissions");
        assert_eq!(value.map(String::as_str), Some("none"));
    }

    #[test]
    fn list_changes() {
        let member = entry(
            25,
            json!([
                {"key": "$add", "new_value": [{"id": "5", "name": "a"}, {"id": "6", "name": "b"}]},
                {"key": "$remove", "new_value": [{"id": "7", "name": "c"}]}
            ]),
        );
        let ids = |diff: &AuditLogDiff| -> Vec<u64> {
            let roles = diff.get::<Vec<PartialRole>>("roles").unwrap();
            roles.iter().map(|role| role.id.0).collect()
        };
        assert_eq!(ids(member.after()), [5, 6]);
        assert_eq!(ids(member.before()), [7]);

        let rule = entry(
            141,
            json!([{"key": "$add_keyword_filter", "new_value": ["x"]}]),
        );
        let words = |diff: &AuditLogDiff| diff.get::<Vec<String>>("keyword_filter").cloned();
        assert_eq!(words(rule.after()), Some(vec!["x".to_owned()]));
        assert_eq!(words(rule.before()), Some(vec![]));
    }

    #[test]
    fn command_permissions() {
        let command = entry(
            121,
            json!([
                {"key": "5", "new_value": {"id": "5", "type": 1, "permission": true}},
                {"key": "6", "old_value": {"id": "6", "type": 2, "permission": false}}
            ]),
        );
        let ids = |diff: &AuditLogDiff| -> Vec<u64> {
            let permissions = diff.get::<Vec<ApplicationCommandPermission>>("permissions");
            permissions.unwrap().iter().map(|p| p.id.0).collect()
        };
        assert_eq!(ids(command.after()), [5]);
        assert_eq!(ids(command.before()), [6]);
    }

    #[test]
    fn options_are_numbers() {
        let options: AuditLogOptions = serde_json::from_value(json!({
            "count": "3", "type": "1", "id": "9", "auto_moderation_rule_trigger_type": "5"
        }))
        .unwrap();
        assert_eq!(options.count, Some(3));
        assert_eq!(options.kind, Some(OverwriteType::Member));
        assert_eq!(
            options.auto_moderation_rule_trigger_type,
            Some(AutoModerationTriggerType::MentionSpam)
        );
        let json = serde_json::to_value(&options).unwrap();
        assert_eq!(json["count"], 3);
        serde_json::from_value::<AuditLogOptions>(json).unwrap();
    }
}
