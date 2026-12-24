//! The methods of guilds.

use std::collections::HashMap;
use std::sync::Arc;

use bon::bon;

use crate::internal::error::Result;
use crate::internal::http::entities::SetGuild;
use crate::internal::http::{
    AddGuildMember, BeginGuildPrune, ChannelPosition, CreateAutoModerationRule, CreateGuildChannel,
    CreateGuildScheduledEvent, CreateSoundboardSound, FileUpload, GetGuildAuditLog, GetGuildBans,
    GetGuildJoinRequests, ModifyCurrentMember, ModifyCurrentUserVoiceState, ModifyGuild,
    ModifyGuildWidget, ModifyOnboarding, ModifyWelcomeScreen, OverwriteRequest, RoleParams,
    RolePosition, SearchMessages,
};
use crate::internal::models::{
    AuditLog, AuditLogAction, AutoModerationAction, AutoModerationEventType, AutoModerationRule,
    AutoModerationTriggerMetadata, AutoModerationTriggerType, Ban, BulkBanResponse, Channel,
    ChannelType, DefaultMessageNotificationLevel, DefaultReaction, Emoji,
    ExplicitContentFilterLevel, ForumLayoutType, ForumTag, ForumTagSetting, Guild,
    GuildJoinRequest, GuildJoinRequestStatus, GuildJoinRequests, GuildPreview, GuildScheduledEvent,
    GuildScheduledEventEntityMetadata, GuildScheduledEventEntityType,
    GuildScheduledEventPrivacyLevel, GuildScheduledEventRecurrenceRule, GuildTemplate, GuildWidget,
    GuildWidgetSettings, GuildWidgetStyle, IncidentsData, Integration, Invite, Member,
    MessageSearch, NewMemberWelcome, Onboarding, Permissions, PruneCount, Role, RoleColors,
    Snowflake, SortOrderType, SoundboardSound, Sticker, SystemChannelFlags, ThreadList, Timestamp,
    VanityInvite, VerificationLevel, VoiceRegion, VoiceState, Webhook, WelcomeScreen,
};

impl Guild {
    /// Fetches the requests to join the guild.
    pub async fn join_requests(&self, params: &GetGuildJoinRequests) -> Result<GuildJoinRequests> {
        self.http()?.get_guild_join_requests(self.id, params).await
    }

    /// Approves a request to join the guild.
    pub async fn approve_join_request(&self, request_id: Snowflake) -> Result<GuildJoinRequest> {
        self.http()?
            .action_guild_join_request(self.id, request_id, GuildJoinRequestStatus::Approved, None)
            .await
    }

    /// Rejects a request to join the guild.
    pub async fn reject_join_request(
        &self,
        request_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<GuildJoinRequest> {
        self.http()?
            .action_guild_join_request(
                self.id,
                request_id,
                GuildJoinRequestStatus::Rejected,
                reason,
            )
            .await
    }

    /// Adds a user to the guild with their access token. Returns ``None`` if they are already a member.
    pub async fn add_member(
        &self,
        user_id: Snowflake,
        params: &AddGuildMember,
    ) -> Result<Option<Member>> {
        let member = self
            .http()?
            .add_guild_member(self.id, user_id, params)
            .await?;
        Ok(member.map(|member| self.adopt(member)))
    }

    /// Fetches the guild's public widget, which must be enabled.
    pub async fn widget(&self) -> Result<GuildWidget> {
        self.http()?.get_guild_widget(self.id).await
    }

    /// Downloads the image of the guild's widget as a PNG.
    pub async fn widget_image(&self, style: Option<&GuildWidgetStyle>) -> Result<Vec<u8>> {
        self.http()?.get_guild_widget_image(self.id, style).await
    }

    /// Fetches the guide shown to new members, if there is one.
    pub async fn new_member_welcome(&self) -> Result<Option<NewMemberWelcome>> {
        self.http()?.get_guild_new_member_welcome(self.id).await
    }

    // Makes objects of the guild remember it.
    fn adopt<T: SetGuild>(&self, mut value: T) -> T {
        value.set_guild(&Arc::new(self.clone()));
        value
    }

    /// Fetches the guild again, including its approximate member counts.
    pub async fn refresh(&self) -> Result<Guild> {
        self.http()?.get_guild(self.id, true).await
    }

    /// Fetches the preview of the guild.
    pub async fn preview(&self) -> Result<GuildPreview> {
        self.http()?.get_guild_preview(self.id).await
    }

    /// Leaves the guild.
    pub async fn leave(&self) -> Result<()> {
        self.http()?.leave_guild(self.id).await
    }

    /// Fetches a member of the guild.
    pub async fn fetch_member(&self, user_id: Snowflake) -> Result<Member> {
        Ok(self.adopt(self.http()?.get_guild_member(self.id, user_id).await?))
    }

    /// Fetches the client's own member in the guild.
    pub async fn me(&self) -> Result<Member> {
        Ok(self.adopt(self.http()?.get_current_user_guild_member(self.id).await?))
    }

    /// Fetches every member of the guild. This requires the guild members intent and makes multiple
    /// requests for large guilds.
    pub async fn members(&self) -> Result<Vec<Member>> {
        Ok(self.adopt(self.http()?.list_all_guild_members(self.id).await?))
    }

    /// Fetches the ban of a user.
    pub async fn fetch_ban(&self, user_id: Snowflake) -> Result<Ban> {
        self.http()?.get_guild_ban(self.id, user_id).await
    }

    /// Fetches the voice state of a member.
    pub async fn voice_state(&self, user_id: Snowflake) -> Result<VoiceState> {
        self.http()?.get_user_voice_state(self.id, user_id).await
    }

    /// Fetches the channels of the guild. Threads are not included.
    pub async fn channels(&self) -> Result<Vec<Channel>> {
        Ok(self.adopt(self.http()?.get_guild_channels(self.id).await?))
    }

    /// Fetches the active threads of the guild.
    pub async fn active_threads(&self) -> Result<ThreadList> {
        self.http()?.list_active_guild_threads(self.id).await
    }

    /// Fetches the roles of the guild.
    pub async fn roles(&self) -> Result<Vec<Role>> {
        Ok(self.adopt(self.http()?.get_guild_roles(self.id).await?))
    }

    /// Fetches a role of the guild.
    pub async fn fetch_role(&self, role_id: Snowflake) -> Result<Role> {
        Ok(self.adopt(self.http()?.get_guild_role(self.id, role_id).await?))
    }

    /// Fetches the number of members each role has. The default role is not included.
    pub async fn role_member_counts(&self) -> Result<HashMap<Snowflake, u64>> {
        self.http()?.get_guild_role_member_counts(self.id).await
    }

    /// Fetches the custom emojis of the guild.
    pub async fn emojis(&self) -> Result<Vec<Emoji>> {
        Ok(self.adopt(self.http()?.list_guild_emojis(self.id).await?))
    }

    /// Fetches a custom emoji of the guild.
    pub async fn fetch_emoji(&self, emoji_id: Snowflake) -> Result<Emoji> {
        Ok(self.adopt(self.http()?.get_guild_emoji(self.id, emoji_id).await?))
    }

    /// Fetches the custom stickers of the guild.
    pub async fn stickers(&self) -> Result<Vec<Sticker>> {
        Ok(self.adopt(self.http()?.list_guild_stickers(self.id).await?))
    }

    /// Fetches the active invites of the guild.
    pub async fn invites(&self) -> Result<Vec<Invite>> {
        self.http()?.get_guild_invites(self.id).await
    }

    /// Fetches the webhooks of the guild.
    pub async fn webhooks(&self) -> Result<Vec<Webhook>> {
        Ok(self.adopt(self.http()?.get_guild_webhooks(self.id).await?))
    }

    /// Fetches the auto moderation rules of the guild.
    pub async fn auto_moderation_rules(&self) -> Result<Vec<AutoModerationRule>> {
        let rules = self.http()?.list_auto_moderation_rules(self.id).await?;
        Ok(self.adopt(rules))
    }

    /// Fetches an auto moderation rule of the guild.
    pub async fn fetch_auto_moderation_rule(
        &self,
        rule_id: Snowflake,
    ) -> Result<AutoModerationRule> {
        let http = self.http()?;
        let rule = http.get_auto_moderation_rule(self.id, rule_id).await?;
        Ok(self.adopt(rule))
    }

    /// Fetches the scheduled events of the guild, including their numbers of subscribed users.
    pub async fn scheduled_events(&self) -> Result<Vec<GuildScheduledEvent>> {
        let http = self.http()?;
        let events = http.list_guild_scheduled_events(self.id, true).await?;
        Ok(self.adopt(events))
    }

    /// Fetches a scheduled event of the guild, including its number of subscribed users.
    pub async fn fetch_scheduled_event(&self, event_id: Snowflake) -> Result<GuildScheduledEvent> {
        let http = self.http()?;
        let event = http
            .get_guild_scheduled_event(self.id, event_id, true)
            .await?;
        Ok(self.adopt(event))
    }

    /// Fetches the soundboard sounds of the guild.
    pub async fn soundboard_sounds(&self) -> Result<Vec<SoundboardSound>> {
        let sounds = self.http()?.list_guild_soundboard_sounds(self.id).await?;
        Ok(self.adopt(sounds))
    }

    /// Fetches a soundboard sound of the guild.
    pub async fn fetch_soundboard_sound(&self, sound_id: Snowflake) -> Result<SoundboardSound> {
        let http = self.http()?;
        let sound = http.get_guild_soundboard_sound(self.id, sound_id).await?;
        Ok(self.adopt(sound))
    }

    /// Fetches the integrations of the guild. Only the first 50 are returned.
    pub async fn integrations(&self) -> Result<Vec<Integration>> {
        let integrations = self.http()?.get_guild_integrations(self.id).await?;
        Ok(self.adopt(integrations))
    }

    /// Changes the positions of channels, and moves them to other categories.
    pub async fn edit_channel_positions(
        &self,
        positions: &[ChannelPosition],
        reason: Option<&str>,
    ) -> Result<()> {
        self.http()?
            .modify_guild_channel_positions(self.id, positions, reason)
            .await
    }

    /// Changes the positions of roles, and returns every role of the guild.
    pub async fn edit_role_positions(
        &self,
        positions: &[RolePosition],
        reason: Option<&str>,
    ) -> Result<Vec<Role>> {
        let http = self.http()?;
        let roles = http
            .modify_guild_role_positions(self.id, positions, reason)
            .await?;
        Ok(self.adopt(roles))
    }

    /// Fetches the permissions of a role.
    pub async fn role_permissions(&self, role_id: Snowflake) -> Result<Permissions> {
        self.http()?
            .get_guild_role_permissions(self.id, role_id)
            .await
    }

    /// Fetches a custom sticker of the guild.
    pub async fn fetch_sticker(&self, sticker_id: Snowflake) -> Result<Sticker> {
        let http = self.http()?;
        Ok(self.adopt(http.get_guild_sticker(self.id, sticker_id).await?))
    }

    /// Creates a custom sticker in the guild.
    pub async fn create_sticker(
        &self,
        name: &str,
        file: FileUpload,
        tags: &str,
        description: &str,
        reason: Option<&str>,
    ) -> Result<Sticker> {
        let http = self.http()?;
        let sticker = http
            .create_guild_sticker(self.id, name, description, tags, file, reason)
            .await?;
        Ok(self.adopt(sticker))
    }

    /// Fetches the voice state of the client.
    pub async fn my_voice_state(&self) -> Result<VoiceState> {
        self.http()?.get_current_user_voice_state(self.id).await
    }

    /// Edits the voice state of the client in a stage channel.
    pub async fn edit_my_voice_state(&self, params: &ModifyCurrentUserVoiceState) -> Result<()> {
        self.http()?
            .modify_current_user_voice_state(self.id, params)
            .await
    }

    /// Edits the voice state of a member in a stage channel.
    pub async fn edit_voice_state(
        &self,
        user_id: Snowflake,
        channel_id: Snowflake,
        suppress: Option<bool>,
    ) -> Result<()> {
        self.http()?
            .modify_user_voice_state(self.id, user_id, channel_id, suppress)
            .await
    }

    /// Searches the messages of the guild.
    pub async fn search_messages(&self, params: &SearchMessages) -> Result<MessageSearch> {
        self.http()?.search_guild_messages(self.id, params).await
    }

    /// Fetches the templates of the guild.
    pub async fn templates(&self) -> Result<Vec<GuildTemplate>> {
        self.http()?.list_guild_templates(self.id).await
    }

    /// Creates a template of the guild. A guild can only have one.
    pub async fn create_template(
        &self,
        name: &str,
        description: Option<&str>,
    ) -> Result<GuildTemplate> {
        self.http()?
            .create_guild_template(self.id, name, description)
            .await
    }

    /// Fetches the onboarding of the guild.
    pub async fn onboarding(&self) -> Result<Onboarding> {
        self.http()?.get_guild_onboarding(self.id).await
    }

    /// Edits the onboarding of the guild.
    pub async fn edit_onboarding(&self, params: &ModifyOnboarding) -> Result<Onboarding> {
        self.http()?.modify_guild_onboarding(self.id, params).await
    }

    /// Fetches the welcome screen of the guild.
    pub async fn welcome_screen(&self) -> Result<WelcomeScreen> {
        self.http()?.get_guild_welcome_screen(self.id).await
    }

    /// Edits the welcome screen of the guild.
    pub async fn edit_welcome_screen(&self, params: &ModifyWelcomeScreen) -> Result<WelcomeScreen> {
        self.http()?
            .modify_guild_welcome_screen(self.id, params)
            .await
    }

    /// Fetches the settings of the guild's widget.
    pub async fn widget_settings(&self) -> Result<GuildWidgetSettings> {
        self.http()?.get_guild_widget_settings(self.id).await
    }

    /// Edits the guild's widget.
    pub async fn edit_widget(&self, params: &ModifyGuildWidget) -> Result<GuildWidgetSettings> {
        self.http()?.modify_guild_widget(self.id, params).await
    }

    /// Fetches the vanity invite of the guild.
    pub async fn vanity_invite(&self) -> Result<VanityInvite> {
        self.http()?.get_guild_vanity_url(self.id).await
    }

    /// Disables invites, or direct messages between members, until the given timestamps. ``None``
    /// enables them again.
    pub async fn edit_incident_actions(
        &self,
        invites_disabled_until: Option<Option<Timestamp>>,
        dms_disabled_until: Option<Option<Timestamp>>,
    ) -> Result<IncidentsData> {
        self.http()?
            .modify_guild_incident_actions(self.id, invites_disabled_until, dms_disabled_until)
            .await
    }

    /// Fetches the voice regions available to the guild.
    pub async fn voice_regions(&self) -> Result<Vec<VoiceRegion>> {
        self.http()?.get_guild_voice_regions(self.id).await
    }
}

#[bon]
impl Guild {
    /// Fetches a page of up to 1000 members, whose IDs come after ``after``.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn fetch_members(
        &self,
        limit: Option<u16>,
        after: Option<Snowflake>,
    ) -> Result<Vec<Member>> {
        Ok(self.adopt(
            self.http()?
                .list_guild_members(self.id, limit, after)
                .await?,
        ))
    }

    /// Searches for members whose username or nickname starts with the given text.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn search_members(
        &self,
        #[builder(start_fn, into)] query: String,
        limit: Option<u16>,
    ) -> Result<Vec<Member>> {
        Ok(self.adopt(
            self.http()?
                .search_guild_members(self.id, &query, limit)
                .await?,
        ))
    }

    /// Edits the guild.
    ///
    /// Only the given parameters are changed. Images are given as data URIs.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        #[builder(into)] description: Option<Option<String>>,
        verification_level: Option<Option<VerificationLevel>>,
        default_message_notifications: Option<Option<DefaultMessageNotificationLevel>>,
        explicit_content_filter: Option<Option<ExplicitContentFilterLevel>>,
        afk_channel_id: Option<Option<Snowflake>>,
        /// The number of seconds after which inactive members are moved to the AFK channel.
        afk_timeout: Option<u32>,
        #[builder(into)] icon: Option<Option<String>>,
        #[builder(into)] banner: Option<Option<String>>,
        #[builder(into)] splash: Option<Option<String>>,
        system_channel_id: Option<Option<Snowflake>>,
        system_channel_flags: Option<SystemChannelFlags>,
        rules_channel_id: Option<Option<Snowflake>>,
        public_updates_channel_id: Option<Option<Snowflake>>,
        safety_alerts_channel_id: Option<Option<Snowflake>>,
        #[builder(into)] preferred_locale: Option<Option<String>>,
        features: Option<Vec<String>>,
        premium_progress_bar_enabled: Option<bool>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Guild> {
        let params = ModifyGuild {
            name,
            description,
            verification_level,
            default_message_notifications,
            explicit_content_filter,
            afk_channel_id,
            afk_timeout,
            icon,
            banner,
            splash,
            system_channel_id,
            system_channel_flags,
            rules_channel_id,
            public_updates_channel_id,
            safety_alerts_channel_id,
            preferred_locale,
            features,
            premium_progress_bar_enabled,
            reason,
            ..Default::default()
        };
        self.http()?.modify_guild(self.id, &params).await
    }

    /// Edits the client's own member in the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit_me(
        &self,
        #[builder(into)] nick: Option<Option<String>>,
        #[builder(into)] avatar: Option<Option<String>>,
        #[builder(into)] banner: Option<Option<String>>,
        #[builder(into)] bio: Option<Option<String>>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Member> {
        let params = ModifyCurrentMember {
            nick,
            avatar,
            banner,
            bio,
            reason,
        };
        Ok(self.adopt(self.http()?.modify_current_member(self.id, &params).await?))
    }

    /// Creates a channel in the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_channel(
        &self,
        #[builder(start_fn, into)] name: String,
        #[builder(start_fn)] kind: ChannelType,
        #[builder(into)] topic: Option<String>,
        parent_id: Option<Snowflake>,
        position: Option<i64>,
        nsfw: Option<bool>,
        bitrate: Option<u32>,
        user_limit: Option<u32>,
        rate_limit_per_user: Option<u32>,
        permission_overwrites: Option<Vec<OverwriteRequest>>,
        available_tags: Option<Vec<ForumTag>>,
        default_reaction_emoji: Option<DefaultReaction>,
        default_sort_order: Option<SortOrderType>,
        default_forum_layout: Option<ForumLayoutType>,
        default_tag_setting: Option<ForumTagSetting>,
        default_thread_rate_limit_per_user: Option<u32>,
        default_auto_archive_duration: Option<u32>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Channel> {
        let params = CreateGuildChannel {
            topic,
            parent_id,
            position,
            nsfw,
            bitrate,
            user_limit,
            rate_limit_per_user,
            permission_overwrites,
            available_tags,
            default_reaction_emoji,
            default_sort_order,
            default_forum_layout,
            default_tag_setting,
            default_thread_rate_limit_per_user,
            default_auto_archive_duration,
            reason,
            ..CreateGuildChannel::new(name, kind)
        };
        Ok(self.adopt(self.http()?.create_guild_channel(self.id, &params).await?))
    }

    /// Creates a role in the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_role(
        &self,
        #[builder(into)] name: Option<String>,
        permissions: Option<Permissions>,
        colors: Option<RoleColors>,
        hoist: Option<bool>,
        mentionable: Option<bool>,
        /// Image data URI (needs the `ROLE_ICONS` feature).
        #[builder(into)]
        icon: Option<String>,
        #[builder(into)] unicode_emoji: Option<String>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Role> {
        let params = RoleParams {
            name,
            permissions,
            colors,
            hoist,
            icon: icon.map(Some),
            unicode_emoji: unicode_emoji.map(Some),
            mentionable,
            reason,
        };
        Ok(self.adopt(self.http()?.create_guild_role(self.id, &params).await?))
    }

    /// Creates a custom emoji in the guild. The image is given as a data URI.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_emoji(
        &self,
        #[builder(start_fn, into)] name: String,
        #[builder(start_fn, into)] image: String,
        /// The IDs of the roles that can use the emoji.
        #[builder(default)]
        roles: Vec<Snowflake>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Emoji> {
        Ok(self.adopt(
            self.http()?
                .create_guild_emoji(self.id, &name, &image, &roles, reason.as_deref())
                .await?,
        ))
    }

    /// Fetches a page of the audit log of the guild, with the newest entries first.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn audit_log(
        &self,
        /// The ID of the user who did the actions.
        user_id: Option<Snowflake>,
        action_type: Option<AuditLogAction>,
        before: Option<Snowflake>,
        /// The ID entries must come after. The oldest entries come first if this is given.
        after: Option<Snowflake>,
        /// The maximum number of entries to return, up to 100. The default is 50.
        limit: Option<u8>,
    ) -> Result<AuditLog> {
        let params = GetGuildAuditLog {
            user_id,
            action_type,
            before,
            after,
            limit,
        };
        let log = self.http()?.get_guild_audit_log(self.id, &params).await?;
        Ok(self.adopt(log))
    }

    /// Creates an auto moderation rule in the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_auto_moderation_rule(
        &self,
        #[builder(start_fn, into)] name: String,
        #[builder(start_fn)] trigger_type: AutoModerationTriggerType,
        #[builder(start_fn)] actions: Vec<AutoModerationAction>,
        /// What the rule checks. The default is the messages members send.
        #[builder(default = AutoModerationEventType::MessageSend)]
        event_type: AutoModerationEventType,
        trigger_metadata: Option<AutoModerationTriggerMetadata>,
        /// Whether the rule is enabled. The default is ``true``.
        #[builder(default = true)]
        enabled: bool,
        exempt_roles: Option<Vec<Snowflake>>,
        exempt_channels: Option<Vec<Snowflake>>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<AutoModerationRule> {
        let params = CreateAutoModerationRule {
            name,
            event_type,
            trigger_type,
            trigger_metadata,
            actions,
            enabled: Some(enabled),
            exempt_roles,
            exempt_channels,
            reason,
        };
        let http = self.http()?;
        let rule = http.create_auto_moderation_rule(self.id, &params).await?;
        Ok(self.adopt(rule))
    }

    /// Creates a scheduled event in the guild.
    ///
    /// The event takes place in a voice or stage channel, or at a location. Events at a location
    /// require an end.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_scheduled_event(
        &self,
        #[builder(start_fn, into)] name: String,
        #[builder(start_fn, into)] scheduled_start_time: Timestamp,
        #[builder(into)] scheduled_end_time: Option<Timestamp>,
        #[builder(into)] description: Option<String>,
        channel_id: Option<Snowflake>,
        #[builder(into)] location: Option<String>,
        /// Where the event takes place. This is only required for stage channels.
        entity_type: Option<GuildScheduledEventEntityType>,
        /// The cover image, as a data URI.
        #[builder(into)]
        image: Option<String>,
        recurrence_rule: Option<GuildScheduledEventRecurrenceRule>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<GuildScheduledEvent> {
        let entity_type = entity_type.unwrap_or(if channel_id.is_some() {
            GuildScheduledEventEntityType::Voice
        } else {
            GuildScheduledEventEntityType::External
        });
        let params = CreateGuildScheduledEvent {
            channel_id,
            entity_metadata: location.map(|location| GuildScheduledEventEntityMetadata {
                location: Some(location),
            }),
            name,
            privacy_level: GuildScheduledEventPrivacyLevel::GuildOnly,
            scheduled_start_time,
            scheduled_end_time,
            description,
            entity_type,
            image,
            recurrence_rule,
            reason,
        };
        let http = self.http()?;
        let event = http.create_guild_scheduled_event(self.id, &params).await?;
        Ok(self.adopt(event))
    }

    /// Creates a soundboard sound in the guild. The sound is an MP3 or Ogg file of up to 512 KB and
    /// 5.2 seconds, given as a data URI.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_soundboard_sound(
        &self,
        #[builder(start_fn, into)] name: String,
        #[builder(start_fn, into)] sound: String,
        /// The volume of the sound, from 0 to 1.
        volume: Option<f64>,
        emoji_id: Option<Snowflake>,
        #[builder(into)] emoji_name: Option<String>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<SoundboardSound> {
        let params = CreateSoundboardSound {
            name,
            sound,
            volume,
            emoji_id,
            emoji_name,
            reason,
        };
        let http = self.http()?;
        let sound = http.create_guild_soundboard_sound(self.id, &params).await?;
        Ok(self.adopt(sound))
    }

    /// Bans a user from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn ban(
        &self,
        #[builder(start_fn)] user_id: Snowflake,
        /// The number of seconds of messages to delete from the user, up to 604800 (7 days).
        delete_message_seconds: Option<u32>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        self.http()?
            .create_guild_ban(self.id, user_id, delete_message_seconds, reason.as_deref())
            .await
    }

    /// Bans up to 200 users from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn bulk_ban(
        &self,
        #[builder(start_fn)] user_ids: Vec<Snowflake>,
        /// The number of seconds of messages to delete from the user, up to 604800 (7 days).
        delete_message_seconds: Option<u32>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<BulkBanResponse> {
        self.http()?
            .bulk_guild_ban(
                self.id,
                &user_ids,
                delete_message_seconds,
                reason.as_deref(),
            )
            .await
    }

    /// Unbans a user from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn unban(
        &self,
        #[builder(start_fn)] user_id: Snowflake,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        self.http()?
            .remove_guild_ban(self.id, user_id, reason.as_deref())
            .await
    }

    /// Kicks a member from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn kick(
        &self,
        #[builder(start_fn)] user_id: Snowflake,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        self.http()?
            .remove_guild_member(self.id, user_id, reason.as_deref())
            .await
    }

    /// Fetches a page of up to 1000 bans of the guild, ordered by the ID of the user.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn bans(
        &self,
        limit: Option<u16>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
    ) -> Result<Vec<Ban>> {
        self.http()?
            .get_guild_bans(
                self.id,
                &GetGuildBans {
                    limit,
                    before,
                    after,
                },
            )
            .await
    }

    /// Fetches the number of members that would be removed by a prune.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn prune_count(
        &self,
        days: Option<u8>,
        #[builder(default)] include_roles: Vec<Snowflake>,
    ) -> Result<PruneCount> {
        self.http()?
            .get_guild_prune_count(self.id, days, &include_roles)
            .await
    }

    /// Removes inactive members from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn prune(
        &self,
        #[builder(default = 7)] days: u8,
        /// Whether to return the number of removed members. This is discouraged for large guilds.
        #[builder(default = true)]
        compute_prune_count: bool,
        #[builder(default)] include_roles: Vec<Snowflake>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<PruneCount> {
        let params = BeginGuildPrune {
            days,
            compute_prune_count,
            include_roles,
            reason,
        };
        self.http()?.begin_guild_prune(self.id, &params).await
    }
}
