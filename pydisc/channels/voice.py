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

from .core import ConnectableGuildChannel

if TYPE_CHECKING:
    from pydisc.soundboard import SoundboardSound


class VoiceChannel(ConnectableGuildChannel):
    """Represents a guild voice channel."""

    async def send_soundboard_sound(
        self,
        sound: SoundboardSound,
        /,
    ) -> None:
        """Sends a sound to the voice channel."""
        http = self._cache.client.http
        await http.send_soundboard_sound(self.id, sound.id, sound.guild_id)

class VoiceRTCRegion:
    """Represents a RTC region in a voice connectable channel."""

    id: str
    """The ID of the region."""
    name: str
    """The region name."""
    optimal: bool
    """Whether the region is the closest one from the current user."""
    deprecated: bool
    """Whether this voice region is deprecated."""
    custom: bool
    """Whether this voice region is a custom one."""

    def __init__(self, data: dict[str, Any]) -> None:
        self._update(data)

    def _update(self, data: dict[str, Any]) -> None:
        self.id = data["id"]
        self.name = data["name"]
        self.optimal = data["optimal"]
        self.deprecated = data["deprecated"]
        self.custom = data["custom"]

    @classmethod
    def from_dict(cls, data: dict[str, Any] | None) -> VoiceRTCRegion | None:
        if data is None:
            return None
        return VoiceRTCRegion(data)
