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

from typing import TYPE_CHECKING

from pydisc.flags import Permissions

from .core import ConnectableGuildChannel

if TYPE_CHECKING:
    from pydisc.member import Member


class StageChannel(ConnectableGuildChannel):
    """Represents a guild stage channel."""

    @property
    def requested_to_speak(self) -> list[Member]:
        """Returns the members that requested to speak."""
        return [m for m in self.members if m.voice_state and m.voice_state.requested_to_speak_at]

    @property
    def listeners(self) -> list[Member]:
        """Returns the members that are currently listening to this stage."""
        return [m for m in self.members if m.voice_state and m.voice_state.suppress]

    @property
    def speakers(self) -> list[Member]:
        """Returns the members that are currently speaking in this stage."""
        return [
            m for m in self.members if m.voice_state
            and m.voice_state.requested_to_speak_at is None and not m.voice_state.suppress
        ]

    @property
    def moderators(self) -> list[Member]:
        """Returns the members that are moderators of this stage channel."""
        perms = Permissions(0b0000_0000_0000_0000_0000_0000_0000_0000_0000_0001_0100_0000_0000_0000_0001_0000)
        return [m for m in self.members if perms in m.permissions]
