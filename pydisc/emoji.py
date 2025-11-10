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

from collections.abc import Sequence
import re
from typing import TYPE_CHECKING, Any

from .utils import _get_snowflake
from .missing import MissingOr, MISSING

if TYPE_CHECKING:
    from .cache._types import CacheProtocol
    from .user import User
    from .guild import Guild

CUSTOM_EMOJI_PATTERN = re.compile(
    r"<?(?:(?P<animated>a)?:)?(?P<name>[A-Za-z0-9\_]+):(?P<id>[0-9]{13,20})>?"
)

__all__ = ("Emoji",)


class PartialEmoji:
    """Represents a partial emoji.
    """

    id: int | None
    """The ID of the emoji."""
    name: str
    """The name of the emoji."""
    animated: bool
    """Whether this emoji is animated."""
    _cache: CacheProtocol | None

    def __init__(
        self,
        name: str,
        *,
        animated: bool = False,
        id: int | None = None,
    ) -> None:
        self.name = name
        self.animated = animated
        self.id = id
        self._cache = None

    def is_partial(self) -> bool:
        """Whether this emoji is partial."""
        return True

    def is_custom(self) -> bool:
        """Whether this emoji is a custom emoji."""
        return self.id is not None

    def is_unicode(self) -> bool:
        """Whether this emoji is a unicode emoji."""
        return self.id is None

    @classmethod
    def from_str(cls, emoji: str, /) -> PartialEmoji:
        """Creates a new :class:`Emoji` instance from a string, which can either be
        a unicode or custom emoji.

        The currently supported formats are:

        - ``a:name:id``
        - ``<a:name:id>``
        - ``name:id``
        - ``<name:id>``

        Or unicode if none of the previous patterns match.
        """

        match = CUSTOM_EMOJI_PATTERN.match(emoji)

        if match is not None:
            groups = match.groupdict()

            animated = bool(groups["animated"])
            id = int(groups["id"])
            name = groups["name"]
            return PartialEmoji(name, id=id, animated=animated)
        return PartialEmoji(emoji)


class Emoji(PartialEmoji):
    """Represents a Discord emoji."""

    if TYPE_CHECKING:
        id: int
        _cache: CacheProtocol

    user: User | None
    """The user that created this emoji."""
    _role_ids: list[int] | None
    require_colons: bool
    """Whether this emoji requires to be wrapped in colons."""
    managed: bool
    """Whether this emoji is managed."""
    available: bool
    """Whether this emoji is available for usage."""
    guild: Guild
    """The guild this emoji is from."""

    def __init__(
        self,
        data: dict[str, Any],
        cache: CacheProtocol,
        guild: Guild,
    ) -> None:
        self._cache = cache
        self.guild = guild
        self._update(data)

    def is_partial(self) -> bool:
        return False

    @property
    def role_ids(self) -> list[int]:
        """The roles allowed to use this emoji."""
        if not self._role_ids:
            return []
        return self._role_ids.copy()

    def __str__(self) -> str:
        if self.is_unicode():
            return self.name
        string = "<{animated}{name}:{id}>"
        return string.format(
            animated="a:" if self.animated else "",
            name=self.name,
            id=self.id,
        )

    def _update(self, payload: dict[str, Any]) -> None:
        self.id = _get_snowflake("id", payload) or self.id
        self.name = payload["name"]
        self.animated = payload.get("animated", self.animated)
        self._role_ids = list(map(int, payload.get("roles", [])))
        self.require_colons = payload.get("require_colons", False)
        self.managed = payload.get("managed", False)
        self.available = payload.get("available", True)

        if user := payload.get("user"):
            self.user = self._cache._create_user(user)

    def to_dict(self) -> dict[str, Any]:
        pd: dict[str, Any] = {
            "id": self.id,
            "name": self.name,
        }

        if self.animated:
            pd["animated"] = self.animated

        return pd

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None, state: CacheProtocol, guild: Guild) -> Emoji | None:
        if data is None:
            return None
        return Emoji(data, state, guild)

    async def edit(
        self,
        *,
        name: MissingOr[str] = MISSING,
        role_ids: MissingOr[Sequence[int]] = MISSING,
    ) -> Emoji:
        """Edits this emoji."""

        payload: dict[str, Any] = {}

        if name is not MISSING:
            payload["name"] = name
        if role_ids is not MISSING:
            payload["roles"] = list(role_ids)

        client = self._cache.client
        http = client.http
        data = await http.edit_guild_emoji(
            self.guild.id,
            self.id,
            payload=payload,
        )
        return Emoji(data, self._cache, self.guild)
