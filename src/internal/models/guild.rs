//! Guild Resource, Guild Member Object and Role Object.

use crate::internal::macros::{api_model, attachable, child_model};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{
    AvatarDecorationData, Collectibles, Emoji, Permissions, PremiumType, Snowflake, Sticker,
    Timestamp, User, UserFlags, UserPrimaryGuild, de_present, is_false, ser_present,
};
use crate::internal::macros::{flags, int_enum};

/// A Discord guild.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Guild {
    /// The guild's ID.
    pub id: Snowflake,
    /// The guild's name.
    pub name: String,
    /// The hash of the guild's icon, if it has one.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The hash of the guild's icon, as returned in a template.
    #[serde(rename = "icon_hash")]
    pub template_icon_hash: Option<String>,
    /// The hash of the guild's invite splash.
    #[serde(rename = "splash")]
    pub splash_hash: Option<String>,
    /// The hash of the guild's discovery splash.
    #[serde(rename = "discovery_splash")]
    pub discovery_splash_hash: Option<String>,
    /// Whether the current user owns the guild. This is only sent when fetching the current
    /// user's guilds.
    pub owner: Option<bool>,
    /// The ID of the guild's owner.
    pub owner_id: Snowflake,
    /// The current user's permissions in the guild, excluding overwrites. This is only sent
    /// when fetching the current user's guilds.
    pub permissions: Option<Permissions>,
    /// The ID of the AFK channel.
    pub afk_channel_id: Option<Snowflake>,
    /// The number of seconds after which inactive members are moved to the AFK channel.
    #[serde(default)]
    pub afk_timeout: u32,
    /// Whether the guild's widget is enabled.
    pub widget_enabled: Option<bool>,
    /// The ID of the channel the widget creates invites to.
    pub widget_channel_id: Option<Snowflake>,
    /// The guild's verification level.
    pub verification_level: VerificationLevel,
    /// The guild's default notification level.
    pub default_message_notifications: DefaultMessageNotificationLevel,
    /// The guild's explicit content filter.
    pub explicit_content_filter: ExplicitContentFilterLevel,
    /// The guild's roles.
    #[serde(default)]
    pub roles: Vec<Role>,
    /// The guild's custom emojis.
    #[serde(default)]
    pub emojis: Vec<Emoji>,
    /// The features enabled for the guild.
    #[serde(default)]
    pub features: Vec<String>,
    /// The multi-factor authentication requirement for moderators.
    pub mfa_level: MfaLevel,
    /// The ID of the application that created the guild, if it was created by a bot.
    pub application_id: Option<Snowflake>,
    /// The ID of the channel where system messages are sent.
    pub system_channel_id: Option<Snowflake>,
    /// The notifications that are turned off in the system channel.
    #[serde(default)]
    pub system_channel_flags: SystemChannelFlags,
    /// The ID of the channel that displays the guild's rules.
    pub rules_channel_id: Option<Snowflake>,
    /// The maximum number of presences. This is only set for the largest guilds.
    pub max_presences: Option<u64>,
    /// The maximum number of members.
    pub max_members: Option<u64>,
    /// The code of the guild's vanity URL.
    pub vanity_url_code: Option<String>,
    /// The guild's description.
    pub description: Option<String>,
    /// The hash of the guild's banner, if it has one.
    #[serde(rename = "banner")]
    pub banner_hash: Option<String>,
    /// The guild's boost level.
    pub premium_tier: PremiumTier,
    /// The number of boosts the guild has.
    pub premium_subscription_count: Option<u64>,
    /// The guild's preferred locale.
    #[serde(default)]
    pub preferred_locale: String,
    /// The ID of the channel that receives community updates from Discord.
    pub public_updates_channel_id: Option<Snowflake>,
    /// The maximum number of users in a video channel.
    pub max_video_channel_users: Option<u64>,
    /// The maximum number of users in a stage channel with video.
    pub max_stage_video_channel_users: Option<u64>,
    /// The approximate number of members. This is only sent when fetching a guild with counts.
    pub approximate_member_count: Option<u64>,
    /// The approximate number of online members. This is only sent when fetching a guild with
    /// counts.
    pub approximate_presence_count: Option<u64>,
    /// The welcome screen shown to new members.
    pub welcome_screen: Option<serde_json::Value>,
    /// The guild's age restriction level.
    pub nsfw_level: NsfwLevel,
    /// The guild's custom stickers.
    #[serde(default)]
    pub stickers: Vec<Sticker>,
    /// Whether the boost progress bar is displayed.
    #[serde(default)]
    pub premium_progress_bar_enabled: bool,
    /// The ID of the channel that receives safety alerts from Discord.
    pub safety_alerts_channel_id: Option<Snowflake>,
    /// The guild's incidents data.
    pub incidents_data: Option<IncidentsData>,
}

impl Guild {
    /// Whether the guild has a feature, such as ``"COMMUNITY"``.
    pub fn has_feature(&self, feature: &str) -> bool {
        self.features.iter().any(|f| f == feature)
    }

    /// Returns the default role, which has the same ID as the guild.
    pub fn everyone_role(&self) -> Option<&Role> {
        self.roles.iter().find(|r| r.id == self.id)
    }
}

/// A reference to a guild that only holds its ID.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildRef {
    /// The guild's ID.
    pub id: Snowflake,
}

impl GuildRef {
    /// Creates a reference to a guild from its ID.
    pub fn new(id: Snowflake) -> Self {
        Self {
            id,
            #[cfg(feature = "http")]
            http: None,
            binding_data: Default::default(),
        }
    }
}

/// A guild as returned when fetching the current user's guilds.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartialGuild {
    /// The guild's ID.
    pub id: Snowflake,
    /// The guild's name.
    pub name: String,
    /// The hash of the guild's icon, if it has one.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The hash of the guild's banner, if it has one.
    #[serde(rename = "banner")]
    pub banner_hash: Option<String>,
    /// Whether the current user owns the guild.
    #[serde(default)]
    pub owner: bool,
    /// The current user's permissions in the guild, excluding overwrites.
    pub permissions: Option<Permissions>,
    /// The features enabled for the guild.
    #[serde(default)]
    pub features: Vec<String>,
    /// The approximate number of members.
    pub approximate_member_count: Option<u64>,
    /// The approximate number of online members.
    pub approximate_presence_count: Option<u64>,
}

/// A guild that is offline or has not been loaded yet.
///
/// This is also the data of ``GUILD_DELETE``, which is not only sent when the bot is removed from a
/// guild. It is sent during outages too, and ``unavailable`` is true in that case.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnavailableGuild {
    /// The guild's ID.
    pub id: Snowflake,
    /// Whether the guild is unavailable because of an outage. In ``GUILD_DELETE``, this is false if
    /// the bot was removed from the guild.
    #[serde(default)]
    pub unavailable: bool,
}

/// The security actions and incidents of a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncidentsData {
    /// When invites are enabled again.
    pub invites_disabled_until: Option<Timestamp>,
    /// When direct messages between members are enabled again.
    pub dms_disabled_until: Option<Timestamp>,
    /// When direct message spam was detected.
    pub dm_spam_detected_at: Option<Timestamp>,
    /// When a raid was detected.
    pub raid_detected_at: Option<Timestamp>,
}

/// A preview of a guild.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildPreview {
    /// The guild's ID.
    pub id: Snowflake,
    /// The guild's name.
    pub name: String,
    /// The hash of the guild's icon, if it has one.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The hash of the guild's invite splash.
    #[serde(rename = "splash")]
    pub splash_hash: Option<String>,
    /// The hash of the guild's discovery splash.
    #[serde(rename = "discovery_splash")]
    pub discovery_splash_hash: Option<String>,
    /// The guild's custom emojis.
    #[serde(default)]
    pub emojis: Vec<Emoji>,
    /// The features enabled for the guild.
    #[serde(default)]
    pub features: Vec<String>,
    /// The approximate number of members.
    pub approximate_member_count: u64,
    /// The approximate number of online members.
    pub approximate_presence_count: u64,
    /// The guild's description.
    pub description: Option<String>,
    /// The guild's custom stickers.
    #[serde(default)]
    pub stickers: Vec<Sticker>,
}

int_enum! {
    /// The default notification level of a guild.
    pub enum DefaultMessageNotificationLevel: u8 {
        /// Members are notified of every message by default.
        AllMessages = 0,
        /// Members are only notified of messages that mention them by default.
        OnlyMentions = 1,
    }
}

int_enum! {
    /// The explicit content filter of a guild.
    pub enum ExplicitContentFilterLevel: u8 {
        /// Media is not scanned.
        Disabled = 0,
        /// Media sent by members without roles is scanned.
        MembersWithoutRoles = 1,
        /// Media sent by every member is scanned.
        AllMembers = 2,
    }
}

int_enum! {
    /// The multi-factor authentication requirement for moderation in a guild.
    pub enum MfaLevel: u8 {
        /// Moderators do not need multi-factor authentication.
        None = 0,
        /// Moderators must have multi-factor authentication enabled.
        Elevated = 1,
    }
}

int_enum! {
    /// The requirements members must meet before they can talk in a guild.
    pub enum VerificationLevel: u8 {
        /// There are no requirements.
        None = 0,
        /// Members must have a verified email address.
        Low = 1,
        /// Members must have been registered on Discord for more than five minutes.
        Medium = 2,
        /// Members must have been in the guild for more than ten minutes.
        High = 3,
        /// Members must have a verified phone number.
        VeryHigh = 4,
    }
}

int_enum! {
    /// The age restriction level of a guild.
    pub enum NsfwLevel: u8 {
        /// The guild has not been categorised.
        Default = 0,
        /// The guild contains explicit content.
        Explicit = 1,
        /// The guild does not contain age-restricted content.
        Safe = 2,
        /// The guild contains age-restricted content.
        AgeRestricted = 3,
    }
}

int_enum! {
    /// The boost level of a guild.
    pub enum PremiumTier: u8 {
        /// The guild has not unlocked any boost perks.
        None = 0,
        /// The guild has unlocked the level 1 perks.
        Tier1 = 1,
        /// The guild has unlocked the level 2 perks.
        Tier2 = 2,
        /// The guild has unlocked the level 3 perks.
        Tier3 = 3,
    }
}

flags! {
    /// The notifications that are turned off in the system channel of a guild.
    pub struct SystemChannelFlags: u64 as int {
        /// Notifications for new members are turned off.
        const SUPPRESS_JOIN_NOTIFICATIONS = 1 << 0;
        /// Notifications for boosts are turned off.
        const SUPPRESS_PREMIUM_SUBSCRIPTIONS = 1 << 1;
        /// Tips for setting up the guild are turned off.
        const SUPPRESS_GUILD_REMINDER_NOTIFICATIONS = 1 << 2;
        /// The sticker reply buttons on join messages are hidden.
        const SUPPRESS_JOIN_NOTIFICATION_REPLIES = 1 << 3;
        /// Notifications for role subscription purchases and renewals are turned off.
        const SUPPRESS_ROLE_SUBSCRIPTION_PURCHASE_NOTIFICATIONS = 1 << 4;
        /// The sticker reply buttons on role subscription messages are hidden.
        const SUPPRESS_ROLE_SUBSCRIPTION_PURCHASE_NOTIFICATION_REPLIES = 1 << 5;
    }
}

/// A member of a guild.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Member {
    /// The ID of the guild the member belongs to. This is filled in by the library when Discord
    /// does not send it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The user the member represents.
    pub user: Option<User>,
    /// The member's nickname.
    pub nick: Option<String>,
    /// The hash of the member's guild avatar.
    #[serde(rename = "avatar")]
    pub guild_avatar_hash: Option<String>,
    /// The hash of the member's guild banner.
    #[serde(rename = "banner")]
    pub guild_banner_hash: Option<String>,
    /// The IDs of the member's roles.
    #[serde(default)]
    pub roles: Vec<Snowflake>,
    /// When the member joined the guild.
    pub joined_at: Option<Timestamp>,
    /// When the member started boosting the guild.
    pub premium_since: Option<Timestamp>,
    /// Whether the member is deafened in voice channels.
    #[serde(default)]
    pub deaf: bool,
    /// Whether the member is muted in voice channels.
    #[serde(default)]
    pub mute: bool,
    /// The member's flags.
    #[serde(default)]
    pub flags: GuildMemberFlags,
    /// Whether the member has not yet passed membership screening.
    pub pending: Option<bool>,
    /// The member's total permissions in the channel, including overwrites. This is only sent
    /// with interactions.
    pub permissions: Option<Permissions>,
    /// When the member's timeout expires. This can be a time in the past.
    pub communication_disabled_until: Option<Timestamp>,
    /// The member's guild avatar decoration.
    #[serde(rename = "avatar_decoration_data")]
    pub guild_avatar_decoration_data: Option<AvatarDecorationData>,
    /// The member's guild collectibles.
    #[serde(rename = "collectibles")]
    pub guild_collectibles: Option<Collectibles>,
}

impl Member {
    /// Returns the member's nickname, or the user's display name if no nickname is set.
    pub fn display_name(&self) -> Option<&str> {
        self.nick
            .as_deref()
            .or_else(|| self.user.as_ref().map(User::display_name))
    }
}

/// The fields of the user, which are ``None`` if the user is not known. The flags are the ones of
/// the member, so [`Member::public_flags`] returns the ones of the user.
impl Member {
    /// The user's ID.
    pub fn id(&self) -> Option<Snowflake> {
        self.user.as_ref().map(|user| user.id)
    }

    /// The user's username.
    pub fn username(&self) -> Option<&str> {
        self.user.as_ref().map(|user| user.username.as_str())
    }

    /// The user's discriminator. This is ``"0"`` for users with a unique username.
    pub fn discriminator(&self) -> Option<&str> {
        self.user.as_ref().map(|user| user.discriminator.as_str())
    }

    /// The user's display name, without the nickname of the member.
    pub fn global_name(&self) -> Option<&str> {
        self.user
            .as_ref()
            .and_then(|user| user.global_name.as_deref())
    }

    /// Whether the user is a bot.
    pub fn bot(&self) -> Option<bool> {
        self.user.as_ref().map(|user| user.bot)
    }

    /// Whether the user is an official Discord system user.
    pub fn system(&self) -> Option<bool> {
        self.user.as_ref().map(|user| user.system)
    }

    /// Whether the user has multi-factor authentication enabled.
    pub fn mfa_enabled(&self) -> Option<bool> {
        self.user.as_ref().and_then(|user| user.mfa_enabled)
    }

    /// The user's avatar decoration.
    pub fn avatar_decoration_data(&self) -> Option<&AvatarDecorationData> {
        self.user.as_ref()?.avatar_decoration_data.as_ref()
    }

    /// The user's collectibles.
    pub fn collectibles(&self) -> Option<&Collectibles> {
        self.user.as_ref()?.collectibles.as_ref()
    }

    /// The user's banner colour as an RGB integer.
    pub fn accent_color(&self) -> Option<u32> {
        self.user.as_ref().and_then(|user| user.accent_color)
    }

    /// The user's selected language.
    pub fn locale(&self) -> Option<&str> {
        self.user.as_ref().and_then(|user| user.locale.as_deref())
    }

    /// Whether the user's email address is verified.
    pub fn verified(&self) -> Option<bool> {
        self.user.as_ref().and_then(|user| user.verified)
    }

    /// The user's email address. This requires the ``email`` OAuth2 scope.
    pub fn email(&self) -> Option<&str> {
        self.user.as_ref().and_then(|user| user.email.as_deref())
    }

    /// The type of Nitro subscription the user has.
    pub fn premium_type(&self) -> Option<PremiumType> {
        self.user.as_ref().and_then(|user| user.premium_type)
    }

    /// The flags that are visible on the user's account.
    pub fn public_flags(&self) -> Option<UserFlags> {
        self.user.as_ref().and_then(|user| user.public_flags)
    }

    /// The guild tag displayed by the user.
    pub fn primary_guild(&self) -> Option<&UserPrimaryGuild> {
        self.user
            .as_ref()
            .and_then(|user| user.primary_guild.as_ref())
    }
}

flags! {
    /// The flags of a guild member.
    pub struct GuildMemberFlags: u64 as int {
        /// The member has left and rejoined the guild.
        const DID_REJOIN = 1 << 0;
        /// The member has completed onboarding.
        const COMPLETED_ONBOARDING = 1 << 1;
        /// The member is exempt from the guild's verification requirements.
        const BYPASSES_VERIFICATION = 1 << 2;
        /// The member has started onboarding.
        const STARTED_ONBOARDING = 1 << 3;
        /// The member is a guest and can only access the voice channel they were invited to.
        const IS_GUEST = 1 << 4;
        /// The member has started the new member actions of the server guide.
        const STARTED_HOME_ACTIONS = 1 << 5;
        /// The member has completed the new member actions of the server guide.
        const COMPLETED_HOME_ACTIONS = 1 << 6;
        /// The member's username, display name or nickname is blocked by auto moderation.
        const AUTOMOD_QUARANTINED_USERNAME = 1 << 7;
        /// The member has dismissed the prompt about their direct message settings.
        const DM_SETTINGS_UPSELL_ACKNOWLEDGED = 1 << 9;
        /// The member's guild tag is blocked by auto moderation.
        const AUTOMOD_QUARANTINED_GUILD_TAG = 1 << 10;
    }
}

/// A role in a guild.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Role {
    /// The role's ID.
    pub id: Snowflake,
    /// The ID of the guild the role belongs to. This is filled in by the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The role's name.
    pub name: String,
    /// The role's colour as an RGB integer. This is deprecated in favour of ``colors``.
    #[serde(default)]
    pub color: u32,
    /// The role's colours.
    pub colors: Option<RoleColors>,
    /// Whether the role is displayed separately in the member list.
    #[serde(default)]
    pub hoist: bool,
    /// The hash of the role's icon, if it has one.
    #[serde(rename = "icon")]
    pub icon_hash: Option<String>,
    /// The Unicode emoji shown as the role's icon.
    pub unicode_emoji: Option<String>,
    /// The role's position. Roles with the same position are sorted by ID.
    #[serde(default)]
    pub position: i64,
    /// The role's permissions.
    pub permissions: Permissions,
    /// Whether the role is managed by an integration.
    #[serde(default)]
    pub managed: bool,
    /// Whether the role can be mentioned by anyone.
    #[serde(default)]
    pub mentionable: bool,
    /// The role's tags.
    pub tags: Option<RoleTags>,
    /// The role's flags.
    #[serde(default)]
    pub flags: RoleFlags,
}

impl Role {
    /// Returns the string used to mention the role.
    pub fn mention(&self) -> String {
        format!("<@&{}>", self.id)
    }
}

/// The colours of a role.
#[apply(attachable)]
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct RoleColors {
    /// The primary colour as an RGB integer.
    pub primary_color: u32,
    /// The secondary colour, which turns the role's colour into a gradient.
    pub secondary_color: Option<u32>,
    /// The tertiary colour, which turns the gradient into a holographic style.
    pub tertiary_color: Option<u32>,
}

/// The tags of a role, which describe what the role is for.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoleTags {
    /// The ID of the bot the role belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<Snowflake>,
    /// The ID of the integration the role belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integration_id: Option<Snowflake>,
    /// Whether this is the guild's booster role.
    #[serde(
        default,
        deserialize_with = "de_present",
        serialize_with = "ser_present",
        skip_serializing_if = "is_false"
    )]
    pub premium_subscriber: bool,
    /// The ID of the role's subscription SKU and listing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subscription_listing_id: Option<Snowflake>,
    /// Whether the role can be purchased.
    #[serde(
        default,
        deserialize_with = "de_present",
        serialize_with = "ser_present",
        skip_serializing_if = "is_false"
    )]
    pub available_for_purchase: bool,
    /// Whether the role is a linked role.
    #[serde(
        default,
        deserialize_with = "de_present",
        serialize_with = "ser_present",
        skip_serializing_if = "is_false"
    )]
    pub guild_connections: bool,
}

flags! {
    /// The flags of a role.
    pub struct RoleFlags: u64 as int {
        /// The role can be selected by members in an onboarding prompt.
        const IN_PROMPT = 1 << 0;
    }
}

/// A ban in a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ban {
    /// The reason for the ban.
    pub reason: Option<String>,
    /// The banned user.
    pub user: User,
}

/// The result of banning multiple users.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkBanResponse {
    /// The IDs of the users that were banned.
    pub banned_users: Vec<Snowflake>,
    /// The IDs of the users that could not be banned.
    pub failed_users: Vec<Snowflake>,
}

/// The result of a member prune.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PruneCount {
    /// The number of members that were removed, or that would be removed.
    pub pruned: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_tags_null_means_true() {
        let tags: RoleTags =
            serde_json::from_str(r#"{"premium_subscriber": null, "bot_id": "1"}"#).unwrap();
        assert!(tags.premium_subscriber);
        assert!(!tags.guild_connections);
        assert_eq!(tags.bot_id, Some(Snowflake(1)));
        let back = serde_json::to_value(&tags).unwrap();
        assert!(back.get("premium_subscriber").unwrap().is_null());
        assert!(back.get("guild_connections").is_none());
    }

    #[test]
    fn member_without_user() {
        let m: Member = serde_json::from_str(r#"{"roles":["1"],"joined_at":"2015-04-26T06:26:56.936000+00:00","deaf":false,"mute":false}"#).unwrap();
        assert!(m.user.is_none());
        assert_eq!(m.roles, vec![Snowflake(1)]);
    }
}
