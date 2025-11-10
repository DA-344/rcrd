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

import asyncio
from collections.abc import Generator
from types import TracebackType
from typing import TYPE_CHECKING, Any, Self

if TYPE_CHECKING:
    from .abc import Messageable, Snowflake

__all__ = (
    "ChannelTypingManager",
)


def _raise_future(fut: asyncio.Future[Any]) -> None:
    try:
        fut.exception()
    except (asyncio.CancelledError, Exception):
        pass


class ChannelTypingManager:
    """Represents a channel typing manager.

    For more information on usage of this context class, check
    :meth:`Messageable.typing`.
    """

    def __init__(self, channel: Messageable, *, destination: Snowflake | None = None) -> None:
        self.channel: Messageable = channel
        self._typing_task: asyncio.Task[None] | None = None
        self._destination: Snowflake | None = destination
        self._delay: float = 5
        self._http = channel._cache.client.http
        self._loop = self._http.loop

    async def _get_channel(self) -> Snowflake:
        if self._destination is None:
            self._destination = await self.channel._get_channel()
        return self._destination

    async def _do_typing(self) -> None:
        if self._destination is None:
            raise RuntimeError("can not perform typing with no destination set")
        typing = self._http.trigger_typing
        delay = self._delay

        while True:
            await asyncio.sleep(delay)
            await typing(self._destination.id)

    def set_delay(self, delay: float) -> Self:
        """Sets the interval to send typing indicators to.

        By default, its to 5 seconds. Typing indicators die after 10 seconds
        if no other typing indicator was sent.
        """
        if self._typing_task is not None:
            raise RuntimeError("can not edit the typing delay on an already running typing indicator")
        self._delay = delay
        return self

    async def _typing(self) -> None:
        channel = await self._get_channel()
        await self._http.trigger_typing(channel.id)

    def __await__(self) -> Generator[None, None, None]:
        return self._typing().__await__()

    async def __aenter__(self) -> None:
        channel = await self._get_channel()
        await self._http.trigger_typing(channel.id)
        self._typing_task = self._loop.create_task(self._do_typing())
        self._typing_task.add_done_callback(_raise_future)

    async def __aexit__(
        self,
        typ: type[BaseException] | None,
        exc: BaseException | None,
        tb: TracebackType | None,
    ) -> None:
        if self._typing_task is None:
            return
        if not self._typing_task.cancelled():
            self._typing_task.cancel()
