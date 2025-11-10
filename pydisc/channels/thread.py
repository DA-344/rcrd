"""
The MIT License (MIT)

Copyright (c) 2025-present Developer Anonymous

Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the "Software"),
to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""
from __future__ import annotations

import datetime
from typing import TYPE_CHECKING, Any, Literal

from pydisc.abc import Messageable, Channel, Snowflake
from pydisc.enums import ChannelType, try_enum
from pydisc.flags import ChannelFlags
from pydisc.utils import _get_snowflake, parse_time

if TYPE_CHECKING:
    from pydisc.cache._types import CacheProtocol

ThreadAutoArchiveDuration = Literal[60, 1440, 4320, 10080]
"""Represents a thread's delay in minutes to be archived after no activity."""


class Thread(Channel, Messageable):
    """Represents a channel's thread."""

    id: int
    """The ID of this thread."""
    _type: ChannelType
    guild_id: int | None
    """The guild ID this thread belongs to."""
    parent_id: int
    """The channel ID this thread belongs to."""
    name: str
    """The name of this thread."""
    owner_id: int
    """The ID of the user that created this thread."""
    slowmode_delay: int | None
    """The amount of seconds users must wait to send another message.

    This is treated as disabled when its value is ``None`` or ``0``.
    """
    message_count: int
    """An estimate message count on this thread."""
    total_message_sent: int
    """The total amount of message sent in this channel. Unlike :attr:`message_count`, this
    does not decrement when a message is deleted.
    """
    _flags: int
    last_pinned_at: datetime.datetime | None
    """The timestamp of when the last message was pinned."""
    member_count: int
    """The approximate count of users in a thread."""
    metadata: ThreadMetadata | None

    def __init__(self, data: dict[str, Any], cache: CacheProtocol, parent: Channel | None) -> None:
        self._cache: CacheProtocol = cache
        self._parent: Channel | None = parent
        self._members_: dict[int, ThreadMember] = {}
        self._update(data)

    @property
    def parent(self) -> Channel | None:
        """Returns the parent of this channel."""
        if self._parent is not None:
            return self._parent
        return self._cache.get_channel(self.parent_id)

    @property
    def flags(self) -> ChannelFlags:
        """The flags of this thread."""
        return ChannelFlags(self._flags)

    def _update(self, data: dict[str, Any]) -> None:
        self.id = int(data["id"])
        self._type = try_enum(ChannelType, data["type"])
        self.guild_id = _get_snowflake("guild_id", data)
        self.parent_id = int(data["parent_id"])
        self.name = data["name"]
        self.owner_id = int(data["owner_id"])
        self.slowmode_delay = data.get("rate_limit_per_user")
        self.message_count = data.get("message_count", 0)
        self.total_message_sent = data.get("total_message_sent", 0)
        self._flags = data.get("flags", 0)
        self.last_pinned_at = parse_time(data.get("last_pin_timestamp"))
        self.member_count = data["member_count"]
        self.metadata = ThreadMetadata.from_dict(data.get("thread_metadata"))

        member = data.get("member")
        if member:
            self._members_[self._cache.client.user.id] = ThreadMember(member, self)

    async def _get_channel(self) -> Snowflake:
        return self

    @property
    def members(self) -> list[ThreadMember]:
        """Returns the members in this thread."""
        return list(self._members_.values())

    def get_member(self, id: int, /) -> ThreadMember | None:
        """Gets a member in this thread."""
        return self._members_.get(id)

    @property
    def me(self) -> ThreadMember | None:
        """Returns the current thread member of this thread."""
        return self._members_.get(self._cache.client.user.id)  # pyright: ignore[reportOptionalMemberAccess]

    @property
    def type(self) -> Literal[ChannelType.public_thread, ChannelType.private_thread, ChannelType.announcement_thread]:
        """The type of this thread."""
        return self._type  # pyright: ignore[reportReturnType]

    def is_locked(self) -> bool:
        """Whether this thread is locked."""
        if self.metadata:
            return self.metadata.locked
        return False

    def is_archived(self) -> bool:
        """Whether this thread is archived."""
        if self.metadata:
            return self.metadata.archived
        return False

    @property
    def created_at(self) -> datetime.datetime | None:
        """When this thread was created.

        If :attr:`metadata` is not available, this is ``None``..
        """
        if self.metadata:
            return self.metadata.created_at

    @property
    def nsfw(self) -> bool:
        """Whether this thread is NSFW flagged."""
        return getattr(self.parent, "nsfw", False)


class ThreadMetadata:
    """Represents the metadata of a thread."""

    archived: bool
    """Whether the thread is archived."""
    auto_archive_duration: ThreadAutoArchiveDuration
    """The minutes of inactivity allowed in the thread before automatically archiving it."""
    archived_at: datetime.datetime | None
    """The timestamp of when this thread was archived."""
    locked: bool
    """Whether the thread is locked."""
    invitable: bool
    """Whether non-moderators can add other non-moderator members into the thread."""
    created_at: datetime.datetime | None
    """When the thread was created."""

    def __init__(self, data: dict[str, Any]) -> None:
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        self.archived = data["archived"]
        self.auto_archive_duration = data["auto_archive_duration"]
        self.locked = data["locked"]
        self.invitable = data.get("invitable", True)
        self.created_at = parse_time(data.get("create_timestamp"))

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None) -> ThreadMetadata | None:
        if data is None:
            return None
        return ThreadMetadata(data)


class ThreadMember:
    """Represents a thread member."""

    parent: Thread
    """The parent this thread member is from."""
    id: int
    """The ID of the member this thread member points to."""
    thread_id: int
    """The thread ID this member is from."""
    joined_at: datetime.datetime
    """When the member joined the thread."""
    flags: int
    """The flags of this member on the thread."""

    def __init__(self, data: dict[str, Any], parent: Thread) -> None:
        self._cache: CacheProtocol = parent._cache
        self.parent = parent
        self._update(data)

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None, parent: Thread) -> ThreadMember | None:
        if data is None:
            return None
        return ThreadMember(data, parent)

    def _update(self, data: dict[str, Any]) -> None:
        uid = data.get("user_id")
        if uid:
            self.id = int(uid)
        else:
            self.id = self._cache.client.user.id

        tid = data.get("id")
        if tid:
            self.thread_id = int(tid)
        else:
            self.thread_id = self.parent.id

        self.joined_at = parse_time(data["join_timestamp"])
        self.flags = data.get("flags", 0)

    @property
    def thread(self) -> Thread:
        """An alias for :attr:`parent`."""
        return self.parent
