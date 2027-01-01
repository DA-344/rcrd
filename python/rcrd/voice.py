"""Voice connections that do not use the library's own connection."""

from __future__ import annotations

from abc import ABC, abstractmethod
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from ._rcrd import (
        VoiceChannelRef,
        VoiceConnectionInfo,
        VoiceServerUpdate,
        VoiceState,
    )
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

    Later changes are received as the two events that Discord sends, :meth:`on_voice_server_update` and
    :meth:`on_voice_state_update`. By default, both call :meth:`connect` again if it is needed.

    Use a subclass of :class:`VoiceConnection` instead to only add methods to the connection of the
    library.

    Parameters
    -----------
    channel: :class:`VoiceChannel` | :class:`StageChannel` | :class:`VoiceChannelRef`
        The channel that ``connect()`` was called on.
    """

    info: VoiceConnectionInfo
    """:class:`VoiceConnectionInfo`: The voice server, channel and session that are currently used. This is set before :meth:`connect` is called, and updated before the other events are received."""

    _previous_info: VoiceConnectionInfo | None = None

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

    async def on_voice_server_update(self, server: VoiceServerUpdate) -> None:
        """|coro|

        Called for every voice server update that is received after :meth:`connect`. :attr:`info`
        already has the new values. Calls :meth:`connect` by default, if there is a new server.

        Parameters
        -----------
        server: :class:`VoiceServerUpdate`
            The data of the event. Its ``endpoint`` is :data:`None` if the voice server is not
            available anymore. Another update follows when there is a new one.
        """
        if server.endpoint is not None:
            await self.connect(self.info)

    async def on_voice_state_update(self, state: VoiceState) -> None:
        """|coro|

        Called for every voice state of the client that is received after :meth:`connect`, for
        example because it was moved to another channel or muted. :attr:`info` already has the new
        values. Calls :meth:`connect` by default, if the channel or the session changed.

        :meth:`disconnect` is called instead when the client leaves the channel.

        Parameters
        -----------
        state: :class:`VoiceState`
            The data of the event.
        """
        old, new = self._previous_info, self.info
        if old is None or (old.channel_id, old.session_id) != (
            new.channel_id,
            new.session_id,
        ):
            await self.connect(new)

    # Called before every method that receives an update.
    def _set_info(self, info: VoiceConnectionInfo) -> None:
        self._previous_info = getattr(self, "info", None)
        self.info = info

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
