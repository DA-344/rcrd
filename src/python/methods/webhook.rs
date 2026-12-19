//! The Python methods of webhooks.

use pyo3::prelude::*;

use crate::internal::models::{
    AllowedMentions, AttachmentRequest, Embed, MessageFlags, Snowflake, Webhook,
};
use crate::python::convert::{Json, awaitable, json};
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
    /// Only the given parameters are changed. The webhook's token is used if the client does
    /// not have a token, in which case the channel cannot be changed.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The new name.
    /// avatar: :class:`str` | :data:`None`
    ///     The new avatar, as a data URI.
    /// channel_id: :class:`SnowflakeLike` | :data:`None`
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
    #[pyo3(name = "edit", signature = (*, name = None, avatar = None, channel_id = None, reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Option<String>,
        avatar: Option<String>,
        channel_id: Option<Snowflake>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        awaitable(py, async move {
            webhook
                .edit()
                .maybe_name(name)
                .maybe_avatar(avatar)
                .maybe_channel_id(channel_id)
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
    /// attachments: Sequence[:class:`Attachment` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The attachments to keep on the message.
    /// files: Sequence[:class:`File`] | :data:`None`
    ///     The files to add to the message.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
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
    #[pyo3(name = "edit_message", signature = (message_id, *, content = None, embeds = None, components = None, attachments = None, files = None, flags = None, allowed_mentions = None, thread_id = None))]
    fn py_edit_message<'py>(
        &self,
        py: Python<'py>,
        message_id: Snowflake,
        content: Option<String>,
        embeds: Option<Json<Vec<Embed>>>,
        components: Option<Vec<crate::internal::models::Component>>,
        attachments: Option<Json<Vec<AttachmentRequest>>>,
        files: Option<Vec<PyFile>>,
        flags: Option<MessageFlags>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        thread_id: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let webhook = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            webhook
                .edit_message(message_id)
                .maybe_content(content)
                .maybe_embeds(json(embeds))
                .maybe_components(components)
                .maybe_attachments(json(attachments))
                .files(files)
                .maybe_flags(flags)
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
    async def edit(self, *, name: str | None = None, avatar: str | None = None, channel_id: SnowflakeLike | None = None, reason: str | None = None) -> Webhook: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
    async def fetch_message(self, message_id: SnowflakeLike) -> Message: ...
    async def edit_message(
        self,
        message_id: SnowflakeLike,
        *,
        content: str | None = None,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        attachments: Sequence[Attachment | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        flags: MessageFlags | int | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        thread_id: SnowflakeLike | None = None,
    ) -> Message: ...
    async def delete_message(self, message_id: SnowflakeLike, *, thread_id: SnowflakeLike | None = None) -> None: ...
"#
}
