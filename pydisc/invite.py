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
from typing import TYPE_CHECKING, Any

from .utils import parse_time
from .scheduled_event import ScheduledEvent
from .guild import PartialGuild
from .enums import InviteTargetType, InviteType, try_enum
from .user import User
from .application_info import ApplicationInfo
from .flags import InviteFlags

if TYPE_CHECKING:
    from .channels.core import PartialChannel
    from .cache._types import CacheProtocol


class Invite:
    """Represents an invite."""

    type: InviteType
    """The invite type."""
    code: str
    """The invite code (unique ID)."""
    guild: PartialGuild | None
    """The guild this invite is for, or ``None``."""
    channel: PartialChannel | None
    """The channel this invite is for."""
    inviter: User | None
    """The user who created the invite."""
    target_type: InviteTargetType | None
    """The target type this invite is for, if is for a voice channel."""
    target_user: User | None
    """The user whose stream to display for this voice channel stream invite."""
    target_application: ApplicationInfo | None
    """The embdedded application the invite points to."""
    approximate_presence_count: int | None
    """The approximate count of online members, if fetched with ``with_counts`` as ``True``."""
    approximate_member_count: int | None
    """The approximate count of total members, if fetched with ``with_counts`` as ``True``."""
    expires_at: datetime.datetime | None
    """The expiration date of this invite."""
    scheduled_event: ScheduledEvent | None
    """The scheduled event data, if applicable."""
    _flags: int

    def __init__(self, data: dict[str, Any], cache: CacheProtocol) -> None:
        self._cache: CacheProtocol = cache
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        self.type = try_enum(InviteType, data["type"])
        self.code = data["code"]
        self.guild = PartialGuild.from_dict(data.get("guild"), self._cache)

        from pydisc.channels.factory import channel_factory
        self.channel = channel_factory(data.get("channel"), self.guild, self._cache)

        self.inviter = User.from_dict(data.get("inviter"), self._cache)

        self.target_type = try_enum(InviteTargetType, ttype) if (ttype := data.get("target_type")) is not None else None
        self.target_user = User.from_dict(data.get("target_user"), self._cache)
        self.target_application = ApplicationInfo.from_dict(data.get("target_application"), self._cache)

        self.approximate_presence_count = data.get("approximate_presence_count")
        self.approximate_member_count = data.get("approximate_member_count")

        self.expires_at = parse_time(data.get("expires_at"))

        self.scheduled_event = ScheduledEvent.from_dict(data.get("guild_scheduled_event"), self._cache)

        self._flags = data.get("flags", 0)

    @property
    def flags(self) -> InviteFlags:
        """Returns the invite flags."""
        return InviteFlags(self._flags)

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None, cache: CacheProtocol) -> Invite | None:
        if data is None:
            return None
        return Invite(data, cache)

    async def delete(self, *, reason: str | None = None) -> None:
        """Deletes this invite.

        This is a shortcut for :meth:`Client.delete_invite` passing this invite.
        """
        cache = self._cache
        client = cache.client
        await client.delete_invite(self.code, reason=reason)
