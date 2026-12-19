"""The channel types."""

from __future__ import annotations

from typing import TYPE_CHECKING, Literal

from ._rcrd import Channel as Channel
from ._rcrd import _register_channel_types
from .enums import ChannelType
from .protocols import Messageable, MessageSource, Postable

__all__ = (
    "AnnouncementChannel",
    "AnnouncementThread",
    "CategoryChannel",
    "Channel",
    "DMChannel",
    "DirectoryChannel",
    "ForumChannel",
    "GroupDMChannel",
    "GuildChannel",
    "MediaChannel",
    "PrivateChannel",
    "PrivateThread",
    "PublicThread",
    "StageChannel",
    "TextChannel",
    "Thread",
    "UnknownChannel",
    "VoiceChannel",
)


class GuildChannel(Channel):
    """Represents a channel in a guild.

    This is the base class of every guild channel.
    """

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""
    fetch_webhooks = Channel._fetch_webhooks
    """Fetches the webhooks of the channel."""
    fetch_invites = Channel._fetch_invites
    """Fetches the active invites of the channel."""
    permissions_for = Channel._permissions_for
    """Fetches the permissions of a member in the channel."""
    create_webhook = Channel._create_webhook
    """Creates a webhook in the channel."""
    create_invite = Channel._create_invite
    """Creates an invite to the channel."""
    set_permissions = Channel._set_permissions
    """Sets the permission overwrite of a role or member in the channel."""
    delete_permissions = Channel._delete_permissions
    """Deletes the permission overwrite of a role or member in the channel."""


class _MessageChannel(Channel, Messageable, MessageSource):
    """The base class of channels that contain messages."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""
    send = Channel._send
    """Sends a message to the channel."""
    history = Channel._history
    """Fetches the message history of the channel."""
    fetch_message = Channel._fetch_message
    """Fetches a message from the channel."""
    typing = Channel._typing
    """Shows a typing indicator in the channel."""
    fetch_pins = Channel._fetch_pins
    """Fetches the pinned messages of the channel."""


class PrivateChannel(_MessageChannel):
    """Represents a direct message channel.

    This is the base class of :class:`DMChannel` and :class:`GroupDMChannel`.
    """

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""


class _GuildMessageChannel(GuildChannel, _MessageChannel):
    """The base class of guild channels that contain messages."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""
    delete_messages = Channel._delete_messages
    """Deletes multiple messages at once."""


class _VoiceChannel(_GuildMessageChannel):
    """The base class of voice and stage channels."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""
    if hasattr(Channel, "_connect_voice"):
        connect = Channel._connect_voice
        """Connects to the voice channel."""


class _PostChannel(GuildChannel, Postable):
    """The base class of channels that contain posts."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""
    create_post = Channel._create_post
    """Creates a post in the channel."""


class Thread(_GuildMessageChannel):
    """Represents a thread. Posts in forum and media channels are also threads."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""
    join_thread = Channel._join_thread
    """Joins the thread."""
    leave_thread = Channel._leave_thread
    """Leaves the thread."""
    add_thread_member = Channel._add_thread_member
    """Adds a user to the thread."""
    remove_thread_member = Channel._remove_thread_member
    """Removes a user from the thread."""
    fetch_thread_members = Channel._fetch_thread_members
    """Fetches the members of the thread."""


class TextChannel(_GuildMessageChannel):
    """Represents a text channel in a guild."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_TEXT]:
            """:class:`ChannelType`: The channel's type."""
            ...

    create_thread = Channel._create_thread
    """Creates a thread in the channel without a starter message."""


class DMChannel(PrivateChannel):
    """Represents a direct message channel between two users."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.DM]:
            """:class:`ChannelType`: The channel's type."""
            ...


class VoiceChannel(_VoiceChannel):
    """Represents a voice channel in a guild."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_VOICE]:
            """:class:`ChannelType`: The channel's type."""
            ...

    set_voice_status = Channel._set_voice_status
    """Sets the status of the voice channel."""


class GroupDMChannel(PrivateChannel):
    """Represents a direct message channel between multiple users."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GROUP_DM]:
            """:class:`ChannelType`: The channel's type."""
            ...


class CategoryChannel(GuildChannel):
    """Represents a category that contains other channels."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_CATEGORY]:
            """:class:`ChannelType`: The channel's type."""
            ...


class AnnouncementChannel(_GuildMessageChannel):
    """Represents a channel whose messages can be published to the channels that follow it."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_ANNOUNCEMENT]:
            """:class:`ChannelType`: The channel's type."""
            ...

    create_thread = Channel._create_thread
    """Creates a thread in the channel without a starter message."""
    follow = Channel._follow
    """Follows the channel, so that its messages are sent to another channel."""


class AnnouncementThread(Thread):
    """Represents a thread in an announcement channel."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.ANNOUNCEMENT_THREAD]:
            """:class:`ChannelType`: The channel's type."""
            ...


class PublicThread(Thread):
    """Represents a thread that is visible to everyone who can view its parent channel."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.PUBLIC_THREAD]:
            """:class:`ChannelType`: The channel's type."""
            ...


class PrivateThread(Thread):
    """Represents a thread that is only visible to its members and to moderators."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.PRIVATE_THREAD]:
            """:class:`ChannelType`: The channel's type."""
            ...


class StageChannel(_VoiceChannel):
    """Represents a voice channel with speakers and an audience."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_STAGE_VOICE]:
            """:class:`ChannelType`: The channel's type."""
            ...


class DirectoryChannel(GuildChannel):
    """Represents a channel in a hub that lists its guilds."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_DIRECTORY]:
            """:class:`ChannelType`: The channel's type."""
            ...


class ForumChannel(_PostChannel):
    """Represents a channel that only contains posts."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_FORUM]:
            """:class:`ChannelType`: The channel's type."""
            ...


class MediaChannel(_PostChannel):
    """Represents a channel that only contains posts with media."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""

    if TYPE_CHECKING:

        @property
        def kind(self) -> Literal[ChannelType.GUILD_MEDIA]:
            """:class:`ChannelType`: The channel's type."""
            ...


class UnknownChannel(Channel):
    """Represents a channel with a type that is not recognised by the library."""

    __slots__ = ()
    """Prevents the channel subclass from adding instance attributes."""


CHANNEL_CLASSES: dict[int, type[Channel]] = {
    ChannelType.GUILD_TEXT: TextChannel,
    ChannelType.DM: DMChannel,
    ChannelType.GUILD_VOICE: VoiceChannel,
    ChannelType.GROUP_DM: GroupDMChannel,
    ChannelType.GUILD_CATEGORY: CategoryChannel,
    ChannelType.GUILD_ANNOUNCEMENT: AnnouncementChannel,
    ChannelType.ANNOUNCEMENT_THREAD: AnnouncementThread,
    ChannelType.PUBLIC_THREAD: PublicThread,
    ChannelType.PRIVATE_THREAD: PrivateThread,
    ChannelType.GUILD_STAGE_VOICE: StageChannel,
    ChannelType.GUILD_DIRECTORY: DirectoryChannel,
    ChannelType.GUILD_FORUM: ForumChannel,
    ChannelType.GUILD_MEDIA: MediaChannel,
    -1: UnknownChannel,
}
"""The channel classes, mapped by channel type. Unrecognised types use the class of ``-1``."""

_register_channel_types(CHANNEL_CLASSES)
