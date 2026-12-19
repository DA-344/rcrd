//! The Python methods of messages.

use pyo3::prelude::*;

use super::EmojiArg;
use crate::internal::models::{
    AllowedMentions, AttachmentRequest, Embed, Message, MessageFlags, ReactionType, Snowflake,
};
use crate::python::convert::{Json, awaitable, json};
use crate::python::http::{PyFile, files};
use crate::python::stubs::stubs;

#[pymethods]
impl Message {
    /// |coro|
    ///
    /// Sends a reply to the message.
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
    /// mention_author: :class:`bool` | :data:`None`
    ///     Whether to mention the author of the message being replied to.
    /// flags: :class:`MessageFlags` | :class:`int` | :data:`None`
    ///     The flags to set on the message.
    /// tts: :class:`bool` | :data:`None`
    ///     Whether the message should be sent using text-to-speech.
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
    #[pyo3(name = "reply", signature = (content = String::new(), *, embeds = None, files = None, components = None, sticker_ids = None, allowed_mentions = None, mention_author = None, flags = None, tts = None))]
    fn py_reply<'py>(
        &self,
        py: Python<'py>,
        content: String,
        embeds: Option<Json<Vec<Embed>>>,
        files: Option<Vec<PyFile>>,
        components: Option<Vec<crate::internal::models::Component>>,
        sticker_ids: Option<Vec<Snowflake>>,
        allowed_mentions: Option<Json<AllowedMentions>>,
        mention_author: Option<bool>,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            message
                .reply(content)
                .maybe_embeds(json(embeds))
                .files(files)
                .maybe_components(components)
                .maybe_sticker_ids(sticker_ids)
                .maybe_allowed_mentions(json(allowed_mentions))
                .maybe_mention_author(mention_author)
                .maybe_flags(flags)
                .maybe_tts(tts)
                .await
        })
    }

    /// |coro|
    ///
    /// Edits the message.
    /// Only the given parameters are changed.
    ///
    /// Parameters
    /// -----------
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
    #[pyo3(name = "edit", signature = (*, content = None, embeds = None, components = None, attachments = None, files = None, flags = None, allowed_mentions = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        content: Option<String>,
        embeds: Option<Json<Vec<Embed>>>,
        components: Option<Vec<crate::internal::models::Component>>,
        attachments: Option<Json<Vec<AttachmentRequest>>>,
        files: Option<Vec<PyFile>>,
        flags: Option<MessageFlags>,
        allowed_mentions: Option<Json<AllowedMentions>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        let files = self::files(files);
        awaitable(py, async move {
            message
                .edit()
                .maybe_content(content)
                .maybe_embeds(json(embeds))
                .maybe_components(components)
                .maybe_attachments(json(attachments))
                .files(files)
                .maybe_flags(flags)
                .maybe_allowed_mentions(json(allowed_mentions))
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the message.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the message failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(
            py,
            async move { message.delete().maybe_reason(reason).await },
        )
    }

    /// |coro|
    ///
    /// Pins the message.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Pinning the message failed.
    #[pyo3(name = "pin", signature = (*, reason = None))]
    fn py_pin<'py>(&self, py: Python<'py>, reason: Option<String>) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.pin().maybe_reason(reason).await })
    }

    /// |coro|
    ///
    /// Unpins the message.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Unpinning the message failed.
    #[pyo3(name = "unpin", signature = (*, reason = None))]
    fn py_unpin<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(
            py,
            async move { message.unpin().maybe_reason(reason).await },
        )
    }

    /// |coro|
    ///
    /// Adds a reaction to the message.
    ///
    /// Parameters
    /// -----------
    /// emoji: :class:`EmojiLike`
    ///     The emoji to use. This can be a Unicode emoji, a custom emoji string such as
    ///     ``<:name:id>``, or an :class:`Emoji`.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Adding the reaction failed.
    #[pyo3(name = "react")]
    fn py_react<'py>(&self, py: Python<'py>, emoji: EmojiArg) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.react(emoji.0).await })
    }

    /// |coro|
    ///
    /// Removes the client's own reaction from the message.
    ///
    /// Parameters
    /// -----------
    /// emoji: :class:`EmojiLike`
    ///     The emoji to use. This can be a Unicode emoji, a custom emoji string such as
    ///     ``<:name:id>``, or an :class:`Emoji`.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the reaction failed.
    #[pyo3(name = "unreact")]
    fn py_unreact<'py>(&self, py: Python<'py>, emoji: EmojiArg) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.unreact(emoji.0).await })
    }

    /// |coro|
    ///
    /// Removes a reaction of a user from the message.
    ///
    /// Parameters
    /// -----------
    /// emoji: :class:`EmojiLike`
    ///     The emoji to use. This can be a Unicode emoji, a custom emoji string such as
    ///     ``<:name:id>``, or an :class:`Emoji`.
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the reaction failed.
    #[pyo3(name = "remove_reaction")]
    fn py_remove_reaction<'py>(
        &self,
        py: Python<'py>,
        emoji: EmojiArg,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move {
            message.remove_reaction(emoji.0, user_id).await
        })
    }

    /// |coro|
    ///
    /// Removes every reaction from the message.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the reactions failed.
    #[pyo3(name = "clear_reactions")]
    fn py_clear_reactions<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.clear_reactions().await })
    }

    /// |coro|
    ///
    /// Removes every reaction for an emoji from the message.
    ///
    /// Parameters
    /// -----------
    /// emoji: :class:`EmojiLike`
    ///     The emoji to use. This can be a Unicode emoji, a custom emoji string such as
    ///     ``<:name:id>``, or an :class:`Emoji`.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the reactions failed.
    #[pyo3(name = "clear_reaction")]
    fn py_clear_reaction<'py>(
        &self,
        py: Python<'py>,
        emoji: EmojiArg,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.clear_reaction(emoji.0).await })
    }

    /// |coro|
    ///
    /// Fetches the users who reacted to the message with an emoji.
    ///
    /// Parameters
    /// -----------
    /// emoji: :class:`EmojiLike`
    ///     The emoji to use. This can be a Unicode emoji, a custom emoji string such as
    ///     ``<:name:id>``, or an :class:`Emoji`.
    /// kind: :class:`ReactionType` | :class:`int` | :data:`None`
    ///     The type of the reactions.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch users whose ID comes after this one.
    /// limit: :class:`int` | :data:`None`
    ///     The number of users to fetch, up to 100.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the users failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`User`]
    ///     The users that were found.
    #[pyo3(name = "reaction_users", signature = (emoji, *, kind = None, after = None, limit = None))]
    fn py_reaction_users<'py>(
        &self,
        py: Python<'py>,
        emoji: EmojiArg,
        kind: Option<ReactionType>,
        after: Option<Snowflake>,
        limit: Option<u8>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move {
            message
                .reaction_users(emoji.0)
                .maybe_kind(kind)
                .maybe_after(after)
                .maybe_limit(limit)
                .await
        })
    }

    /// |coro|
    ///
    /// Publishes the message to the channels that follow its announcement channel.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Publishing the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The published message.
    #[pyo3(name = "crosspost")]
    fn py_crosspost<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.crosspost().await })
    }

    /// |coro|
    ///
    /// Creates a thread from the message.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the thread.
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
    ///     Creating the thread failed.
    ///
    /// Returns
    /// --------
    /// :class:`Thread`
    ///     The created thread.
    #[pyo3(name = "create_thread", signature = (name, *, auto_archive_duration = None, rate_limit_per_user = None, reason = None))]
    fn py_create_thread<'py>(
        &self,
        py: Python<'py>,
        name: String,
        auto_archive_duration: Option<u32>,
        rate_limit_per_user: Option<u32>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move {
            message
                .create_thread(name)
                .maybe_auto_archive_duration(auto_archive_duration)
                .maybe_rate_limit_per_user(rate_limit_per_user)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the channel the message was sent in.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the channel failed.
    ///
    /// Returns
    /// --------
    /// :class:`Channel`
    ///     The message's channel.
    #[pyo3(name = "fetch_channel")]
    fn py_fetch_channel<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.fetch_channel().await })
    }

    /// |coro|
    ///
    /// Fetches the message again.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the message failed.
    ///
    /// Returns
    /// --------
    /// :class:`Message`
    ///     The message with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let message = self.clone();
        awaitable(py, async move { message.refresh().await })
    }
}

stubs! {
    "Message" => r#"
    async def reply(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        sticker_ids: Sequence[SnowflakeLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        mention_author: bool | None = None,
        flags: MessageFlags | int | None = None,
        tts: bool | None = None,
    ) -> Message: ...
    async def edit(
        self,
        *,
        content: str | None = None,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        attachments: Sequence[Attachment | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        flags: MessageFlags | int | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
    ) -> Message: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
    async def pin(self, *, reason: str | None = None) -> None: ...
    async def unpin(self, *, reason: str | None = None) -> None: ...
    async def react(self, emoji: EmojiLike) -> None: ...
    async def unreact(self, emoji: EmojiLike) -> None: ...
    async def remove_reaction(self, emoji: EmojiLike, user_id: SnowflakeLike) -> None: ...
    async def clear_reactions(self) -> None: ...
    async def clear_reaction(self, emoji: EmojiLike) -> None: ...
    async def reaction_users(self, emoji: EmojiLike, *, kind: ReactionType | int | None = None, after: SnowflakeLike | None = None, limit: int | None = None) -> list[User]: ...
    async def crosspost(self) -> Message: ...
    async def create_thread(self, name: str, *, auto_archive_duration: int | None = None, rate_limit_per_user: int | None = None, reason: str | None = None) -> Thread: ...
    async def fetch_channel(self) -> Channel: ...
    async def refresh(self) -> Message: ...
"#
}
