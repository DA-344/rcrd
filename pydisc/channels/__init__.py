"""
pydisc.channels
~~~~~~~~~~~~~~~

Submodule that contains everything channel related.

For an abstraction of the channel design, check :class:`pydisc.abc.Channel`.
"""

from .core import GuildChannel, PartialChannel
from .text import TextChannel
from .thread import Thread, ThreadAutoArchiveDuration, ThreadMember
from .voice import VoiceChannel
from .stage import StageChannel
from .forums import ForumChannel

__all__ = (
    "PartialChannel",
    "GuildChannel",
    "TextChannel",
    "Thread",
    "ThreadAutoArchiveDuration",
    "ThreadMember",
    "VoiceChannel",
    "StageChannel",
    "ForumChannel",
)
