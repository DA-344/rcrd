"""The context of a command that was used."""

from __future__ import annotations

from collections.abc import Mapping, Sequence
from typing import TYPE_CHECKING, Any, Generic, overload

from .._typing import ClientT
from ..channels import Channel
from ..enums import ChannelType

if TYPE_CHECKING:
    from .._rcrd import (
        Embed,
        File,
        Guild,
        Interaction,
        Member,
        Message,
        User,
        VoiceConnection,
    )
    from ..components import MessageComponentLike
    from ..enums import MessageFlags
    from ..voice import VoiceProtocol
    from .core import Command, ContextMenu
    from .prefixed import PrefixCommand

__all__ = ("Context",)


class Context(Generic[ClientT]):  # noqa: UP046
    """Represents the use of a command.

    It is passed to duets, prefix commands, checks and hooks.

    Either :attr:`interaction` or :attr:`message` is set, depending on how the command was used.

    The class can be replaced by a subclass, which is given as the second type argument of
    :class:`Client`. The type argument of the context is the client, which types :attr:`client`:

    .. code-block:: python3

        class MyContext(rcrd.Context["Bot"]):
            @property
            def database(self) -> Database:
                return self.client.database

        class Bot(rcrd.Client[rcrd.Interaction, MyContext]):
            database: Database

    The client creates contexts with :meth:`Client.get_context`, which can be overridden to give
    the constructor more arguments.

    Parameters
    -----------
    command: :class:`Command` | :class:`ContextMenu` | :class:`PrefixCommand` | :data:`None`
        The command that was used, if it exists.
    interaction: :class:`Interaction` | :data:`None`
        The interaction, if a slash command was used.
    message: :class:`Message` | :data:`None`
        The message, if the command was used with a prefix.
    client: :class:`Client` | :data:`None`
        The client that received the command.
    """

    def __init__(
        self,
        command: Command | ContextMenu | PrefixCommand | None,
        *,
        interaction: Interaction | None = None,
        message: Message | None = None,
        client: ClientT | None = None,
    ) -> None:
        """Creates a context from an interaction or a message. The parameters are described in the class."""
        self._command = command
        self.interaction = interaction
        """:class:`Interaction` | :data:`None`: The interaction, if a slash command was used."""
        self.message = message
        """:class:`Message` | :data:`None`: The message, if the command was used with a prefix."""
        self.arguments: Mapping[str, Any] = {}
        """Mapping[:class:`str`, Any]: The values passed to the callback, mapped by parameter name. This is empty while the checks are called."""
        self.error: Exception | None = None
        """:class:`Exception` | :data:`None`: The exception raised by the command, if it failed."""
        self._client = client
        self._responded = False

    def __repr__(self) -> str:
        kind = "message" if self.interaction is None else "interaction"
        name = None if self._command is None else self._command.qualified_name
        return f"<Context command={name!r} from={kind}>"

    @property
    def command(self) -> Command | ContextMenu | PrefixCommand:
        """:class:`Command` | :class:`ContextMenu` | :class:`PrefixCommand`: The command that was used.

        :exc:`RuntimeError` is raised if it does not exist, which is only possible in the error
        handler of :exc:`UnknownCommand` or :exc:`UnsyncedCommand`.
        """
        if self._command is None:
            raise RuntimeError("the context does not have a command")
        return self._command

    @property
    def client(self) -> ClientT:
        """:class:`Client`: The client that received the command.

        :exc:`RuntimeError` is raised if the context was created without one, such as by a
        :class:`CommandTree` that does not belong to a client.
        """
        if self._client is None:
            raise RuntimeError("the context does not have a client")
        return self._client

    @property
    def _source(self) -> Interaction | Message:
        source = self.interaction or self.message
        if source is None:
            raise RuntimeError("the context has neither an interaction nor a message")
        return source

    @property
    def _used_interaction(self) -> Interaction:
        if self.interaction is None:
            raise RuntimeError("the context does not have an interaction")
        return self.interaction

    @property
    def author(self) -> User | None:
        """:class:`User` | :data:`None`: The user who used the command."""
        return self._source.author

    @property
    def member(self) -> Member | None:
        """:class:`Member` | :data:`None`: The member who used the command, if it was used in a guild."""
        return self._source.member

    @property
    def guild_id(self) -> int | None:
        """:class:`int` | :data:`None`: The ID of the guild the command was used in."""
        return self._source.guild_id

    @property
    def channel_id(self) -> int | None:
        """:class:`int` | :data:`None`: The ID of the channel the command was used in."""
        return self._source.channel_id

    async def get_guild(self) -> Guild | None:
        """|coro|

        Returns the guild the command was used in, if it is cached. This does not make a request.

        Returns
        --------
        :class:`Guild` | :data:`None`
            The guild, or :data:`None` if it is not cached or if the command was not used in one.
        """
        return await self._source.get_guild()

    async def get_channel(self) -> Channel | None:
        """|coro|

        Returns the channel the command was used in, if it is cached. This does not make a request.

        Returns
        --------
        :class:`Channel` | :data:`None`
            The channel, or :data:`None` if it is not cached.
        """
        return await self._source.get_channel()

    @overload
    def voice_connection(self, cls: None = None) -> VoiceConnection | Any | None: ...

    @overload
    def voice_connection[VoiceT: VoiceConnection | VoiceProtocol](
        self, cls: type[VoiceT]
    ) -> VoiceT | None: ...

    def voice_connection(self, cls: type[Any] | None = None) -> Any:
        """Returns the client's voice connection in the guild the command was used in. This is the same
        object that was returned by ``connect()``, so it does not have to be stored.

        Parameters
        -----------
        cls: type[:class:`VoiceConnection` | :class:`VoiceProtocol`] | :data:`None`
            The expected class of the voice connection, which is useful for type checking.

        Raises
        -------
        ClientException
            The context does not belong to a connected client.
        TypeError
            The voice connection is not an instance of ``cls``.

        Returns
        --------
        :class:`VoiceConnection` | :class:`VoiceProtocol` | :data:`None`
            The voice connection, or :data:`None` if the client is not connected to voice or if the
            command was not used in a guild.
        """
        return self._source.voice_connection(cls)

    async def respond(
        self,
        content: str = "",
        *,
        embeds: Sequence[Embed | Mapping[str, Any]] | None = None,
        files: Sequence[File] | None = None,
        components: Sequence[MessageComponentLike] | None = None,
        allowed_mentions: Mapping[str, Any] | None = None,
        ephemeral: bool = False,
        flags: MessageFlags | int | None = None,
    ) -> Message | None:
        """|coro|

        Responds to the command. This can be used several times.

        Parameters
        -----------
        content: :class:`str`
            The content of the message.
        embeds: Sequence[:class:`Embed` | Mapping[:class:`str`, Any]] | :data:`None`
            The embeds to send with the message.
        files: Sequence[:class:`File`] | :data:`None`
            The files to upload with the message.
        components: Sequence[:class:`MessageComponentLike`] | :data:`None`
            The components to send with the message.
        allowed_mentions: Mapping[:class:`str`, Any] | :data:`None`
            The mentions that are allowed to notify users.
        ephemeral: :class:`bool`
            Whether the message is only visible to the user. This is only possible for slash
            commands. The reply to a message is always visible to everyone in the channel.
        flags: :class:`MessageFlags` | :class:`int` | :data:`None`
            The flags to set on the message.

        Raises
        -------
        HTTPException
            Sending the message failed.

        Returns
        --------
        :class:`Message` | :data:`None`
            The message that was sent.
        """
        options: dict[str, Any] = {
            "embeds": embeds,
            "files": files,
            "components": components,
            "allowed_mentions": allowed_mentions,
            "flags": flags,
        }
        if self.message is not None:
            return await self.message.reply(content, **options)
        if self.interaction is None:
            raise RuntimeError("the context has neither an interaction nor a message")
        send = (
            self.interaction.followup if self._responded else self.interaction.respond
        )
        message = await send(content, ephemeral=ephemeral, **options)
        self._responded = True
        return message

    async def defer(self, *, ephemeral: bool = False) -> None:
        """|coro|

        Shows that a response is being prepared. This sends a typing indicator if the command was
        used with a prefix.

        Parameters
        -----------
        ephemeral: :class:`bool`
            Whether the later response is only visible to the user. This is only possible for
            slash commands.

        Raises
        -------
        HTTPException
            Deferring the response failed.
        """
        if self.interaction is not None:
            await self.interaction.defer(ephemeral=ephemeral)
            self._responded = True
        elif self._client is not None:
            data = {"id": str(self.channel_id), "type": int(ChannelType.GUILD_TEXT)}
            await Channel.from_dict(data, self._client.http)._typing()
