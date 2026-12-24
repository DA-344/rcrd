//! The Python methods of webhooks.

use pyo3::prelude::*;
use serde_json::Value;

use crate::internal::models::{
    AllowedMentions, AttachmentRequest, Embed, MessageFlags, Snowflake, Webhook,
};
use crate::python::convert::{Json, Maybe, awaitable, cleared, json, json_null};
use crate::python::http::{PyFile, files};
use crate::python::stubs::stubs;

#[pymethods]
impl Webhook {
    /// |coro|
    ///
    /// Sends a message with the webhook.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str`
    ///     The content of the message.
    /// username: :class:`str` | :data:`None`
    ///     The name to show instead of the webhook's name.
    /// avatar_url: :class:`str` | :data:`None`
    ///     The URL of the avatar to show instead of the webhook's avatar.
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
    /// tts: :class:`bool` | :data:`None`
    ///     Whether the message should be sent using text-to-speech.
    /// thread_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the thread to send the message to.
    /// thread_name: :class:`str` | :data:`None`
    ///     The name of the thread to create. This is only used in forum and media channels.
    /// applied_tags: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The tags to apply to the created thread.
    /// wait: :class:`bool`
    ///     Whether to wait until the message has been sent.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message` | :data:`None`
    ///     The message that was sent, or :data:`None` if ``wait`` is false.
    #[pyo3(name = "send", signature = (content = String::new(), *, username = None, avatar_url = None, embeds = None, files = None, components = None, allowed_mentions = None, flags = None, tts = None, thread_id = None, thread_name = None, applied_tags = None, wait = true))]
    fn py_send<'py>(
        &self,
        py: Python<'py>,
        content: String,
        username: Option<String>,
        avatar_url: Option<String>,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<crate::internal::models::Component>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
        thread_id: Option<Snowflake>,
        thread_name: Option<String>,
        applied_tags: Option<Vec<Snowflake>>,
        wait: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            webhook
                .send(content)
                .maybe_username(username)
                .maybe_avatar_url(avatar_url)
                .maybe_embeds(json(embeds))
                .files(files)
                .maybe_components(components)
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_flags(flags)
                .maybe_tts(tts)
                .maybe_thread_id(thread_id)
                .maybe_thread_name(thread_name)
                .maybe_applied_tags(applied_tags)
                .wait(wait)
                .await
        })
    }

    /// |coro|
    ///
    /// Edits the webhook.
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    /// The webhook's token is used if the client does
    /// not have a token, in which case the channel cannot be changed.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name.
    /// avatar: :class:`str` | :data:`None`
    ///     The new avatar, as a data URI.
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the channel to move the webhook to.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the webhook failed.
    ///
    /// Returns
    /// --------
    /// :class:`Webhook`
    ///     The edited webhook.
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), avatar = Maybe(None), channel_id = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        avatar: Maybe<Option<String>>,
        channel_id: Maybe<Snowflake>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        awaitable(py, async move {
            webhook
                .edit()
                .maybe_name(name.0)
                .maybe_avatar(avatar.0)
                .maybe_channel_id(channel_id.0)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the webhook.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the webhook failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        awaitable(
            py,
            async move { webhook.delete().maybe_reason(reason).await },
        )
    }

    /// |coro|
    ///
    /// Fetches a message sent by the webhook.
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
    #[pyo3(name = "fetch_message")]
    fn py_fetch_message<'py>(
        &self,
        py: Python<'py>,
        message_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        awaitable(py, async move { webhook.fetch_message(message_id).await })
    }

    /// |coro|
    ///
    /// Edits a message sent by the webhook.
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    /// content: :class:`str` | :data:`None`
    ///     The new content.
    /// embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The new embeds.
    /// components: Sequence[:class:`MessageComponentLike`] | :data:`None`
    ///     The new components.
    /// attachments: Sequence[:class:`Attachment` | Mapping[:class:`str`, Any]]
    ///     The attachments to keep on the message.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to add to the message.
    /// flags: :class:`MessageFlags` | :class:`int`
    ///     The new flags.
    /// allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
    ///     The mentions that are allowed to notify users.
    /// thread_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the thread the message is in.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The edited message.
    #[pyo3(name = "edit_message", signature = (message_id, *, content = Maybe(None), embeds = Maybe(None), components = Maybe(None), attachments = Maybe(None), files = None, flags = Maybe(None), allowed_mentions = None, thread_id = None))]
    fn py_edit_message<'py>(
        &self,
        py: Python<'py>,
        message_id: Snowflake,
        content: Maybe<Option<String>>,
        embeds: Maybe<Option<Json<Vec<Embed>>>>,
        components: Maybe<Option<Vec<crate::internal::models::Component>>>,
        attachments: Maybe<Json<Vec<AttachmentRequest>>>,
        files: Option<Vec<PyFile>>,
        flags: Maybe<MessageFlags>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        thread_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            webhook
                .edit_message(message_id)
                .maybe_content(content.0)
                .maybe_embeds(cleared(json_null(embeds)))
                .maybe_components(cleared(components.0))
                .maybe_attachments(json(attachments.0))
                .files(files)
                .maybe_flags(flags.0)
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_thread_id(thread_id)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes a message sent by the webhook.
    ///
    /// Parameters
    /// -----------
    /// message_id: :class:`SnowflakeLike`
    ///     The ID of the message.
    /// thread_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the thread the message is in.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the message failed.
    #[pyo3(name = "delete_message", signature = (message_id, *, thread_id = None))]
    fn py_delete_message<'py>(
        &self,
        py: Python<'py>,
        message_id: Snowflake,
        thread_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        awaitable(py, async move {
            webhook
                .delete_message(message_id)
                .maybe_thread_id(thread_id)
                .await
        })
    }
}

#[pymethods]
impl Webhook {
    /// |coro|
    ///
    /// Sends a message with data in the format of `Slack
    /// <https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks>`_.
    ///
    /// Parameters
    /// -----------
    /// data: Mapping[:class:`str`, Any]
    ///     The data.
    /// thread_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the thread to send the message in.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the message failed.
    #[pyo3(name = "send_slack", signature = (data, *, thread_id = None))]
    fn py_send_slack<'py>(
        &self,
        py: Python<'py>,
        data: Json<Value>,
        thread_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();

        awaitable(
            py,
            async move { webhook.send_slack(&data.0, thread_id).await },
        )
    }

    /// |coro|
    ///
    /// Sends a message about an event of GitHub, with the data that GitHub sends to webhooks.
    ///
    /// Parameters
    /// -----------
    /// event: :class:`str`
    ///     The name of the event, such as ``push``.
    /// data: Mapping[:class:`str`, Any]
    ///     The data.
    /// thread_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the thread to send the message in.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Sending the message failed.
    #[pyo3(name = "send_github", signature = (event, data, *, thread_id = None))]
    fn py_send_github<'py>(
        &self,
        py: Python<'py>,
        event: String,
        data: Json<Value>,
        thread_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();

        awaitable(py, async move {
            webhook.send_github(&event, &data.0, thread_id).await
        })
    }
}

stubs! {
    "Webhook" => r#"
    @overload
    async def send(
        self,
        content: str = "",
        *,
        username: str | None = None,
        avatar_url: str | None = None,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | None = None,
        tts: bool | None = None,
        thread_id: SnowflakeLike | None = None,
        thread_name: str | None = None,
        applied_tags: Sequence[SnowflakeLike] | None = None,
        wait: Literal[True] = True,
    ) -> Message: ...
    @overload
    async def send(
        self,
        content: str = "",
        *,
        username: str | None = None,
        avatar_url: str | None = None,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | None = None,
        tts: bool | None = None,
        thread_id: SnowflakeLike | None = None,
        thread_name: str | None = None,
        applied_tags: Sequence[SnowflakeLike] | None = None,
        wait: Literal[False],
    ) -> None: ...
    async def edit(self, *, name: str | Unset = UNSET, avatar: str | None | Unset = UNSET, channel_id: SnowflakeLike | Unset = UNSET, reason: str | None = None) -> Webhook: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
    async def fetch_message(self, message_id: SnowflakeLike) -> Message: ...
    async def edit_message(
        self,
        message_id: SnowflakeLike,
        *,
        content: str | None | Unset = UNSET,
        embeds: Sequence[Embed | Mapping[str, Any]] | None | Unset = UNSET,
        components: Sequence[MessageComponentLike] | None | Unset = UNSET,
        attachments: Sequence[Attachment | Mapping[str, Any]] | Unset = UNSET,
        files: Sequence[File] | None = None,
        flags: MessageFlags | int | Unset = UNSET,
        allowed_mentions: Mapping[str, Any] | None = None,
        thread_id: SnowflakeLike | None = None,
    ) -> Message: ...
    async def delete_message(self, message_id: SnowflakeLike, *, thread_id: SnowflakeLike | None = None) -> None: ...
    async def send_slack(self, data: Mapping[str, Any], *, thread_id: SnowflakeLike | None = None) -> None: ...
    async def send_github(self, event: str, data: Mapping[str, Any], *, thread_id: SnowflakeLike | None = None) -> None: ...
"#
}
