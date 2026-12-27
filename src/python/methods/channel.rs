//! The Python methods of channels.

use pyo3::prelude::*;
#[cfg(feature = "voice")]
use pyo3::types::PyType;
use serde_json::Value;

use crate::internal::http::{
    ForumThreadMessage, OverwriteRequest, SearchThreads, StartForumThread,
};
use crate::internal::models::{
    AllowedMentions, ChannelFlags, ChannelType, Component, DefaultReaction, Embed, ForumLayoutType,
    ForumTag, ForumTagSetting, InviteTargetType, MessageFlags, OverwriteType, Permissions,
    Snowflake, SortOrderType, StagePrivacyLevel, VideoQualityMode,
};
use crate::python::channel::PyChannel;
use crate::python::convert::{Json, Maybe, awaitable, json, json_null};
use crate::python::http::{PyFile, files};
use crate::python::stubs::stubs;

#[pymethods]
impl PyChannel {
    /// :class:`str`: The string used to mention the channel.
    #[getter(mention)]
    fn py_mention(&self) -> String {
        self.mention()
    }

    /// |coro|
    ///
    /// Connects to the voice channel.
    ///
    /// Parameters
    /// -----------
    /// cls: type[:class:`VoiceConnection` | :class:`VoiceProtocol`] | :data:`None`
    ///     The class of the voice connection. Defaults to :class:`VoiceConnection`.
    /// self_mute: :class:`bool`
    ///     Whether to join with the client muted.
    /// self_deaf: :class:`bool`
    ///     Whether to join with the client deafened.
    /// receive_audio: :class:`bool`
    ///     Whether to receive the audio of other users. A :class:`VoiceProtocol` does not use this.
    /// e2ee: :class:`bool`
    ///     Whether to use end-to-end encryption. A :class:`VoiceProtocol` does not use this.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Connecting to the voice channel failed.
    /// ClientException
    ///     The channel is not attached to a connected client.
    /// TypeError
    ///     ``cls`` is not a subclass of :class:`VoiceConnection` or :class:`VoiceProtocol`.
    ///
    /// Returns
    /// --------
    /// :class:`VoiceConnection` | :class:`VoiceProtocol`
    ///     The established voice connection, which is an instance of ``cls``.
    #[cfg(feature = "voice")]
    #[pyo3(name = "_connect_voice", signature = (*, cls = None, self_mute = false, self_deaf = false, receive_audio = false, e2ee = true))]
    fn py_connect_voice<'py>(
        slf: &Bound<'py, Self>,
        cls: Option<Bound<'py, PyType>>,
        self_mute: bool,
        self_deaf: bool,
        receive_audio: bool,
        e2ee: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        use crate::internal::models::VoiceChannelRef;
        use crate::python::voice::{connect_voice, voice_options};

        let channel = slf.get();
        if !matches!(
            channel.kind,
            ChannelType::GuildVoice | ChannelType::GuildStageVoice
        ) {
            return Err(crate::internal::Error::Other(
                "only voice and stage channels can connect".into(),
            )
            .into());
        }
        let guild_id = channel
            .guild_id
            .ok_or(crate::internal::Error::MissingField("guild_id"))?;
        let target = VoiceChannelRef::new(guild_id, channel.id).with_client(channel.http()?);
        let options = voice_options(receive_audio, e2ee);
        connect_voice(slf.as_any(), target, cls, self_mute, self_deaf, options)
    }

    /// |coro|
    ///
    /// Creates a post in the forum or media channel.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The title of the post.
    /// content: :class:`str`
    ///     The content of the message.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The embeds to send with the message.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to upload with the message.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The components to send with the message.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
    ///     The flags to set on the message.
    /// applied_tags: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The tags to apply to the post.
    /// auto_archive_duration: :class:`int` | :data:`None`
    ///     The number of minutes of inactivity after which the thread is archived.
    /// rate_limit_per_user: :class:`int` | :data:`None`
    ///     The number of seconds a user has to wait between messages.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the post failed.
    ///
    /// Returns
    /// --------
    /// :class:`PublicThread`
    ///     The thread of the created post.
    #[pyo3(name = "_create_post", signature = (name, content = String::new(), *, embeds = None, files = None, components = None, allowed_mentions = None, flags = None, applied_tags = None, auto_archive_duration = None, rate_limit_per_user = None, reason = None))]
    fn py_create_post<'py>(
        &self,
        py: Python<'py>,
        name: String,
        content: String,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<Component>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        flags: Option<MessageFlags>,
        applied_tags: Option<Vec<Snowflake>>,
        auto_archive_duration: Option<u32>,
        rate_limit_per_user: Option<u32>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        let params = StartForumThread {
            name,
            auto_archive_duration,
            rate_limit_per_user: rate_limit_per_user.map(Some),
            message: ForumThreadMessage {
                content: (!content.is_empty()).then_some(content),
                embeds: json(embeds).unwrap_or_default(),
                components: components.unwrap_or_default(),
                allowed_mentions: json(allowed_mentions),
                flags,
                ..Default::default()
            },
            applied_tags: applied_tags.unwrap_or_default(),
            files: self::files(files),
            reason,
        };
        awaitable(py, async move { channel.create_post(&params).await })
    }

    /// |coro|
    ///
    /// Sends a message to the channel.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str`
    ///     The content of the message.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The embeds to send with the message.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to upload with the message.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The components to send with the message.
    /// sticker_ids: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the stickers to send with the message.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// reply_to: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the message to reply to.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
    ///     The flags to set on the message.
    /// tts: :class:`bool` | :data:`None`
    ///     Whether the message should be sent using text-to-speech.
    /// poll: Mapping[:class:`str`, Any] | :data:`None`
    ///     The poll to send with the message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The message that was sent.
    #[pyo3(name = "_send", signature = (content = String::new(), *, embeds = None, files = None, components = None, sticker_ids = None, allowed_mentions = None, reply_to = None, flags = None, tts = None, poll = None))]
    fn py_send<'py>(
        &self,
        py: Python<'py>,
        content: String,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<crate::internal::models::Component>>,
        sticker_ids: Option<Vec<Snowflake>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        reply_to: Option<Snowflake>,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
        poll: Option<Json<Value>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            channel
                .send(content)
                .maybe_embeds(json(embeds))
                .files(files)
                .maybe_components(components)
                .maybe_sticker_ids(sticker_ids)
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_reply_to(reply_to)
                .maybe_flags(flags)
                .maybe_tts(tts)
                .maybe_poll(json(poll))
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the message history of the channel, from newest to oldest.
    /// Only one of ``before``, ``after`` and ``around`` can be used.
    ///
    /// Parameters
    /// -----------
    /// limit: :class:`int` | :data:`None`
    ///     The number of messages to fetch, up to 100.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch messages sent before this message.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch messages sent after this message.
    /// around: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch messages sent around this message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the message history failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Message`]
    ///     The messages that were found.
    #[pyo3(name = "_history", signature = (*, limit = None, before = None, after = None, around = None))]
    fn py_history<'py>(
        &self,
        py: Python<'py>,
        limit: Option<u8>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        around: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .history()
                .maybe_limit(limit)
                .maybe_before(before)
                .maybe_after(after)
                .maybe_around(around)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches a message from the channel.
    ///
    /// Parameters
    /// -----------
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The requested message.
    #[pyo3(name = "_fetch_message")]
    fn py_fetch_message<'py>(
        &self,
        py: Python<'py>,
        message_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.fetch_message(message_id).await })
    }

    /// |coro|
    ///
    /// Shows a typing indicator in the channel for 10 seconds, or until a message is sent.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Showing the typing indicator failed.
    #[pyo3(name = "_typing")]
    fn py_typing<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.typing().await })
    }

    /// |coro|
    ///
    /// Fetches the webhooks of the channel.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the webhooks failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Webhook`]
    ///     The webhooks of the channel.
    #[pyo3(name = "_fetch_webhooks")]
    fn py_fetch_webhooks<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.webhooks().await })
    }

    /// |coro|
    ///
    /// Fetches the active invites of the channel.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the invites failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Invite`]
    ///     The invites of the channel.
    #[pyo3(name = "_fetch_invites")]
    fn py_fetch_invites<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.invites().await })
    }

    /// |coro|
    ///
    /// Fetches the pinned messages of the channel.
    ///
    /// Parameters
    /// -----------
    /// before: :class:`str` | :data:`None`
    ///     Fetch messages pinned before this ISO 8601 timestamp.
    /// limit: :class:`int` | :data:`None`
    ///     The number of pinned messages to fetch, up to 50.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the pinned messages failed.
    ///
    /// Returns
    /// --------
    /// :class:`ChannelPins`
    ///     The pinned messages that were found.
    #[pyo3(name = "_fetch_pins", signature = (*, before = None, limit = None))]
    fn py_fetch_pins<'py>(
        &self,
        py: Python<'py>,
        before: Option<String>,
        limit: Option<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel.pins().maybe_before(before).maybe_limit(limit).await
        })
    }

    /// |coro|
    ///
    /// Fetches the permissions of a member in the channel, including the channel's overwrites.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the member.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the required data failed.
    ///
    /// Returns
    /// --------
    /// :class:`Permissions`
    ///     The permissions of the member.
    #[pyo3(name = "_permissions_for")]
    fn py_permissions_for<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.permissions_for(user_id).await })
    }

    /// |coro|
    ///
    /// Sets the status of the voice channel.
    ///
    /// Parameters
    /// -----------
    /// status: :class:`str` | :data:`None`
    ///     The new status, or :data:`None` to remove it.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Setting the status failed.
    #[pyo3(name = "_set_voice_status")]
    fn py_set_voice_status<'py>(
        &self,
        py: Python<'py>,
        status: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel.set_voice_status(status.as_deref()).await
        })
    }

    /// |coro|
    ///
    /// Fetches the channel again.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the channel failed.
    ///
    /// Returns
    /// --------
    /// :class:`Channel`
    ///     The channel with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.refresh().await })
    }

    /// |coro|
    ///
    /// Joins the thread.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Joining the thread failed.
    #[pyo3(name = "_join_thread")]
    fn py_join_thread<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.join_thread().await })
    }

    /// |coro|
    ///
    /// Leaves the thread.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Leaving the thread failed.
    #[pyo3(name = "_leave_thread")]
    fn py_leave_thread<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.leave_thread().await })
    }

    /// |coro|
    ///
    /// Adds a user to the thread.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Adding the user failed.
    #[pyo3(name = "_add_thread_member")]
    fn py_add_thread_member<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.add_thread_member(user_id).await })
    }

    /// |coro|
    ///
    /// Removes a user from the thread.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the user failed.
    #[pyo3(name = "_remove_thread_member")]
    fn py_remove_thread_member<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(
            py,
            async move { channel.remove_thread_member(user_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches the members of the thread.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the members failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`ThreadMember`]
    ///     The members of the thread.
    #[pyo3(name = "_fetch_thread_members")]
    fn py_fetch_thread_members<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move { channel.thread_members().await })
    }

    /// |coro|
    ///
    /// Edits the channel.
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    /// Which parameters can be used depends on the type
    /// of the channel.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name.
    /// topic: :class:`str` | :data:`None`
    ///     The new topic.
    /// position: :class:`int` | :data:`None`
    ///     The new position.
    /// nsfw: :class:`bool` | :data:`None`
    ///     Whether the channel is age-restricted.
    /// rate_limit_per_user: :class:`int` | :data:`None`
    ///     The number of seconds a user has to wait between messages.
    /// bitrate: :class:`int` | :data:`None`
    ///     The new bitrate of the voice channel, in bits per second.
    /// user_limit: :class:`int` | :data:`None`
    ///     The new user limit of the voice channel.
    /// parent_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the new category.
    /// rtc_region: :class:`str` | :data:`None`
    ///     The ID of the new voice region.
    /// video_quality_mode: :class:`VideoQualityMode` | :class:`int` | :data:`None`
    ///     The new camera video quality of the voice channel.
    /// permission_overwrites: Sequence[:class:`PermissionOverwrite` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The new permission overwrites.
    /// flags: :class:`ChannelFlags` | :class:`int`
    ///     The new flags.
    /// kind: :class:`ChannelType` | :class:`int`
    ///     The new type of the channel. Only text and announcement channels can be
    ///     converted into each other.
    /// archived: :class:`bool`
    ///     Whether the thread is archived.
    /// locked: :class:`bool`
    ///     Whether the thread is locked.
    /// invitable: :class:`bool`
    ///     Whether members who are not moderators can add others to the thread. This only
    ///     applies to private threads.
    /// auto_archive_duration: :class:`int`
    ///     The number of minutes of inactivity after which the thread is archived.
    /// applied_tags: Sequence[:class:`SnowflakeLike`]
    ///     The tags applied to the thread.
    /// available_tags: Sequence[:class:`ForumTag` | Mapping[:class:`str`, Any]]
    ///     The tags that can be used in a forum or media channel. When editing, tags that are not
    ///     in the list are deleted.
    /// default_reaction_emoji: :class:`DefaultReaction` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The emoji of the reaction button of posts, with an ``emoji_id`` or ``emoji_name``.
    /// default_sort_order: :class:`SortOrderType` | :class:`int` | :data:`None`
    ///     The default order of posts.
    /// default_forum_layout: :class:`ForumLayoutType` | :class:`int`
    ///     The default layout of posts.
    /// default_tag_setting: :class:`ForumTagSetting` | :class:`str`
    ///     Which posts are shown when tags are selected.
    /// default_thread_rate_limit_per_user: :class:`int`
    ///     The number of seconds a user has to wait between messages in new threads.
    /// default_auto_archive_duration: :class:`int` | :data:`None`
    ///     The number of minutes of inactivity after which new threads are archived by default.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the channel failed.
    ///
    /// Returns
    /// --------
    /// :class:`Channel`
    ///     The edited channel.
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), topic = Maybe(None), position = Maybe(None), nsfw = Maybe(None), rate_limit_per_user = Maybe(None), bitrate = Maybe(None), user_limit = Maybe(None), parent_id = Maybe(None), rtc_region = Maybe(None), video_quality_mode = Maybe(None), permission_overwrites = Maybe(None), flags = Maybe(None), kind = Maybe(None), archived = Maybe(None), locked = Maybe(None), invitable = Maybe(None), auto_archive_duration = Maybe(None), applied_tags = Maybe(None), available_tags = Maybe(None), default_reaction_emoji = Maybe(None), default_sort_order = Maybe(None), default_forum_layout = Maybe(None), default_tag_setting = Maybe(None), default_thread_rate_limit_per_user = Maybe(None), default_auto_archive_duration = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        topic: Maybe<Option<String>>,
        position: Maybe<Option<i64>>,
        nsfw: Maybe<Option<bool>>,
        rate_limit_per_user: Maybe<Option<u32>>,
        bitrate: Maybe<Option<u32>>,
        user_limit: Maybe<Option<u32>>,
        parent_id: Maybe<Option<Snowflake>>,
        rtc_region: Maybe<Option<String>>,
        video_quality_mode: Maybe<Option<VideoQualityMode>>,
        permission_overwrites: Maybe<Option<Json<Vec<OverwriteRequest>>>>,
        flags: Maybe<ChannelFlags>,
        kind: Maybe<ChannelType>,
        archived: Maybe<bool>,
        locked: Maybe<bool>,
        invitable: Maybe<bool>,
        auto_archive_duration: Maybe<u32>,
        applied_tags: Maybe<Vec<Snowflake>>,
        available_tags: Maybe<Json<Vec<ForumTag>>>,
        default_reaction_emoji: Maybe<Option<Json<DefaultReaction>>>,
        default_sort_order: Maybe<Option<SortOrderType>>,
        default_forum_layout: Maybe<ForumLayoutType>,
        default_tag_setting: Maybe<ForumTagSetting>,
        default_thread_rate_limit_per_user: Maybe<u32>,
        default_auto_archive_duration: Maybe<Option<u32>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .edit()
                .maybe_name(name.0)
                .maybe_topic(topic.0)
                .maybe_position(position.0)
                .maybe_nsfw(nsfw.0)
                .maybe_rate_limit_per_user(rate_limit_per_user.0)
                .maybe_bitrate(bitrate.0)
                .maybe_user_limit(user_limit.0)
                .maybe_parent_id(parent_id.0)
                .maybe_rtc_region(rtc_region.0)
                .maybe_video_quality_mode(video_quality_mode.0)
                .maybe_permission_overwrites(json_null(permission_overwrites))
                .maybe_flags(flags.0)
                .maybe_kind(kind.0)
                .maybe_archived(archived.0)
                .maybe_locked(locked.0)
                .maybe_invitable(invitable.0)
                .maybe_auto_archive_duration(auto_archive_duration.0)
                .maybe_applied_tags(applied_tags.0)
                .maybe_available_tags(json(available_tags.0))
                .maybe_default_reaction_emoji(json_null(default_reaction_emoji))
                .maybe_default_sort_order(default_sort_order.0)
                .maybe_default_forum_layout(default_forum_layout.0)
                .maybe_default_tag_setting(default_tag_setting.0)
                .maybe_default_thread_rate_limit_per_user(default_thread_rate_limit_per_user.0)
                .maybe_default_auto_archive_duration(default_auto_archive_duration.0)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the channel, or closes it if it is a direct message.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the channel failed.
    ///
    /// Returns
    /// --------
    /// :class:`Channel`
    ///     The deleted channel.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(
            py,
            async move { channel.delete().maybe_reason(reason).await },
        )
    }

    /// |coro|
    ///
    /// Deletes multiple messages at once.
    /// Between 2 and 100 messages can be deleted, and none of them can be older than two weeks.
    ///
    /// Parameters
    /// -----------
    /// message_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the messages to delete.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the messages failed.
    #[pyo3(name = "_delete_messages", signature = (message_ids, *, reason = None))]
    fn py_delete_messages<'py>(
        &self,
        py: Python<'py>,
        message_ids: Vec<Snowflake>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .delete_messages(message_ids)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Creates a webhook in the channel.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the webhook.
    /// avatar: :class:`str` | :data:`None`
    ///     The avatar of the webhook, as a data URI.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the webhook failed.
    ///
    /// Returns
    /// --------
    /// :class:`Webhook`
    ///     The created webhook.
    #[pyo3(name = "_create_webhook", signature = (name, *, avatar = None, reason = None))]
    fn py_create_webhook<'py>(
        &self,
        py: Python<'py>,
        name: String,
        avatar: Option<String>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .create_webhook(name)
                .maybe_avatar(avatar)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Creates an invite to the channel.
    ///
    /// Parameters
    /// -----------
    /// max_age: :class:`int` | :data:`None`
    ///     The number of seconds the invite is valid for. A value of 0 means it never
    ///     expires.
    /// max_uses: :class:`int` | :data:`None`
    ///     The maximum number of times the invite can be used. A value of 0 means it is
    ///     unlimited.
    /// temporary: :class:`bool` | :data:`None`
    ///     Whether the invite only grants temporary membership.
    /// unique: :class:`bool` | :data:`None`
    ///     Whether a new invite is created even if a similar one exists.
    /// target_type: :class:`InviteTargetType` | :class:`int` | :data:`None`
    ///     The type of target of the voice channel invite.
    /// target_user_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the user whose stream is displayed for the invite.
    /// target_application_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the embedded application to open for the invite.
    /// target_user_ids: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the users who can accept the invite. Everyone can by default.
    /// role_ids: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the roles given to users who accept the invite.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the invite failed.
    ///
    /// Returns
    /// --------
    /// :class:`Invite`
    ///     The created invite.
    #[pyo3(name = "_create_invite", signature = (*, max_age = None, max_uses = None, temporary = None, unique = None, target_type = None, target_user_id = None, target_application_id = None, target_user_ids = None, role_ids = None, reason = None))]
    fn py_create_invite<'py>(
        &self,
        py: Python<'py>,
        max_age: Option<u32>,
        max_uses: Option<u32>,
        temporary: Option<bool>,
        unique: Option<bool>,
        target_type: Option<InviteTargetType>,
        target_user_id: Option<Snowflake>,
        target_application_id: Option<Snowflake>,
        target_user_ids: Option<Vec<Snowflake>>,
        role_ids: Option<Vec<Snowflake>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .create_invite()
                .maybe_max_age(max_age)
                .maybe_max_uses(max_uses)
                .maybe_temporary(temporary)
                .maybe_unique(unique)
                .maybe_target_type(target_type)
                .maybe_target_user_id(target_user_id)
                .maybe_target_application_id(target_application_id)
                .maybe_target_user_ids(target_user_ids)
                .maybe_role_ids(role_ids)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Sets the permission overwrite of a role or member in the channel.
    ///
    /// Parameters
    /// -----------
    /// target: :class:`SnowflakeLike`
    ///     The ID of the role or member.
    /// kind: :class:`OverwriteType` | :class:`int`
    ///     Whether the target is a role or a member.
    /// allow: :class:`Permissions` | :class:`int` | :data:`None`
    ///     The permissions to allow.
    /// deny: :class:`Permissions` | :class:`int` | :data:`None`
    ///     The permissions to deny.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Setting the overwrite failed.
    #[pyo3(name = "_set_permissions", signature = (target, kind, *, allow = None, deny = None, reason = None))]
    fn py_set_permissions<'py>(
        &self,
        py: Python<'py>,
        target: Snowflake,
        kind: OverwriteType,
        allow: Option<Permissions>,
        deny: Option<Permissions>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .set_permissions(target, kind)
                .maybe_allow(allow)
                .maybe_deny(deny)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the permission overwrite of a role or member in the channel.
    ///
    /// Parameters
    /// -----------
    /// target: :class:`SnowflakeLike`
    ///     The ID of the role or member.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the overwrite failed.
    #[pyo3(name = "_delete_permissions", signature = (target, *, reason = None))]
    fn py_delete_permissions<'py>(
        &self,
        py: Python<'py>,
        target: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .delete_permissions(target)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Creates a thread in the channel without a starter message.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the thread.
    /// kind: :class:`ChannelType` | :class:`int` | :data:`None`
    ///     The type of the thread.
    /// auto_archive_duration: :class:`int` | :data:`None`
    ///     The number of minutes of inactivity after which the thread is archived.
    /// invitable: :class:`bool` | :data:`None`
    ///     Whether members who are not moderators can add others to the thread. This only
    ///     applies to private threads.
    /// rate_limit_per_user: :class:`int` | :data:`None`
    ///     The number of seconds a user has to wait between messages.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the thread failed.
    ///
    /// Returns
    /// --------
    /// :class:`Thread`
    ///     The created thread.
    #[pyo3(name = "_create_thread", signature = (name, *, kind = None, auto_archive_duration = None, invitable = None, rate_limit_per_user = None, reason = None))]
    fn py_create_thread<'py>(
        &self,
        py: Python<'py>,
        name: String,
        kind: Option<ChannelType>,
        auto_archive_duration: Option<u32>,
        invitable: Option<bool>,
        rate_limit_per_user: Option<u32>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel
                .create_thread(name)
                .maybe_kind(kind)
                .maybe_auto_archive_duration(auto_archive_duration)
                .maybe_invitable(invitable)
                .maybe_rate_limit_per_user(rate_limit_per_user)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Follows the announcement channel, so that its messages are sent to another channel.
    ///
    /// Parameters
    /// -----------
    /// target_channel_id: :class:`SnowflakeLike`
    ///     The ID of the channel that receives the messages.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Following the channel failed.
    #[pyo3(name = "_follow", signature = (target_channel_id, *, reason = None))]
    fn py_follow<'py>(
        &self,
        py: Python<'py>,
        target_channel_id: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        awaitable(py, async move {
            channel.follow(target_channel_id).maybe_reason(reason).await
        })
    }
}

#[pymethods]
impl PyChannel {
    /// |coro|
    ///
    /// Fetches the permissions of a role in the channel, including the channel's overwrites.
    ///
    /// Parameters
    /// -----------
    /// role_id: :class:`SnowflakeLike`
    ///     The ID of the role.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the permissions failed.
    ///
    /// Returns
    /// --------
    /// :class:`Permissions`
    ///     The permissions of the role.
    #[pyo3(name = "_fetch_role_permissions")]
    fn py_fetch_role_permissions<'py>(
        &self,
        py: Python<'py>,
        role_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move { channel.role_permissions(role_id).await })
    }

    /// |coro|
    ///
    /// Fetches a member of the thread.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the member failed, for example because the user is not in the thread.
    ///
    /// Returns
    /// --------
    /// :class:`ThreadMember`
    ///     The requested member.
    #[pyo3(name = "_fetch_thread_member")]
    fn py_fetch_thread_member<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(
            py,
            async move { channel.fetch_thread_member(user_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches the archived public threads of the channel, starting with the last archived one.
    ///
    /// Parameters
    /// -----------
    /// before: :class:`str` | :data:`None`
    ///     Fetch threads that were archived before this ISO 8601 timestamp.
    /// limit: :class:`int` | :data:`None`
    ///     The number of threads to fetch, between 2 and 100.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the threads failed.
    ///
    /// Returns
    /// --------
    /// :class:`ThreadList`
    ///     The threads that were found.
    #[pyo3(name = "_fetch_public_archived_threads", signature = (*, before = None, limit = None))]
    fn py_fetch_public_archived_threads<'py>(
        &self,
        py: Python<'py>,
        before: Option<String>,
        limit: Option<u32>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move {
            channel
                .public_archived_threads(before.as_deref(), limit)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the archived private threads of the channel, starting with the last archived one. This
    /// requires the permission to manage threads.
    ///
    /// Parameters
    /// -----------
    /// before: :class:`str` | :data:`None`
    ///     Fetch threads that were archived before this ISO 8601 timestamp.
    /// limit: :class:`int` | :data:`None`
    ///     The number of threads to fetch, between 2 and 100.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the threads failed.
    ///
    /// Returns
    /// --------
    /// :class:`ThreadList`
    ///     The threads that were found.
    #[pyo3(name = "_fetch_private_archived_threads", signature = (*, before = None, limit = None))]
    fn py_fetch_private_archived_threads<'py>(
        &self,
        py: Python<'py>,
        before: Option<String>,
        limit: Option<u32>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move {
            channel
                .private_archived_threads(before.as_deref(), limit)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the archived private threads of the channel that the client has joined, starting with
    /// the highest ID.
    ///
    /// Parameters
    /// -----------
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch threads whose ID comes before this one.
    /// limit: :class:`int` | :data:`None`
    ///     The number of threads to fetch, between 2 and 100.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the threads failed.
    ///
    /// Returns
    /// --------
    /// :class:`ThreadList`
    ///     The threads that were found.
    #[pyo3(name = "_fetch_joined_private_archived_threads", signature = (*, before = None, limit = None))]
    fn py_fetch_joined_private_archived_threads<'py>(
        &self,
        py: Python<'py>,
        before: Option<Snowflake>,
        limit: Option<u32>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move {
            channel.joined_private_archived_threads(before, limit).await
        })
    }

    /// |coro|
    ///
    /// Searches the threads of the channel.
    ///
    /// If Discord has to index the threads first, this waits for it.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The text to search for in the names.
    /// tags: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the tags the threads must have.
    /// tag_setting: :class:`str` | :data:`None`
    ///     Whether the threads must have every tag, ``match_all``, or only one of them,
    ///     ``match_some``.
    /// archived: :class:`bool` | :data:`None`
    ///     Whether the threads are archived.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     Search for threads whose ID comes before this one.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     Search for threads whose ID comes after this one.
    /// sort_by: :class:`str` | :data:`None`
    ///     What the threads are sorted by: ``relevance``, ``creation_time``, ``last_message_time``
    ///     or ``archive_time``.
    /// sort_order: :class:`str` | :data:`None`
    ///     The order of the results: ``asc`` or ``desc``.
    /// limit: :class:`int` | :data:`None`
    ///     The number of threads to return, up to 25.
    /// offset: :class:`int` | :data:`None`
    ///     The number of threads to skip, up to 9975.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Searching the threads failed, for example because Discord did not finish indexing them,
    ///     which is the status 202.
    ///
    /// Returns
    /// --------
    /// :class:`ThreadSearch`
    ///     The threads that were found.
    #[pyo3(name = "_search_threads", signature = (name = None, *, tags = None, tag_setting = None, archived = None, before = None, after = None, sort_by = None, sort_order = None, limit = None, offset = None))]
    fn py_search_threads<'py>(
        &self,
        py: Python<'py>,
        name: Option<String>,
        tags: Option<Vec<Snowflake>>,
        tag_setting: Option<String>,
        archived: Option<bool>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        sort_by: Option<String>,
        sort_order: Option<String>,
        limit: Option<u8>,
        offset: Option<u16>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();
        let params = SearchThreads {
            name,
            tags: tags.unwrap_or_default(),
            tag_setting,
            archived,
            min_id: after,
            max_id: before,
            sort_by,
            sort_order,
            limit,
            offset,
        };
        awaitable(py, async move { channel.search_threads(&params).await })
    }

    /// |coro|
    ///
    /// Starts a stage in the channel.
    ///
    /// Parameters
    /// -----------
    /// topic: :class:`str`
    ///     The topic of the stage, up to 120 characters.
    /// privacy_level: :class:`StagePrivacyLevel` | :class:`int` | :data:`None`
    ///     The privacy level of the stage.
    /// send_start_notification: :class:`bool` | :data:`None`
    ///     Whether to notify everyone in the guild.
    /// guild_scheduled_event_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the scheduled event of the stage.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Starting the stage failed.
    ///
    /// Returns
    /// --------
    /// :class:`StageInstance`
    ///     The stage that was started.
    #[pyo3(name = "_create_stage_instance", signature = (topic, *, privacy_level = None, send_start_notification = None, guild_scheduled_event_id = None, reason = None))]
    fn py_create_stage_instance<'py>(
        &self,
        py: Python<'py>,
        topic: String,
        privacy_level: Option<StagePrivacyLevel>,
        send_start_notification: Option<bool>,
        guild_scheduled_event_id: Option<Snowflake>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move {
            channel
                .create_stage_instance(topic)
                .maybe_privacy_level(privacy_level)
                .maybe_send_start_notification(send_start_notification)
                .maybe_guild_scheduled_event_id(guild_scheduled_event_id)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the stage of the channel.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the stage failed, for example because there is none.
    ///
    /// Returns
    /// --------
    /// :class:`StageInstance`
    ///     The stage of the channel.
    #[pyo3(name = "_fetch_stage_instance")]
    fn py_fetch_stage_instance<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move { channel.stage_instance().await })
    }
}

#[pymethods]
impl PyChannel {
    /// |coro|
    ///
    /// Adds a user to the group with their access token.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// access_token: :class:`str`
    ///     The access token of the user, with the scope ``gdm.join``.
    /// nick: :class:`str` | :data:`None`
    ///     The nickname of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Adding the user failed.
    #[pyo3(name = "_add_recipient", signature = (user_id, access_token, *, nick = None))]
    fn py_add_recipient<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        access_token: String,
        nick: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move {
            channel
                .add_recipient(user_id, &access_token, nick.as_deref())
                .await
        })
    }

    /// |coro|
    ///
    /// Removes a user from the group.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the user failed.
    #[pyo3(name = "_remove_recipient")]
    fn py_remove_recipient<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let channel = self.clone();

        awaitable(py, async move { channel.remove_recipient(user_id).await })
    }
}

stubs! {
    "Channel" => r#"
    @property
    def icon(self) -> Asset | None: ...
    @property
    def mention(self) -> str: ...
    async def _create_post(
        self,
        name: str,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | None = None,
        applied_tags: Sequence[SnowflakeLike] | None = None,
        auto_archive_duration: int | None = None,
        rate_limit_per_user: int | None = None,
        reason: str | None = None,
    ) -> PublicThread: ...
    async def _send(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        sticker_ids: Sequence[SnowflakeLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        reply_to: SnowflakeLike | None = None,
        flags: MessageFlags | int | None = None,
        tts: bool | None = None,
        poll: Mapping[str, Any] | None = None,
    ) -> Message: ...
    async def _history(self, *, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, around: SnowflakeLike | None = None) -> list[Message]: ...
    async def _fetch_message(self, message_id: SnowflakeLike) -> Message: ...
    async def _typing(self) -> None: ...
    async def _fetch_webhooks(self) -> list[Webhook]: ...
    async def _fetch_invites(self) -> list[Invite]: ...
    async def _fetch_pins(self, *, before: str | None = None, limit: int | None = None) -> ChannelPins: ...
    async def _permissions_for(self, user_id: SnowflakeLike) -> Permissions: ...
    async def _set_voice_status(self, status: str | None) -> None: ...
    async def refresh(self) -> Channel: ...
    async def _join_thread(self) -> None: ...
    async def _leave_thread(self) -> None: ...
    async def _add_thread_member(self, user_id: SnowflakeLike) -> None: ...
    async def _remove_thread_member(self, user_id: SnowflakeLike) -> None: ...
    async def _fetch_thread_members(self) -> list[ThreadMember]: ...
    async def edit(
        self,
        *,
        name: str | Unset = UNSET,
        topic: str | None | Unset = UNSET,
        position: int | None | Unset = UNSET,
        nsfw: bool | None | Unset = UNSET,
        rate_limit_per_user: int | None | Unset = UNSET,
        bitrate: int | None | Unset = UNSET,
        user_limit: int | None | Unset = UNSET,
        parent_id: SnowflakeLike | None | Unset = UNSET,
        rtc_region: str | None | Unset = UNSET,
        video_quality_mode: VideoQualityMode | int | None | Unset = UNSET,
        permission_overwrites: Sequence[PermissionOverwrite | Mapping[str, Any]] | None | Unset = UNSET,
        flags: ChannelFlags | int | Unset = UNSET,
        kind: ChannelType | int | Unset = UNSET,
        archived: bool | Unset = UNSET,
        locked: bool | Unset = UNSET,
        invitable: bool | Unset = UNSET,
        auto_archive_duration: int | Unset = UNSET,
        applied_tags: Sequence[SnowflakeLike] | Unset = UNSET,
        available_tags: Sequence[ForumTag | Mapping[str, Any]] | Unset = UNSET,
        default_reaction_emoji: DefaultReaction | Mapping[str, Any] | None | Unset = UNSET,
        default_sort_order: SortOrderType | int | None | Unset = UNSET,
        default_forum_layout: ForumLayoutType | int | Unset = UNSET,
        default_tag_setting: ForumTagSetting | str | Unset = UNSET,
        default_thread_rate_limit_per_user: int | Unset = UNSET,
        default_auto_archive_duration: int | None | Unset = UNSET,
        reason: str | None = None,
    ) -> Channel: ...
    async def delete(self, *, reason: str | None = None) -> Channel: ...
    async def _delete_messages(self, message_ids: Sequence[SnowflakeLike], *, reason: str | None = None) -> None: ...
    async def _create_webhook(self, name: str, *, avatar: str | None = None, reason: str | None = None) -> Webhook: ...
    async def _create_invite(
        self,
        *,
        max_age: int | None = None,
        max_uses: int | None = None,
        temporary: bool | None = None,
        unique: bool | None = None,
        target_type: InviteTargetType | int | None = None,
        target_user_id: SnowflakeLike | None = None,
        target_application_id: SnowflakeLike | None = None,
        target_user_ids: Sequence[SnowflakeLike] | None = None,
        role_ids: Sequence[SnowflakeLike] | None = None,
        reason: str | None = None,
    ) -> Invite: ...
    async def _set_permissions(self, target: SnowflakeLike, kind: OverwriteType | int, *, allow: Permissions | int | None = None, deny: Permissions | int | None = None, reason: str | None = None) -> None: ...
    async def _delete_permissions(self, target: SnowflakeLike, *, reason: str | None = None) -> None: ...
    async def _create_thread(self, name: str, *, kind: ChannelType | int | None = None, auto_archive_duration: int | None = None, invitable: bool | None = None, rate_limit_per_user: int | None = None, reason: str | None = None) -> Thread: ...
    async def _follow(self, target_channel_id: SnowflakeLike, *, reason: str | None = None) -> None: ...
    async def _fetch_role_permissions(self, role_id: SnowflakeLike) -> Permissions: ...
    async def _fetch_thread_member(self, user_id: SnowflakeLike) -> ThreadMember: ...
    async def _fetch_public_archived_threads(self, *, before: str | None = None, limit: int | None = None) -> ThreadList: ...
    async def _fetch_private_archived_threads(self, *, before: str | None = None, limit: int | None = None) -> ThreadList: ...
    async def _fetch_joined_private_archived_threads(self, *, before: SnowflakeLike | None = None, limit: int | None = None) -> ThreadList: ...
    async def _search_threads(self, name: str | None = None, *, tags: Sequence[SnowflakeLike] | None = None, tag_setting: Literal["match_all", "match_some"] | None = None, archived: bool | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, sort_by: Literal["relevance", "creation_time", "last_message_time", "archive_time"] | None = None, sort_order: Literal["asc", "desc"] | None = None, limit: int | None = None, offset: int | None = None) -> ThreadSearch: ...
    async def _create_stage_instance(self, topic: str, *, privacy_level: StagePrivacyLevel | int | None = None, send_start_notification: bool | None = None, guild_scheduled_event_id: SnowflakeLike | None = None, reason: str | None = None) -> StageInstance: ...
    async def _fetch_stage_instance(self) -> StageInstance: ...
    async def _add_recipient(self, user_id: SnowflakeLike, access_token: str, *, nick: str | None = None) -> None: ...
    async def _remove_recipient(self, user_id: SnowflakeLike) -> None: ...
"#
}

#[cfg(feature = "voice")]
stubs! {
    "Channel" => crate::python::voice::connect_stub!("_connect_voice"),
}
