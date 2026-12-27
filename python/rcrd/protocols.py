"""The protocols implemented by the library's objects."""

from __future__ import annotations

from collections.abc import Awaitable, Hashable, Mapping, Sequence
from typing import TYPE_CHECKING, Any, Protocol, overload, runtime_checkable

from ._component_types import MessageComponent, MessageComponentLike, ModalComponent
from ._rcrd import Embed, File, Message
from .enums import MessageFlags

if TYPE_CHECKING:
    from ._rcrd import VoiceConnection
    from .channels import PublicThread
    from .voice import VoiceProtocol

__all__ = (
    "ComponentContainer",
    "Connectable",
    "Hashable",
    "Mentionable",
    "MessageSource",
    "Messageable",
    "Postable",
    "Refreshable",
    "Snowflake",
    "SnowflakeLike",
)


class _HasId(Protocol):
    __slots__ = ()

    @property
    def id(self) -> int:
        """:class:`int`: The object's ID."""
        ...


@runtime_checkable
class Snowflake(_HasId, Protocol):
    """A protocol for Discord objects, all of which have an ID."""

    __slots__ = ()


# This is not a `type` alias, so that it can be used with isinstance.
SnowflakeLike = int | str | Snowflake
"""An ID, given as an integer, a string or a :class:`Snowflake`."""


@runtime_checkable
class Mentionable(Protocol):
    """A protocol for objects that can be mentioned in a message."""

    __slots__ = ()

    @property
    def mention(self) -> str | None:
        """:class:`str` | :data:`None`: The string used to mention the object, if it can be mentioned."""
        ...


@runtime_checkable
class Refreshable[ModelT](Protocol):
    """A protocol for objects that can be fetched again."""

    __slots__ = ()

    def refresh(self) -> Awaitable[ModelT]:
        """Fetches the object again.

        Raises
        -------
        HTTPException
            Fetching the object failed.

        Returns
        --------
        Awaitable[ModelT]
            The object with up-to-date data.
        """
        ...


class _CanSend(Protocol):
    __slots__ = ()

    def send(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        flags: MessageFlags | int | None = None,
    ) -> Awaitable[Message]:
        """Sends a message.

        Parameters
        -----------
        content: :class:`str`
            The content of the message.
        embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
            The embeds to send with the message.
        files: Sequence[:class:`File`] | :data:`None`
            The files to upload with the message.
        components: Sequence[:class:`MessageComponentLike`] | :data:`None`
            The components to send with the message.
        allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
            The mentions that are allowed to notify users.
        flags: :class:`MessageFlags` | :class:`int` | :data:`None`
            The flags to set on the message.

        Raises
        -------
        HTTPException
            Sending the message failed.

        Returns
        --------
        Awaitable[:class:`Message`]
            The message that was sent.
        """
        ...


@runtime_checkable
class Messageable(_CanSend, Protocol):
    """A protocol for objects that messages can be sent to, such as channels, users and webhooks."""

    __slots__ = ()


class _CanFetchMessage(Protocol):
    __slots__ = ()

    def fetch_message(self, message_id: SnowflakeLike) -> Awaitable[Message]:
        """Fetches a message.

        Parameters
        -----------
        message_id: :class:`SnowflakeLike`
            The ID of the message.

        Raises
        -------
        HTTPException
            Fetching the message failed.

        Returns
        --------
        Awaitable[:class:`Message`]
            The requested message.
        """
        ...


@runtime_checkable
class MessageSource(_CanFetchMessage, Protocol):
    """A protocol for objects that messages can be fetched from, such as channels and webhooks."""

    __slots__ = ()


@runtime_checkable
class ComponentContainer(Protocol):
    """A protocol for components that contain other components."""

    __slots__ = ()

    @property
    def children(self) -> Sequence[MessageComponent | ModalComponent | dict[str, Any]]:
        """Sequence[:class:`MessageComponent` | :class:`ModalComponent` | dict[:class:`str`, Any]]:
        The components that are directly inside the component.
        """
        ...


@runtime_checkable
class Connectable(Protocol):
    """A protocol for channels that can be connected to, which are voice and stage channels."""

    __slots__ = ()

    @overload
    def connect(
        self,
        *,
        cls: None = None,
        self_mute: bool = False,
        self_deaf: bool = False,
        receive_audio: bool = False,
        e2ee: bool = True,
    ) -> Awaitable[VoiceConnection]: ...

    @overload
    def connect[VoiceT: VoiceConnection | VoiceProtocol](
        self,
        *,
        cls: type[VoiceT],
        self_mute: bool = False,
        self_deaf: bool = False,
        receive_audio: bool = False,
        e2ee: bool = True,
    ) -> Awaitable[VoiceT]: ...

    def connect(
        self,
        *,
        cls: type[Any] | None = None,
        self_mute: bool = False,
        self_deaf: bool = False,
        receive_audio: bool = False,
        e2ee: bool = True,
    ) -> Awaitable[Any]:
        """Connects to the voice channel.

        Parameters
        -----------
        cls: type[:class:`VoiceConnection` | :class:`VoiceProtocol`] | :data:`None`
            The class of the voice connection. Defaults to :class:`VoiceConnection`.
        self_mute: :class:`bool`
            Whether to join with the client muted.
        self_deaf: :class:`bool`
            Whether to join with the client deafened.
        receive_audio: :class:`bool`
            Whether to receive the audio of other users. A :class:`VoiceProtocol` does not use this.
        e2ee: :class:`bool`
            Whether to use end-to-end encryption. A :class:`VoiceProtocol` does not use this.

        Raises
        -------
        GatewayException
            Connecting to the voice channel failed.

        Returns
        --------
        Awaitable[:class:`VoiceConnection` | :class:`VoiceProtocol`]
            The established voice connection, which is an instance of ``cls``.
        """
        ...


@runtime_checkable
class Postable(Protocol):
    """A protocol for channels that contain posts, which are forum and media channels."""

    __slots__ = ()

    def create_post(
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
    ) -> Awaitable[PublicThread]:
        """Creates a post.

        Parameters
        -----------
        name: :class:`str`
            The title of the post.
        content: :class:`str`
            The content of the message.
        embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
            The embeds to send with the message.
        files: Sequence[:class:`File`] | :data:`None`
            The files to upload with the message.
        components: Sequence[:class:`MessageComponentLike`] | :data:`None`
            The components to send with the message.
        allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
            The mentions that are allowed to notify users.
        flags: :class:`MessageFlags` | :class:`int` | :data:`None`
            The flags to set on the message.
        applied_tags: Sequence[:class:`SnowflakeLike`] | :data:`None`
            The tags to apply to the post.
        auto_archive_duration: :class:`int` | :data:`None`
            The number of minutes of inactivity after which the thread is archived.
        rate_limit_per_user: :class:`int` | :data:`None`
            The number of seconds a user has to wait between messages.
        reason: :class:`str` | :data:`None`
            The reason for doing this action. Shows up on the audit log.

        Raises
        -------
        HTTPException
            Creating the post failed.

        Returns
        --------
        Awaitable[:class:`PublicThread`]
            The thread of the created post.
        """
        ...
