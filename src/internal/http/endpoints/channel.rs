//! Channels Resource endpoints (channels, overwrites, invites, threads).

use serde::Serialize;

use super::{OverwriteRequest, is_none};
use crate::internal::error::Result;
use crate::internal::http::{FileUpload, Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{
    AllowedMentions, AttachmentRequest, Channel, ChannelFlags, ChannelType, DefaultReaction, Embed,
    FollowedChannel, ForumLayoutType, ForumTag, ForumTagSetting, Invite, InviteTargetType,
    MessageFlags, OverwriteType, Permissions, PermissionsResponse, Snowflake, SortOrderType,
    ThreadList, ThreadMember, ThreadSearch, VideoQualityMode,
};

/// The parameters used to edit a channel. Which parameters can be used depends on the type of
/// the channel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyChannel {
    /// The name.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The icon of the group, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub icon: Option<String>,
    /// The new type of the channel. Only text and announcement channels can be converted into
    /// each other.
    #[serde(rename = "type", skip_serializing_if = "is_none")]
    pub kind: Option<ChannelType>,
    /// The position in the list.
    #[serde(skip_serializing_if = "is_none")]
    pub position: Option<Option<i64>>,
    /// The description shown in the channel header.
    #[serde(skip_serializing_if = "is_none")]
    pub topic: Option<Option<String>>,
    /// Whether Discord marks this channel as age-restricted.
    #[serde(skip_serializing_if = "is_none")]
    pub nsfw: Option<Option<bool>>,
    /// The time between messages for each user, in seconds.
    #[serde(skip_serializing_if = "is_none")]
    pub rate_limit_per_user: Option<Option<u32>>,
    /// The audio bitrate in bits per second.
    #[serde(skip_serializing_if = "is_none")]
    pub bitrate: Option<Option<u32>>,
    /// The maximum number of users allowed in the voice channel.
    #[serde(skip_serializing_if = "is_none")]
    pub user_limit: Option<Option<u32>>,
    /// The channel-specific permissions for members and roles.
    #[serde(skip_serializing_if = "is_none")]
    pub permission_overwrites: Option<Option<Vec<OverwriteRequest>>>,
    /// The ID of the parent channel or category.
    #[serde(skip_serializing_if = "is_none")]
    pub parent_id: Option<Option<Snowflake>>,
    /// The voice region override. A missing value leaves region selection automatic.
    #[serde(skip_serializing_if = "is_none")]
    pub rtc_region: Option<Option<String>>,
    /// The video quality setting for this voice channel.
    #[serde(skip_serializing_if = "is_none")]
    pub video_quality_mode: Option<Option<VideoQualityMode>>,
    /// The default time before inactive threads archive, in minutes.
    #[serde(skip_serializing_if = "is_none")]
    pub default_auto_archive_duration: Option<Option<u32>>,
    /// The flags to set.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<ChannelFlags>,
    /// The tags that can be applied to posts in this channel.
    #[serde(skip_serializing_if = "is_none")]
    pub available_tags: Option<Vec<ForumTag>>,
    /// The emoji shown as the default reaction of posts.
    #[serde(skip_serializing_if = "is_none")]
    pub default_reaction_emoji: Option<Option<DefaultReaction>>,
    /// The default slow mode of new threads, in seconds.
    #[serde(skip_serializing_if = "is_none")]
    pub default_thread_rate_limit_per_user: Option<u32>,
    /// The default order of posts.
    #[serde(skip_serializing_if = "is_none")]
    pub default_sort_order: Option<Option<SortOrderType>>,
    /// The default layout of posts.
    #[serde(skip_serializing_if = "is_none")]
    pub default_forum_layout: Option<ForumLayoutType>,
    /// Which posts are shown when tags are selected.
    #[serde(skip_serializing_if = "is_none")]
    pub default_tag_setting: Option<ForumTagSetting>,
    /// Whether the thread is archived.
    #[serde(skip_serializing_if = "is_none")]
    pub archived: Option<bool>,
    /// The number of minutes of inactivity before the thread is archived.
    #[serde(skip_serializing_if = "is_none")]
    pub auto_archive_duration: Option<u32>,
    /// Whether to lock the thread so that only a moderator can reopen it.
    #[serde(skip_serializing_if = "is_none")]
    pub locked: Option<bool>,
    /// Whether users other than the creator can invite members to a private thread.
    #[serde(skip_serializing_if = "is_none")]
    pub invitable: Option<bool>,
    /// The IDs of forum tags applied to this post.
    #[serde(skip_serializing_if = "is_none")]
    pub applied_tags: Option<Vec<Snowflake>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to search the threads of a channel.
#[derive(Debug, Clone, Default)]
pub struct SearchThreads {
    /// The text to search for in the names.
    pub name: Option<String>,
    /// The IDs of the tags the threads must have.
    pub tags: Vec<Snowflake>,
    /// Whether the threads must have every tag, ``match_all``, or only one, ``match_some``.
    pub tag_setting: Option<String>,
    /// Whether the threads are archived.
    pub archived: Option<bool>,
    /// Only return threads whose ID comes after this one.
    pub min_id: Option<Snowflake>,
    /// Only return threads whose ID comes before this one.
    pub max_id: Option<Snowflake>,
    /// What the threads are sorted by: ``relevance``, ``creation_time``, ``last_message_time`` or
    /// ``archive_time``.
    pub sort_by: Option<String>,
    /// The order of the threads, ``asc`` or ``desc``.
    pub sort_order: Option<String>,
    /// The number of threads to return, up to 25.
    pub limit: Option<u8>,
    /// The number of threads to skip, up to 9975.
    pub offset: Option<u16>,
}

/// The parameters used to create an invite.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreateChannelInvite {
    /// The number of seconds the invite is valid for. A value of 0 means it never expires.
    #[serde(skip_serializing_if = "is_none")]
    pub max_age: Option<u32>,
    /// The maximum number of times the invite can be used. A value of 0 means it is unlimited.
    #[serde(skip_serializing_if = "is_none")]
    pub max_uses: Option<u32>,
    /// Whether membership granted by the invite is temporary.
    #[serde(skip_serializing_if = "is_none")]
    pub temporary: Option<bool>,
    /// Whether Discord should create a new invite instead of reusing one.
    #[serde(skip_serializing_if = "is_none")]
    pub unique: Option<bool>,
    /// The kind of activity or application targeted by the invite.
    #[serde(skip_serializing_if = "is_none")]
    pub target_type: Option<InviteTargetType>,
    /// The ID of the target user.
    #[serde(skip_serializing_if = "is_none")]
    pub target_user_id: Option<Snowflake>,
    /// The ID of the target application.
    #[serde(skip_serializing_if = "is_none")]
    pub target_application_id: Option<Snowflake>,
    /// The IDs of the users who can accept the invite.
    #[serde(skip_serializing_if = "is_none")]
    pub target_user_ids: Option<Vec<Snowflake>>,
    /// The IDs of the roles given to users who accept the invite.
    #[serde(skip_serializing_if = "is_none")]
    pub role_ids: Option<Vec<Snowflake>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to create a thread.
#[derive(Debug, Clone, Serialize)]
pub struct StartThread {
    /// The name.
    pub name: String,
    /// The number of minutes of inactivity after which the thread is archived, which is 60,
    /// 1440, 4320 or 10080.
    #[serde(skip_serializing_if = "is_none")]
    pub auto_archive_duration: Option<u32>,
    /// The type of the thread. This is only used if the thread is not created from a message.
    #[serde(rename = "type", skip_serializing_if = "is_none")]
    pub kind: Option<ChannelType>,
    /// Whether users other than the creator can invite members to a private thread.
    #[serde(skip_serializing_if = "is_none")]
    pub invitable: Option<bool>,
    /// The time between messages for each user, in seconds.
    #[serde(skip_serializing_if = "is_none")]
    pub rate_limit_per_user: Option<Option<u32>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

impl StartThread {
    /// Creates the parameters for a thread with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            auto_archive_duration: None,
            kind: None,
            invitable: None,
            rate_limit_per_user: None,
            reason: None,
        }
    }
}

/// The first message of a post.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ForumThreadMessage {
    /// The content of the message.
    #[serde(skip_serializing_if = "is_none")]
    pub content: Option<String>,
    /// The embeds to send with the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub embeds: Vec<Embed>,
    /// The mentions that are allowed to notify users.
    #[serde(skip_serializing_if = "is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    /// The components to send with the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<crate::internal::models::Component>,
    /// The IDs of the stickers to send.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sticker_ids: Vec<Snowflake>,
    /// The attachments of the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentRequest>,
    /// The flags to set.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<MessageFlags>,
}

/// The parameters used to create a post in a forum or media channel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StartForumThread {
    /// The name.
    pub name: String,
    /// The number of minutes of inactivity before the thread is archived.
    #[serde(skip_serializing_if = "is_none")]
    pub auto_archive_duration: Option<u32>,
    /// The time between messages for each user, in seconds.
    #[serde(skip_serializing_if = "is_none")]
    pub rate_limit_per_user: Option<Option<u32>>,
    /// The first message of the post.
    pub message: ForumThreadMessage,
    /// The IDs of forum tags applied to this post.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub applied_tags: Vec<Snowflake>,
    /// The files to upload.
    #[serde(skip)]
    pub files: Vec<FileUpload>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

impl Http {
    /// Fetches a channel.
    ///
    /// `GET /channels/{channel.id}`
    pub async fn get_channel(&self, channel_id: Snowflake) -> Result<Channel> {
        self.request(Request::get(format!("/channels/{channel_id}")))
            .await
    }

    /// Edits a channel.
    ///
    /// `PATCH /channels/{channel.id}`
    pub async fn modify_channel(
        &self,
        channel_id: Snowflake,
        params: &ModifyChannel,
    ) -> Result<Channel> {
        let request = Request::patch(format!("/channels/{channel_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Deletes a channel, or closes a direct message.
    ///
    /// `DELETE /channels/{channel.id}`: deletes a guild channel/thread or
    /// closes a DM. Returns the deleted channel.
    pub async fn delete_channel(
        &self,
        channel_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<Channel> {
        self.request(Request::delete(format!("/channels/{channel_id}")).reason(reason))
            .await
    }

    /// Sets the permission overwrite of a role or member.
    ///
    /// `PUT /channels/{channel.id}/permissions/{overwrite.id}` (`MANAGE_ROLES`).
    pub async fn edit_channel_permissions(
        &self,
        channel_id: Snowflake,
        overwrite_id: Snowflake,
        kind: OverwriteType,
        allow: Permissions,
        deny: Permissions,
        reason: Option<&str>,
    ) -> Result<()> {
        let body = json_map!({ "type": kind, "allow": allow, "deny": deny });
        let request = Request::put(format!("/channels/{channel_id}/permissions/{overwrite_id}"))
            .json(&body)?
            .reason(reason);
        self.request(request).await
    }

    /// Deletes the permission overwrite of a role or member.
    ///
    /// `DELETE /channels/{channel.id}/permissions/{overwrite.id}`
    pub async fn delete_channel_permission(
        &self,
        channel_id: Snowflake,
        overwrite_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!("/channels/{channel_id}/permissions/{overwrite_id}"))
            .reason(reason);
        self.request(request).await
    }

    /// Fetches the permissions of a member in a channel.
    ///
    /// `GET /channels/{channel.id}/permissions/member/{user.id}`: computed
    /// permissions in the channel. `implicit` defaults to `true` on Discord.
    pub async fn get_channel_member_permissions(
        &self,
        channel_id: Snowflake,
        user_id: Snowflake,
        implicit: Option<bool>,
    ) -> Result<Permissions> {
        let request = Request::get(format!(
            "/channels/{channel_id}/permissions/member/{user_id}"
        ))
        .query_opt("implicit", implicit);
        let response: PermissionsResponse = self.request(request).await?;
        Ok(response.permissions)
    }

    /// Fetches the invites of a channel.
    ///
    /// `GET /channels/{channel.id}/invites`
    pub async fn get_channel_invites(&self, channel_id: Snowflake) -> Result<Vec<Invite>> {
        self.request(Request::get(format!("/channels/{channel_id}/invites")))
            .await
    }

    /// Creates an invite to a channel.
    ///
    /// `POST /channels/{channel.id}/invites`
    pub async fn create_channel_invite(
        &self,
        channel_id: Snowflake,
        params: &CreateChannelInvite,
    ) -> Result<Invite> {
        let request = Request::post(format!("/channels/{channel_id}/invites"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Follows an announcement channel, so that its messages are sent to another channel.
    ///
    /// `POST /channels/{channel.id}/followers`: follow an announcement channel
    /// into `webhook_channel_id`.
    pub async fn follow_announcement_channel(
        &self,
        channel_id: Snowflake,
        webhook_channel_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<FollowedChannel> {
        let body = json_map!({ "webhook_channel_id": webhook_channel_id });
        let request = Request::post(format!("/channels/{channel_id}/followers"))
            .json(&body)?
            .reason(reason);
        self.request(request).await
    }

    /// Shows a typing indicator in a channel.
    ///
    /// `POST /channels/{channel.id}/typing` (lasts 10 seconds).
    pub async fn trigger_typing_indicator(&self, channel_id: Snowflake) -> Result<()> {
        self.request(Request::post(format!("/channels/{channel_id}/typing")).retry(true))
            .await
    }

    /// Sets the status of a voice channel.
    ///
    /// `PUT /channels/{channel.id}/voice-status` (up to 500 characters;
    /// `None` clears it).
    pub async fn set_voice_channel_status(
        &self,
        channel_id: Snowflake,
        status: Option<&str>,
        reason: Option<&str>,
    ) -> Result<()> {
        let body = json_map!({ "status": status });
        let request = Request::put(format!("/channels/{channel_id}/voice-status"))
            .json(&body)?
            .reason(reason);
        self.request(request).await
    }

    /// Creates a thread from a message.
    ///
    /// `POST /channels/{channel.id}/messages/{message.id}/threads`
    pub async fn start_thread_from_message(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        params: &StartThread,
    ) -> Result<Channel> {
        let request = Request::post(format!(
            "/channels/{channel_id}/messages/{message_id}/threads"
        ))
        .json(params)?
        .reason(params.reason.clone());
        self.request(request).await
    }

    /// Creates a thread without a starter message.
    ///
    /// `POST /channels/{channel.id}/threads`
    pub async fn start_thread_without_message(
        &self,
        channel_id: Snowflake,
        params: &StartThread,
    ) -> Result<Channel> {
        let request = Request::post(format!("/channels/{channel_id}/threads"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Creates a post in a forum or media channel.
    ///
    /// `POST /channels/{channel.id}/threads` on a forum/media channel: creates
    /// the thread and its first message. The returned channel has `message`
    /// set.
    pub async fn start_thread_in_forum(
        &self,
        channel_id: Snowflake,
        params: &StartForumThread,
    ) -> Result<Channel> {
        let data = self
            .build_component_data(&params.message.components)
            .await?;
        let mut params = params.clone();
        params.message.attachments =
            super::message::attachments_for(&params.message.attachments, &params.files);
        let files = std::mem::take(&mut params.files);
        let request = Request::post(format!("/channels/{channel_id}/threads"))
            .json_with_files(&params, files)?
            .reason(params.reason);
        let thread: Channel = self.request(request).await?;
        if let Some(message) = &thread.message {
            self.store_component_data(data, message.id).await;
        }
        Ok(thread)
    }

    /// Joins a thread.
    ///
    /// `PUT /channels/{channel.id}/thread-members/@me`
    pub async fn join_thread(&self, thread_id: Snowflake) -> Result<()> {
        self.request(Request::put(format!(
            "/channels/{thread_id}/thread-members/@me"
        )))
        .await
    }

    /// Adds a user to a thread.
    ///
    /// `PUT /channels/{channel.id}/thread-members/{user.id}`
    pub async fn add_thread_member(&self, thread_id: Snowflake, user_id: Snowflake) -> Result<()> {
        self.request(Request::put(format!(
            "/channels/{thread_id}/thread-members/{user_id}"
        )))
        .await
    }

    /// Leaves a thread.
    ///
    /// `DELETE /channels/{channel.id}/thread-members/@me`
    pub async fn leave_thread(&self, thread_id: Snowflake) -> Result<()> {
        self.request(Request::delete(format!(
            "/channels/{thread_id}/thread-members/@me"
        )))
        .await
    }

    /// Removes a user from a thread.
    ///
    /// `DELETE /channels/{channel.id}/thread-members/{user.id}`
    pub async fn remove_thread_member(
        &self,
        thread_id: Snowflake,
        user_id: Snowflake,
    ) -> Result<()> {
        self.request(Request::delete(format!(
            "/channels/{thread_id}/thread-members/{user_id}"
        )))
        .await
    }

    /// Fetches a member of a thread.
    ///
    /// `GET /channels/{channel.id}/thread-members/{user.id}`
    pub async fn get_thread_member(
        &self,
        thread_id: Snowflake,
        user_id: Snowflake,
        with_member: bool,
    ) -> Result<ThreadMember> {
        let request = Request::get(format!("/channels/{thread_id}/thread-members/{user_id}"))
            .query_opt("with_member", with_member.then_some(true));
        self.request(request).await
    }

    /// Fetches the members of a thread.
    ///
    /// `GET /channels/{channel.id}/thread-members` (paginated when
    /// `with_member`; `limit` 1-100).
    pub async fn list_thread_members(
        &self,
        thread_id: Snowflake,
        with_member: bool,
        after: Option<Snowflake>,
        limit: Option<u8>,
    ) -> Result<Vec<ThreadMember>> {
        let request = Request::get(format!("/channels/{thread_id}/thread-members"))
            .query_opt("with_member", with_member.then_some(true))
            .query_opt("after", after)
            .query_opt("limit", limit);
        self.request(request).await
    }

    /// Fetches the archived public threads of a channel.
    ///
    /// `GET /channels/{channel.id}/threads/archived/public`; `before` is an
    /// ISO8601 timestamp.
    pub async fn list_public_archived_threads(
        &self,
        channel_id: Snowflake,
        before: Option<&str>,
        limit: Option<u32>,
    ) -> Result<ThreadList> {
        let request = Request::get(format!("/channels/{channel_id}/threads/archived/public"))
            .query_opt("before", before)
            .query_opt("limit", limit);
        self.request(request).await
    }

    /// Fetches the archived private threads of a channel.
    ///
    /// `GET /channels/{channel.id}/threads/archived/private`
    pub async fn list_private_archived_threads(
        &self,
        channel_id: Snowflake,
        before: Option<&str>,
        limit: Option<u32>,
    ) -> Result<ThreadList> {
        let request = Request::get(format!("/channels/{channel_id}/threads/archived/private"))
            .query_opt("before", before)
            .query_opt("limit", limit);
        self.request(request).await
    }

    /// Searches the threads of a channel.
    ///
    /// `GET /channels/{channel.id}/threads/search`
    pub async fn search_threads(
        &self,
        channel_id: Snowflake,
        params: &SearchThreads,
    ) -> Result<ThreadSearch> {
        let mut request = Request::get(format!("/channels/{channel_id}/threads/search"))
            .query_opt("name", params.name.as_deref())
            .query_opt("tag_setting", params.tag_setting.as_deref())
            .query_opt("archived", params.archived)
            .query_opt("min_id", params.min_id)
            .query_opt("max_id", params.max_id)
            .query_opt("sort_by", params.sort_by.as_deref())
            .query_opt("sort_order", params.sort_order.as_deref())
            .query_opt("limit", params.limit)
            .query_opt("offset", params.offset);
        for tag in &params.tags {
            request = request.query("tag", tag);
        }
        self.search(request).await
    }

    /// Fetches the permissions of a role in a channel, including the channel's overwrites.
    ///
    /// `GET /channels/{channel.id}/permissions/role/{role.id}`
    pub async fn get_channel_role_permissions(
        &self,
        channel_id: Snowflake,
        role_id: Snowflake,
    ) -> Result<Permissions> {
        let path = format!("/channels/{channel_id}/permissions/role/{role_id}");
        let response: PermissionsResponse = self.request(Request::get(path)).await?;
        Ok(response.permissions)
    }

    /// Fetches the archived private threads of a channel that the client has joined.
    ///
    /// `GET /channels/{channel.id}/users/@me/threads/archived/private`
    pub async fn list_joined_private_archived_threads(
        &self,
        channel_id: Snowflake,
        before: Option<Snowflake>,
        limit: Option<u32>,
    ) -> Result<ThreadList> {
        let request = Request::get(format!(
            "/channels/{channel_id}/users/@me/threads/archived/private"
        ))
        .query_opt("before", before)
        .query_opt("limit", limit);
        self.request(request).await
    }

    /// Adds a user to a group direct message with their access token, which needs the scope ``gdm.join``.
    ///
    /// `PUT /channels/{channel.id}/recipients/{user.id}`
    pub async fn add_group_dm_recipient(
        &self,
        channel_id: Snowflake,
        user_id: Snowflake,
        access_token: &str,
        nick: Option<&str>,
    ) -> Result<()> {
        let mut body = json_map!({ "access_token": access_token });
        if let Some(nick) = nick {
            body.insert("nick".into(), nick.into());
        } // The response can be the channel.
        let request =
            Request::put(format!("/channels/{channel_id}/recipients/{user_id}")).json(&body)?;
        self.request_bytes(request).await?;
        Ok(())
    }

    /// Removes a user from a group direct message.
    ///
    /// `DELETE /channels/{channel.id}/recipients/{user.id}`
    pub async fn remove_group_dm_recipient(
        &self,
        channel_id: Snowflake,
        user_id: Snowflake,
    ) -> Result<()> {
        self.request(Request::delete(format!(
            "/channels/{channel_id}/recipients/{user_id}"
        )))
        .await
    }
}
