//! The methods of channels.

use bon::bon;
use serde_json::Value;

use super::message::new_message;
use crate::internal::error::{Error, Result};
use crate::internal::http::{
    CreateChannelInvite, CreateStageInstance, CreateWebhook, FileUpload, GetChannelMessages,
    ModifyChannel, OverwriteRequest, SearchThreads, StartForumThread, StartThread,
};
use crate::internal::models::{
    AllowedMentions, Channel, ChannelData, ChannelFlags, ChannelPins, ChannelType, DefaultReaction,
    Embed, ForumLayoutType, ForumTag, ForumTagSetting, Invite, InviteTargetType, Message,
    MessageFlags, MessageReference, OverwriteType, Permissions, Snowflake, SortOrderType,
    StageInstance, StagePrivacyLevel, ThreadList, ThreadMember, ThreadSearch, VideoQualityMode,
    Webhook,
};

impl ChannelData {
    /// Adds a user to the group direct message with their access token.
    pub async fn add_recipient(
        &self,
        user_id: Snowflake,
        access_token: &str,
        nick: Option<&str>,
    ) -> Result<()> {
        self.http()?
            .add_group_dm_recipient(self.id, user_id, access_token, nick)
            .await
    }

    /// Removes a user from the group direct message.
    pub async fn remove_recipient(&self, user_id: Snowflake) -> Result<()> {
        self.http()?
            .remove_group_dm_recipient(self.id, user_id)
            .await
    }

    /// Creates a post in the forum or media channel.
    pub async fn create_post(&self, params: &StartForumThread) -> Result<Channel> {
        if !matches!(self.kind, ChannelType::GuildForum | ChannelType::GuildMedia) {
            return Err(Error::Other(
                "posts require a forum or media channel".into(),
            ));
        }
        let mut thread = self.http()?.start_thread_in_forum(self.id, params).await?;
        let data = thread.data_mut();
        data.guild_id = data.guild_id.or(self.guild_id);
        if let Some(message) = &mut data.message {
            message.guild_id = message.guild_id.or(data.guild_id);
        }
        Ok(thread)
    }

    /// Fetches a message from the channel.
    pub async fn fetch_message(&self, message_id: Snowflake) -> Result<Message> {
        self.http()?.get_channel_message(self.id, message_id).await
    }

    /// Shows a typing indicator in the channel for 10 seconds, or until a message is sent.
    pub async fn typing(&self) -> Result<()> {
        self.http()?.trigger_typing_indicator(self.id).await
    }

    /// Fetches the webhooks of the channel.
    pub async fn webhooks(&self) -> Result<Vec<Webhook>> {
        self.http()?.get_channel_webhooks(self.id).await
    }

    /// Fetches the active invites of the channel.
    pub async fn invites(&self) -> Result<Vec<Invite>> {
        self.http()?.get_channel_invites(self.id).await
    }

    /// Fetches the permissions of a role in the channel, including the channel's overwrites.
    pub async fn role_permissions(&self, role_id: Snowflake) -> Result<Permissions> {
        self.http()?
            .get_channel_role_permissions(self.id, role_id)
            .await
    }

    /// Fetches a member of the thread.
    pub async fn fetch_thread_member(&self, user_id: Snowflake) -> Result<ThreadMember> {
        self.http()?.get_thread_member(self.id, user_id, true).await
    }

    /// Fetches the archived public threads of the channel, starting with the last archived one.
    /// ``before`` is the ISO 8601 timestamp the threads must have been archived before.
    pub async fn public_archived_threads(
        &self,
        before: Option<&str>,
        limit: Option<u32>,
    ) -> Result<ThreadList> {
        self.http()?
            .list_public_archived_threads(self.id, before, limit)
            .await
    }

    /// Fetches the archived private threads of the channel, starting with the last archived one.
    /// ``before`` is the ISO 8601 timestamp the threads must have been archived before.
    pub async fn private_archived_threads(
        &self,
        before: Option<&str>,
        limit: Option<u32>,
    ) -> Result<ThreadList> {
        self.http()?
            .list_private_archived_threads(self.id, before, limit)
            .await
    }

    /// Fetches the archived private threads of the channel that the client has joined, with the
    /// highest IDs first.
    pub async fn joined_private_archived_threads(
        &self,
        before: Option<Snowflake>,
        limit: Option<u32>,
    ) -> Result<ThreadList> {
        self.http()?
            .list_joined_private_archived_threads(self.id, before, limit)
            .await
    }

    /// Searches the threads of the channel.
    pub async fn search_threads(&self, params: &SearchThreads) -> Result<ThreadSearch> {
        self.http()?.search_threads(self.id, params).await
    }

    /// Fetches the stage of the stage channel.
    pub async fn stage_instance(&self) -> Result<StageInstance> {
        self.http()?.get_stage_instance(self.id).await
    }

    /// Fetches the permissions of a member in the channel, including the channel's overwrites.
    pub async fn permissions_for(&self, user_id: Snowflake) -> Result<Permissions> {
        self.http()?
            .get_channel_member_permissions(self.id, user_id, None)
            .await
    }

    /// Sets the status of the voice channel, or removes it if it is ``None``.
    pub async fn set_voice_status(&self, status: Option<&str>) -> Result<()> {
        self.http()?
            .set_voice_channel_status(self.id, status, None)
            .await
    }

    /// Fetches the channel again.
    pub async fn refresh(&self) -> Result<Channel> {
        self.http()?.get_channel(self.id).await
    }

    /// Joins the thread.
    pub async fn join_thread(&self) -> Result<()> {
        self.http()?.join_thread(self.id).await
    }

    /// Leaves the thread.
    pub async fn leave_thread(&self) -> Result<()> {
        self.http()?.leave_thread(self.id).await
    }

    /// Adds a user to the thread.
    pub async fn add_thread_member(&self, user_id: Snowflake) -> Result<()> {
        self.http()?.add_thread_member(self.id, user_id).await
    }

    /// Removes a user from the thread.
    pub async fn remove_thread_member(&self, user_id: Snowflake) -> Result<()> {
        self.http()?.remove_thread_member(self.id, user_id).await
    }

    /// Fetches the members of the thread.
    pub async fn thread_members(&self) -> Result<Vec<ThreadMember>> {
        self.http()?
            .list_thread_members(self.id, false, None, None)
            .await
    }
}

#[bon]
impl ChannelData {
    /// Sends a message. An empty `content` is omitted, so
    /// `channel.send("").embeds(vec![embed])` sends only an embed.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn send(
        &self,
        #[builder(start_fn, into)] content: String,
        #[builder(default)] embeds: Vec<Embed>,
        #[builder(default)] files: Vec<FileUpload>,
        #[builder(default)] components: Vec<crate::internal::models::Component>,
        #[builder(default)] sticker_ids: Vec<Snowflake>,
        allowed_mentions: Option<AllowedMentions>,
        /// The ID of the message to reply to.
        reply_to: Option<Snowflake>,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
        /// The poll to send with the message, as JSON.
        poll: Option<Value>,
    ) -> Result<Message> {
        let reference = reply_to.map(MessageReference::reply);
        let params = new_message(
            content,
            embeds,
            files,
            components,
            sticker_ids,
            allowed_mentions,
            reference,
            flags,
            tts,
            poll,
        );
        self.http()?.create_message(self.id, &params).await
    }

    /// Fetches the message history of the channel, from newest to oldest. Up to 100 messages can be
    /// fetched at once.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn history(
        &self,
        limit: Option<u8>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        around: Option<Snowflake>,
    ) -> Result<Vec<Message>> {
        self.http()?
            .get_channel_messages(
                self.id,
                &GetChannelMessages {
                    around,
                    before,
                    after,
                    limit,
                },
            )
            .await
    }

    /// Edits the channel.
    ///
    /// Only the given parameters are changed. To remove a value, use ``Http::modify_channel`` with
    /// ``Some(None)``.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        #[builder(into)] topic: Option<Option<String>>,
        position: Option<Option<i64>>,
        nsfw: Option<Option<bool>>,
        rate_limit_per_user: Option<Option<u32>>,
        bitrate: Option<Option<u32>>,
        user_limit: Option<Option<u32>>,
        parent_id: Option<Option<Snowflake>>,
        #[builder(into)] rtc_region: Option<Option<String>>,
        video_quality_mode: Option<Option<VideoQualityMode>>,
        permission_overwrites: Option<Option<Vec<OverwriteRequest>>>,
        flags: Option<ChannelFlags>,
        /// The type of the channel.
        kind: Option<ChannelType>,
        archived: Option<bool>,
        locked: Option<bool>,
        invitable: Option<bool>,
        auto_archive_duration: Option<u32>,
        applied_tags: Option<Vec<Snowflake>>,
        available_tags: Option<Vec<ForumTag>>,
        default_reaction_emoji: Option<Option<DefaultReaction>>,
        default_sort_order: Option<Option<SortOrderType>>,
        default_forum_layout: Option<ForumLayoutType>,
        default_tag_setting: Option<ForumTagSetting>,
        default_thread_rate_limit_per_user: Option<u32>,
        default_auto_archive_duration: Option<Option<u32>>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Channel> {
        let params = ModifyChannel {
            name,
            kind,
            position,
            topic,
            nsfw,
            rate_limit_per_user,
            bitrate,
            user_limit,
            permission_overwrites,
            parent_id,
            rtc_region,
            video_quality_mode,
            flags,
            archived,
            locked,
            invitable,
            auto_archive_duration,
            applied_tags,
            available_tags,
            default_reaction_emoji,
            default_sort_order,
            default_forum_layout,
            default_tag_setting,
            default_thread_rate_limit_per_user,
            default_auto_archive_duration,
            reason,
            ..Default::default()
        };
        self.http()?.modify_channel(self.id, &params).await
    }

    /// Starts a stage in the stage channel.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_stage_instance(
        &self,
        #[builder(start_fn, into)] topic: String,
        privacy_level: Option<StagePrivacyLevel>,
        /// Whether to notify everyone in the guild.
        send_start_notification: Option<bool>,
        guild_scheduled_event_id: Option<Snowflake>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<StageInstance> {
        let params = CreateStageInstance {
            channel_id: self.id,
            topic,
            privacy_level,
            send_start_notification,
            guild_scheduled_event_id,
            reason,
        };
        self.http()?.create_stage_instance(&params).await
    }

    /// Deletes the channel, or closes it if it is a direct message.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<Channel> {
        self.http()?
            .delete_channel(self.id, reason.as_deref())
            .await
    }

    /// Fetches the pinned messages of the channel. ``before`` is an ISO 8601 timestamp, and up to
    /// 50 messages can be fetched at once.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn pins(
        &self,
        #[builder(into)] before: Option<String>,
        limit: Option<u8>,
    ) -> Result<ChannelPins> {
        self.http()?
            .get_channel_pins(self.id, before.as_deref(), limit)
            .await
    }

    /// Deletes between 2 and 100 messages at once. None of them can be older than two weeks.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete_messages(
        &self,
        #[builder(start_fn)] message_ids: Vec<Snowflake>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        self.http()?
            .bulk_delete_messages(self.id, &message_ids, reason.as_deref())
            .await
    }

    /// Creates a webhook in the channel.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_webhook(
        &self,
        #[builder(start_fn, into)] name: String,
        /// The avatar of the webhook, as a data URI.
        #[builder(into)]
        avatar: Option<String>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Webhook> {
        self.http()?
            .create_webhook(
                self.id,
                &CreateWebhook {
                    name,
                    avatar,
                    reason,
                },
            )
            .await
    }

    /// Creates an invite to the channel.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_invite(
        &self,
        /// The number of seconds the invite is valid for. A value of 0 means it never expires.
        max_age: Option<u32>,
        /// The maximum number of times the invite can be used. A value of 0 means it is unlimited.
        max_uses: Option<u32>,
        temporary: Option<bool>,
        unique: Option<bool>,
        target_type: Option<InviteTargetType>,
        target_user_id: Option<Snowflake>,
        target_application_id: Option<Snowflake>,
        /// The IDs of the users who can accept the invite.
        target_user_ids: Option<Vec<Snowflake>>,
        /// The IDs of the roles given to users who accept the invite.
        role_ids: Option<Vec<Snowflake>>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Invite> {
        let params = CreateChannelInvite {
            max_age,
            max_uses,
            temporary,
            unique,
            target_type,
            target_user_id,
            target_application_id,
            target_user_ids,
            role_ids,
            reason,
        };
        self.http()?.create_channel_invite(self.id, &params).await
    }

    /// Sets the permission overwrite of a role or member in the channel.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn set_permissions(
        &self,
        #[builder(start_fn)] target: Snowflake,
        #[builder(start_fn)] kind: OverwriteType,
        #[builder(default = Permissions::empty())] allow: Permissions,
        #[builder(default = Permissions::empty())] deny: Permissions,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        self.http()?
            .edit_channel_permissions(self.id, target, kind, allow, deny, reason.as_deref())
            .await
    }

    /// Deletes the permission overwrite of a role or member in the channel.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete_permissions(
        &self,
        #[builder(start_fn)] target: Snowflake,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        self.http()?
            .delete_channel_permission(self.id, target, reason.as_deref())
            .await
    }

    /// Creates a thread in the channel without a starter message. The thread is private unless
    /// ``kind`` is set.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_thread(
        &self,
        #[builder(start_fn, into)] name: String,
        /// The type of the channel.
        kind: Option<ChannelType>,
        auto_archive_duration: Option<u32>,
        invitable: Option<bool>,
        rate_limit_per_user: Option<u32>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Channel> {
        let params = StartThread {
            kind,
            auto_archive_duration,
            invitable,
            rate_limit_per_user: rate_limit_per_user.map(Some),
            reason,
            ..StartThread::new(name)
        };
        self.http()?
            .start_thread_without_message(self.id, &params)
            .await
    }

    /// Follows the announcement channel, so that its messages are sent to another channel.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn follow(
        &self,
        #[builder(start_fn)] target_channel_id: Snowflake,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        if self.kind != ChannelType::GuildAnnouncement {
            return Err(Error::Other(
                "only announcement channels can be followed".into(),
            ));
        }
        self.http()?
            .follow_announcement_channel(self.id, target_channel_id, reason.as_deref())
            .await
            .map(drop)
    }
}
