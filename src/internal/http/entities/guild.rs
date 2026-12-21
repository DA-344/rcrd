//! The methods of guilds.

use std::collections::HashMap;
use std::sync::Arc;

use bon::bon;

use crate::internal::error::Result;
use crate::internal::http::entities::SetGuild;
use crate::internal::http::{
    BeginGuildPrune, CreateAutoModerationRule, CreateGuildChannel, CreateGuildScheduledEvent,
    CreateSoundboardSound, GetGuildAuditLog, GetGuildBans, ModifyCurrentMember, ModifyGuild,
    OverwriteRequest, RoleParams,
};
use crate::internal::models::{
    AuditLog, AuditLogAction, AutoModerationAction, AutoModerationEventType, AutoModerationRule,
    AutoModerationTriggerMetadata, AutoModerationTriggerType, Ban, BulkBanResponse, Channel,
    ChannelType, DefaultMessageNotificationLevel, Emoji, ExplicitContentFilterLevel, Guild,
    GuildPreview, GuildScheduledEvent, GuildScheduledEventEntityMetadata,
    GuildScheduledEventEntityType, GuildScheduledEventPrivacyLevel,
    GuildScheduledEventRecurrenceRule, Integration, Invite, Member, Permissions, PruneCount, Role,
    RoleColors, Snowflake, SoundboardSound, Sticker, SystemChannelFlags, ThreadList, Timestamp,
    VerificationLevel, VoiceRegion, VoiceState, Webhook,
};

impl Guild {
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
        #[builder(into)] description: Option<String>,
        verification_level: Option<VerificationLevel>,
        default_message_notifications: Option<DefaultMessageNotificationLevel>,
        explicit_content_filter: Option<ExplicitContentFilterLevel>,
        afk_channel_id: Option<Snowflake>,
        /// The number of seconds after which inactive members are moved to the AFK channel.
        afk_timeout: Option<u32>,
        #[builder(into)] icon: Option<String>,
        #[builder(into)] banner: Option<String>,
        #[builder(into)] splash: Option<String>,
        system_channel_id: Option<Snowflake>,
        system_channel_flags: Option<SystemChannelFlags>,
        rules_channel_id: Option<Snowflake>,
        public_updates_channel_id: Option<Snowflake>,
        safety_alerts_channel_id: Option<Snowflake>,
        #[builder(into)] preferred_locale: Option<String>,
        features: Option<Vec<String>>,
        premium_progress_bar_enabled: Option<bool>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Guild> {
        let params = ModifyGuild {
            name,
            description: description.map(Some),
            verification_level: verification_level.map(Some),
            default_message_notifications: default_message_notifications.map(Some),
            explicit_content_filter: explicit_content_filter.map(Some),
            afk_channel_id: afk_channel_id.map(Some),
            afk_timeout,
            icon: icon.map(Some),
            banner: banner.map(Some),
            splash: splash.map(Some),
            system_channel_id: system_channel_id.map(Some),
            system_channel_flags,
            rules_channel_id: rules_channel_id.map(Some),
            public_updates_channel_id: public_updates_channel_id.map(Some),
            safety_alerts_channel_id: safety_alerts_channel_id.map(Some),
            preferred_locale: preferred_locale.map(Some),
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
        #[builder(into)] nick: Option<String>,
        #[builder(into)] avatar: Option<String>,
        #[builder(into)] banner: Option<String>,
        #[builder(into)] bio: Option<String>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Member> {
        let params = ModifyCurrentMember {
            nick: nick.map(Some),
            avatar: avatar.map(Some),
            banner: banner.map(Some),
            bio: bio.map(Some),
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
