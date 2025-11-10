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

from collections.abc import AsyncGenerator, Callable, Coroutine
import datetime
from functools import partial
from typing import TYPE_CHECKING, Any, Literal

from pydisc.abc import Messageable, Snowflake
from pydisc.enums import ChannelType, try_enum
from pydisc.missing import MissingOr, MISSING
from pydisc.object import Object
from pydisc.utils import _get_snowflake

from .core import GuildChannel
from .thread import Thread, ThreadAutoArchiveDuration, ThreadMember

if TYPE_CHECKING:
    from pydisc.message import Message
    from pydisc.cache._types import CacheProtocol



class FollowedChannel:
    """Represents a followed channel response from :meth:`TextChannel.follow_to`."""

    channel_id: int
    """The source channel ID."""
    webhook_id: int
    """The created target webhook ID."""

    def __init__(self, data: dict[str, Any]) -> None:
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        self.channel_id = int(data["channel_id"])
        self.webhook_id = int(data["webhook_id"])


class TextChannel(GuildChannel, Messageable):
    """Represents a :class:`pydisc.Guild` text :class:`pydisc.abc.Channel`.

    This inherits from :class:`pydisc.GuildChannel`.
    """

    category_id: int | None
    """The category ID this text channel belongs to."""
    position: int
    """The position of this channel in the guild."""

    def __init__(self, data: dict[str, Any], cache: CacheProtocol) -> None:
        self._cache: CacheProtocol = cache
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        super()._update(data)

        self.category_id = _get_snowflake("parent_id", data)
        self.position = data["position"]

    async def _get_channel(self) -> Snowflake:
        return self

    @property
    def type(self) -> Literal[ChannelType.text, ChannelType.announcement]:
        return self._type  # pyright: ignore[reportReturnType]

    def is_news(self) -> bool:
        """Whether this channel is a news channel."""
        return self.type is ChannelType.announcement

    async def create_thread(
        self,
        *,
        name: str,
        type: ChannelType = ChannelType.private_thread,
        auto_archive_duration: MissingOr[ThreadAutoArchiveDuration] = MISSING,
        invitable: MissingOr[bool] = MISSING,
        slowmode_delay: MissingOr[int | None] = MISSING,
        message: Snowflake | None = None,
        reason: str | None = None,
    ) -> Thread:
        """Creates a thread, optionally from a message.

        If a thread is created with a message, you can not set the ``type`` or ``invitable`` parameters.
        """

        cache = self._cache
        client = cache.client
        http = client.http

        payload: dict[str, Any] = {
            "name": name,
        }

        if auto_archive_duration is not MISSING:
            payload["auto_archive_duration"] = auto_archive_duration
        if slowmode_delay is not MISSING:
            payload["rate_limit_per_user"] = slowmode_delay

        if message is None:
            payload["type"] = type.value
            if invitable is not MISSING:
                payload["invitable"] = invitable

            coro = http.start_thread_without_message(self.id, payload, reason=reason)
        else:
            coro = http.start_thread_with_message(self.id, message.id, payload, reason=reason)

        data = await coro
        return Thread(data, cache, self)

    async def follow_to(self, destination: Snowflake, *, reason: str | None = None) -> FollowedChannel:
        """Follows a channel.

        This can only be performed if :attr:`type` is :attr:`ChannelType.announcement`.
        """

        http = self._cache.client.http
        data = await http.follow_announcement_channel(self.id, destination.id, reason=reason)
        return FollowedChannel(data)

    async def _list_threads(
        self,
        route: Callable[..., Coroutine[None, None, dict[str, Any]]],
        *,
        newest_first: bool = False,
        before: Snowflake | datetime.datetime | None = None,
        limit: int | None = None,
    ) -> AsyncGenerator[Thread]:
        if isinstance(before, Snowflake):
            before = before.created_at

        while True:
            data = await route(self.id, before=before, limit=limit)

            mapped_threads = list(map(partial(Thread, cache=self._cache, parent=self), data["threads"]))
            before = Object(id=int(mapped_threads[-1].id))
            threads = {thread.id: thread for thread in mapped_threads}
            has_more = data["has_more"]

            for sm in data["members"]:
                thread_id = int(sm["id"])
                member_id = int(sm["user_id"])
                thread = threads.get(thread_id)

                if thread is not None:
                    cached = thread.get_member(member_id)
                    if cached is None:
                        thread._members_[member_id] = ThreadMember(sm, parent=thread)

            iterable = threads.values()

            if newest_first:
                iterable = reversed(iterable)

            for thread in iterable:
                yield thread

            if not has_more:
                break

    def public_archived_threads(
        self,
        *,
        newest_first: bool = False,
        before: Snowflake | datetime.datetime | None = None,
        limit: int | None = None,
        joined: bool = False,
    ) -> AsyncGenerator[Thread]:
        """Fetches the public archived threads of this channel."""
        if joined:
            route = self._cache.client.http.list_joined_public_threads
        else:
            route = self._cache.client.http.list_public_archived_threads
        return self._list_threads(route, newest_first=newest_first, before=before, limit=limit)

    def private_archived_threads(
        self,
        *,
        newest_first: bool = False,
        before: Snowflake | datetime.datetime | None = None,
        limit: int | None = None,
        joined: bool = False,
    ) -> AsyncGenerator[Thread]:
        """Fetches the private archived threads of this channel."""
        if joined:
            route = self._cache.client.http.list_joined_private_threads
        else:
            route = self._cache.client.http.list_private_archived_threads
        return self._list_threads(route, newest_first=newest_first, before=before, limit=limit)
