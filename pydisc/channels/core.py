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
from collections.abc import AsyncGenerator, Callable
from typing import TYPE_CHECKING, Any, overload

from pydisc.abc import Channel, Messageable, User, Snowflake, Connectable
from pydisc.enums import ChannelType, PermissionOverwriteType, try_enum
from pydisc.flags import ChannelFlags, Permissions
from pydisc.missing import MISSING, MissingOr
from pydisc.object import Object
from pydisc.overwrites import PermissionOverwrite
from pydisc.role import Role
from pydisc.utils import _get_snowflake, parse_time
from pydisc.member import Member
from pydisc.invite import Invite

if TYPE_CHECKING:
    from pydisc.cache._types import CacheProtocol
    from pydisc.guild import Guild
    from pydisc.message import Message
    from pydisc.scheduled_event import ScheduledEvent

    from .category import CategoryChannel

__all__ = (
    "PartialChannel",
    "GuildChannel",
)


class PartialChannel(Channel):
    """Represents a partial channel."""

    id: int
    """The ID of this channel."""
    guild_id: int | None
    """The guild ID the channel is from."""
    _type: ChannelType
    name: str
    """The name of this channel."""

    def __init__(self, data: dict[str, Any], cache: CacheProtocol) -> None:
        self._cache: CacheProtocol = cache
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        self.id = int(data["id"])
        self.guild_id = _get_snowflake("guild_id", data)
        self._type = try_enum(ChannelType, data["type"])
        self.name = data["name"]

    @property
    def type(self) -> ChannelType:
        """The type of this channel."""
        return self._type

    @property
    def guild(self) -> Guild | None:
        """The guild this channel belongs to."""
        return self._cache.get_guild(self.guild_id)

    @property
    def cached(self) -> Channel | None:
        """Returns the cached version of this channel."""
        return self._cache.get_channel(self.id)


class GuildChannel(PartialChannel):
    """A protocol that abstracts out :class:`Guild`-bound channels."""

    topic: str | None
    """The topic of this channel."""
    nsfw: bool
    """Whether this channel is marked as NSFW."""
    slowmode_delay: int | None
    """The amount of seconds users must wait to send another message.

    This is treated as disabled when its value is ``None`` or ``0``.
    """
    last_pinned_at: datetime.datetime | None
    """The timestamp of when the last message was pinned."""
    position: int
    """The position of this channel in the guild."""
    _overwrites: list[PermissionOverwrite]
    _flags: int
    last_message_id: int | None
    """The last message that was created in this channel.

    On forum like channels, this points to the last thread created in it,
    and points to the starter message of that thread.

    This may point to an invalid or deleted message.
    """
    message_count: int
    """The count of messages sent in this channel."""
    total_message_sent: int
    """The total amount of messages sent in this channel. Unlike :attr:`message_count`, this
    does not decrement when a message is deleted.
    """
    parent_id: int | None
    """The ID of the parent of this channel."""

    if TYPE_CHECKING:
        guild_id: int

    def __init__(self, data: dict[str, Any], cache: CacheProtocol) -> None:
        self._cache: CacheProtocol = cache
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        super()._update(data)
        self.topic = data.get("topic")
        self.nsfw = data.get("nsfw", False)
        self.slowmode_delay = data.get("rate_limit_per_user")
        self.last_pinned_at = parse_time(data.get("last_pin_timestamp"))
        self._overwrites = PermissionOverwrite.from_dict_array(
            data.get("permission_overwrites", []),
            self.guild_id,
        )
        self._flags = data.get("flags", 0)
        self.last_message_id = _get_snowflake("last_message_id", data)
        self.position = data["position"]
        self.message_count = data.get("message_count", 0)
        self.total_message_sent = data.get("total_message_sent", 0)
        self.parent_id = _get_snowflake("parent_id", data)

    @property
    def flags(self) -> ChannelFlags:
        """The flags of this channel."""
        return ChannelFlags(self._flags)

    @property
    def parent(self) -> CategoryChannel | None:
        """Returns the parent of this channel, if applicable."""
        return self._cache.get_channel(self.parent_id)  # pyright: ignore[reportReturnType]

    @property
    def last_message(self) -> Message | None:
        """The cached message from :attr:`last_message_id`."""
        return self._cache.get_message(self.last_message_id)

    @property
    def overwrites(self) -> dict[Object | Role | User, PermissionOverwrite]:
        """Returns a mapping of {Snowflake: PermissionOverwrite} denoting the available
        overwrites of this channel.
        """
        ret: dict[Object | Role | User, PermissionOverwrite] = {}

        get_role: Callable[[int], Snowflake | None] = (
            self.guild.get_role
            if self.guild
            else (lambda rid: Object(id=rid, type=Role))
        )
        get_member: Callable[[int], Snowflake | None] = (
            self.guild.get_member
            if self.guild
            else (lambda mid: Object(id=mid, type=User))
        )

        for ow in self._overwrites:
            target = None
            ttype = Role if ow.is_role() else User

            if ow.is_role():
                target = get_role(ow.id)
            elif ow.is_member():
                target = get_member(ow.id)

            if target is None:
                target = Object(id=ow.id, type=ttype)

            ret[target] = ow  # type: ignore
        return ret

    def overwrites_for(self, obj: Role | User | Member | Object) -> PermissionOverwrite:
        """Returns this channel-specific overwrites for the provided object."""

        pred: Callable[[PermissionOverwrite], bool]

        if isinstance(obj, User) or (
            isinstance(obj, Object) and issubclass(obj.type, User)
        ):
            pred = lambda p: p.is_member()
            typ = PermissionOverwriteType.member
        elif isinstance(obj, Role) or (
            isinstance(obj, Object) and issubclass(obj.type, Role)
        ):
            pred = lambda p: p.is_role()
            typ = PermissionOverwriteType.role
        else:
            pred = lambda p: True
            typ = PermissionOverwriteType("unknown")

        for ow in filter(pred, self._overwrites):
            if ow.id == obj.id:
                return ow
        return PermissionOverwrite(
            id=obj.id,
            type=typ,
            allow=Permissions(0),
            deny=Permissions(0),
        )

    def can_send_messages(self) -> bool:
        """Whether the current user can send messages in this channel."""
        if self.guild is not None:
            me = self.guild.me
        else:
            me = Object(id=self._cache.client.user.id, type=User)

        if me is None:
            return True  # we can't make sure if it has permissions if it is not cached
        permissions = self.overwrites_for(me)
        return Permissions.send_messages in permissions.allow

    async def set_overwrites_for(
        self,
        obj: User | Member | Role | Object,
        *,
        allow: Permissions | None = None,
        deny: Permissions | None = None,
        reason: str | None = None,
    ) -> None:
        """Updates an object's permissions in this channel."""

        allow = allow or Permissions(0)
        deny = deny or Permissions(0)

        typ = type(obj)

        if isinstance(obj, Object):
            if obj.type is Object:
                raise TypeError("Object must have the type parameter set to any valid abc.User, Member, or Role")
            typ = obj.type

        if issubclass(typ, (User, Member)):
            ow = PermissionOverwrite.from_member(obj.id, allow=allow, deny=deny)
        elif issubclass(typ, Role):
            ow = PermissionOverwrite.from_role(obj.id, allow=allow, deny=deny)
        else:
            raise TypeError(f"{typ} is not a valid overwrite type")

        cache = self._cache
        client = cache.client
        http = client.http

        pd = ow.to_dict()
        pd.pop("id", None)
        await http.edit_channel_permissions(self.id, obj.id, pd, reason=reason)

    async def delete_overwrite(self, obj: User | Member | Role | Object, /, *, reason: str | None = None) -> None:
        """Deletes an object overwrites on this channel."""

        cache = self._cache
        client = cache.client
        http = client.http
        await http.delete_channel_permission(self.id, obj.id, reason=reason)

    async def invites(self) -> AsyncGenerator[Invite]:
        """A generator that yields the invites of this channel."""

        cache = self._cache
        client = cache.client
        http = client.http
        batch = await http.get_channel_invites(self.id)

        for inv in batch:
            yield Invite(inv, cache)

    @overload
    async def create_invite(
        self,
        *,
        max_age: MissingOr[int] = ...,
        max_uses: MissingOr[int] = ...,
        temporary: MissingOr[bool] = ...,
        unique: MissingOr[bool] = ...,
    ) -> Invite: ...

    @overload
    async def create_invite(
        self,
        *,
        max_age: MissingOr[int] = ...,
        max_uses: MissingOr[int] = ...,
        temporary: MissingOr[bool] = ...,
        unique: MissingOr[bool] = ...,
        target_user_stream: int,
    ) -> Invite: ...

    @overload
    async def create_invite(
        self,
        *,
        max_age: MissingOr[int] = ...,
        max_uses: MissingOr[int] = ...,
        temporary: MissingOr[bool] = ...,
        unique: MissingOr[bool] = ...,
        target_application_id: int,
    ) -> Invite: ...

    async def create_invite(
        self,
        *,
        max_age: MissingOr[int] = MISSING,
        max_uses: MissingOr[int] = MISSING,
        temporary: MissingOr[bool] = MISSING,
        unique: MissingOr[bool] = MISSING,
        target_user_stream: MissingOr[int] = MISSING,
        target_application_id: MissingOr[int] = MISSING,
        reason: str | None = None,
    ) -> Invite:
        """Creates an invite for this channel.

        You must have :attr:`Permissions.create_instant_invite` in order to do this.
        """

        if target_user_stream is not MISSING and target_application_id is not MISSING:
            raise TypeError("can not mix target_user_stream and target_application_id")

        payload: dict[str, Any] = {}

        if max_age is not MISSING:
            payload["max_age"] = max_age
        if max_uses is not MISSING:
            payload["max_uses"] = max_uses
        if temporary is not MISSING:
            payload["temporary"] = temporary
        if unique is not MISSING:
            payload["unique"] = unique
        if target_user_stream is not MISSING:
            payload["target_type"] = 1
            payload["target_user_id"] = target_user_stream
        if target_application_id is not MISSING:
            payload["target_type"] = 2
            payload["target_application_id"] = target_application_id

        cache = self._cache
        client = cache.client
        http = client.http
        data = await http.create_channel_invite(self.id, payload, reason=reason)
        return Invite(data, cache)


class ConnectableGuildChannel(GuildChannel, Connectable, Messageable):
    """Represents a connectable voice guild channel."""

    def __init__(self, data: dict[str, Any], cache: CacheProtocol) -> None:
        self._cache = cache
        self._update(data)

    async def _get_channel(self) -> ConnectableGuildChannel:
        return self

    def _update(self, data: dict[str, Any]) -> None:
        GuildChannel._update(self, data)
        Connectable._update(self, data)

    @property
    def members(self) -> list[Member]:
        """Returns the members connected to this channel."""
        if not self.guild:
            return []

        ret: list[Member] = []
        for member, state in self.guild._voice_states_.items():
            if state.channel_id != self.id:
                continue
            cached = self.guild.get_member(member)
            if cached:
                ret.append(cached)
        return ret

    @property
    def scheduled_events(self) -> list[ScheduledEvent]:
        """Returns the scheduled events on this channel."""
        if not self.guild:
            return []
        return [event for event in self.guild._events_.values() if event.channel_id == self.id]

    def overwrites_for(self, obj: Role | User | Member | Object) -> PermissionOverwrite:
        base = super().overwrites_for(obj)
