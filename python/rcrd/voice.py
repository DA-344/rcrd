"""Voice connections that do not use the library's own connection."""

from __future__ import annotations

from abc import ABC, abstractmethod
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from ._rcrd import VoiceChannelRef, VoiceConnectionInfo
    from .channels import StageChannel, VoiceChannel

__all__ = ("VoiceProtocol",)


class VoiceProtocol(ABC):
    """The base class of voice connections that are made by something else, such as a Lavalink server.

    A subclass is passed to ``connect()``. The client joins the channel, and the subclass receives
    the voice server to connect to:

    .. code-block:: python3

        class Player(rcrd.VoiceProtocol):
            async def connect(self, info: rcrd.VoiceConnectionInfo) -> None:
                await node.update_player(
                    info.guild_id,
                    token=info.token,
                    endpoint=info.endpoint,
                    session_id=info.session_id,
                )

            async def disconnect(self) -> None:
                await node.destroy_player(self.channel.guild_id)

        player = await channel.connect(cls=Player)

    Use a subclass of :class:`VoiceConnection` instead to only add methods to the connection of the
    library.

    Parameters
    -----------
    channel: :class:`VoiceChannel` | :class:`StageChannel` | :class:`VoiceChannelRef`
        The channel that ``connect()`` was called on.
    """

    def __init__(self, channel: VoiceChannel | StageChannel | VoiceChannelRef) -> None:
        """Creates a voice connection. The parameters are described in the class."""
        self.channel = channel
        """:class:`VoiceChannel` | :class:`StageChannel` | :class:`VoiceChannelRef`: The channel that ``connect()`` was called on. This does not change if the client is moved."""

    @abstractmethod
    async def connect(self, info: VoiceConnectionInfo) -> None:
        """|coro|

        Connects to the voice server. This is called after the client joined the channel. If it
        raises an exception, the client leaves the channel and ``connect()`` raises the exception.

        Parameters
        -----------
        info: :class:`VoiceConnectionInfo`
            The voice server to connect to.
        """

    async def update(self, info: VoiceConnectionInfo) -> None:
        """|coro|

        Connects to another voice server. This is called when Discord changes the server, and when the
        client is moved to another channel. Calls :meth:`connect` with the new server by default.

        Parameters
        -----------
        info: :class:`VoiceConnectionInfo`
            The voice server to connect to.
        """
        await self.connect(info)

    @abstractmethod
    async def disconnect(self) -> None:
        """|coro|

        Closes the connection. This is called when the client leaves the channel, also if somebody
        else disconnects it. Use :meth:`leave` to leave the channel.
        """

    async def leave(self) -> None:
        """|coro|

        Leaves the voice channel, which calls :meth:`disconnect`. This does nothing if the client does
        not use this connection anymore.

        Raises
        -------
        GatewayException
            The client is not connected to the gateway.
        """
        from ._rcrd import _leave_voice

        await _leave_voice(self.channel, self)
