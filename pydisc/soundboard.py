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

from typing import TYPE_CHECKING, Any

from .asset import AssetMixin, Asset
from .mixins import Hashable
from .user import User
from .utils import _get_snowflake
from .missing import MissingOr, MISSING
from .emoji import PartialEmoji
from .errors import PydiscException

if TYPE_CHECKING:
    from .cache._types import CacheProtocol


class SoundboardSound(Hashable, AssetMixin):
    """Represents a soundboard sound from a :class:`Guild`."""

    id: int
    """The ID of this sound."""
    name: str
    """The name of the sound."""
    volume: float
    """The volume of the sound, from 0 to 1."""
    emoji_id: int | None
    """The ID of the emoji of this sound."""
    emoji_name: str | None
    """The name of the emoji of this sound."""
    guild_id: int | None
    """The guild ID this sound is from."""
    available: bool
    """Whether this sound is available or not."""
    user: User | None
    """The user that created this soundboard sound."""

    def __init__(self, data: dict[str, Any], cache: CacheProtocol) -> None:
        self._cache: CacheProtocol = cache
        self._update(data)
        super(AssetMixin).__init__()

    def _update(self, data: dict[str, Any]) -> None:
        self.id = int(data["sound_id"])
        self.name = data["name"]
        self.volume = data["volume"]
        self.emoji_id = _get_snowflake("emoji_id", data)
        self.emoji_name = data.get("emoji_name")
        self.guild_id = _get_snowflake("guild_id", data)
        self.available = data["available"]
        self.user = User.from_dict(data.get("user"), self._cache)

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None, cache: CacheProtocol) -> SoundboardSound | None:
        if data is None:
            return None
        return SoundboardSound(data, cache)

    @classmethod
    def from_dict_array(cls, data: list[dict[str, Any]] | None, cache: CacheProtocol) -> list[SoundboardSound]:
        if not data:
            return []
        return [SoundboardSound(d, cache) for d in data]

    def is_default(self) -> bool:
        """Whether this soundboard sound is a default sound."""
        return self.guild_id is None

    def has_custom_emoji(self) -> bool:
        """Whether this soundboard sound emoji is a custom emoji."""
        return self.emoji_id is not None

    @property
    def url(self) -> str:
        """The URL of this sound."""
        return f"{Asset.CDN_URL}/soundboard-sounds/{self.id}"

    async def edit(
        self,
        *,
        name: MissingOr[str] = MISSING,
        volume: MissingOr[float | None] = MISSING,
        emoji: MissingOr[PartialEmoji | None] = MISSING,
        reason: str | None = None,
    ) -> SoundboardSound:
        """Edits this soundboard sound."""
        if self.is_default():
            raise PydiscException("can not edit a default soundboard sound")

        assert self.guild_id

        payload: dict[str, Any] = {}

        if name is not MISSING:
            payload["name"] = name
        if volume is not MISSING:
            payload["volume"] = volume
        if emoji is not MISSING:
            if emoji is None:
                payload["emoji_name"] = payload["emoji_id"] = None
            else:
                payload["emoji_name"] = emoji.name
                if emoji.is_unicode():
                    payload["emoji_id"] = None
                elif emoji.is_custom():
                    payload["emoji_id"] = emoji.id

        http = self._cache.client.http
        data = await http.modify_guild_soundboard_sound(self.guild_id, self.id, payload, reason=reason)
        return SoundboardSound(data, self._cache)

    async def delete(self, *, reason: str | None = None) -> None:
        """Deletes this soundboard sound."""
        if self.is_default():
            raise PydiscException("can not delete a default soundboard sound")
        assert self.guild_id
        await self._cache.client.http.delete_guild_soundboard_sound(self.guild_id, self.id, reason=reason)
