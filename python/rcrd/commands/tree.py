"""The tree that registers application commands and calls them."""

from __future__ import annotations

import logging
from collections.abc import Callable, Iterator
from typing import TYPE_CHECKING, Any, Unpack

from .._rcrd import ApplicationCommand
from .._typing import CoroutineFunction
from ..enums import ApplicationCommandType, InteractionType
from .core import (
    AnyCommand,
    BaseCommand,
    Command,
    CommandCallback,
    CommandOptions,
    ContextMenu,
    ErrorCallback,
    Group,
    _check_callback,
    _snowflake,
)

if TYPE_CHECKING:
    from .._rcrd import Http, Interaction
    from ..protocols import SnowflakeLike

__all__ = ("CommandTree",)

log = logging.getLogger("rcrd.commands")
"""The logger used by the command framework."""


class CommandTree:
    """Holds the application commands of a client.

    Commands have to be registered on Discord with :meth:`sync` before they can be used. This is
    only needed again when their name, description, options or settings change.
    """

    def __init__(self) -> None:
        """Creates an empty tree."""
        self._commands: list[AnyCommand] = []
        self._error_handler: ErrorCallback | None = None

    def __iter__(self) -> Iterator[AnyCommand]:
        """Returns an iterator over the commands in the tree. Subcommands are not included."""
        return iter(tuple(self._commands))

    def __len__(self) -> int:
        """Returns the number of commands in the tree. Subcommands are not included."""
        return len(self._commands)

    def add(self, command: AnyCommand) -> None:
        """Adds a command, context menu command or group.

        Parameters
        -----------
        command: :class:`Command` | :class:`ContextMenu` | :class:`Group`
            The command to add.

        Raises
        -------
        TypeError
            The object is not a command.
        ValueError
            The command belongs to a group, or its name is already used by a command with the same
            type in the same place.
        """
        if not isinstance(command, BaseCommand):
            raise TypeError(f"{command!r} is not a command")
        if command.parent is not None:
            raise ValueError(
                f"{command.name!r} belongs to the group {command.parent.qualified_name!r}"
            )
        for other in self._commands:
            same_place = other.guild_ids & command.guild_ids or not (
                other.guild_ids or command.guild_ids
            )
            if other.type == command.type and other.name == command.name and same_place:
                raise ValueError(f"there is already a command called {command.name!r}")
        self._commands.append(command)

    def remove(self, command: AnyCommand) -> None:
        """Removes a command. It stays registered on Discord until the next :meth:`sync`.

        Parameters
        -----------
        command: :class:`Command` | :class:`ContextMenu` | :class:`Group`
            The command to remove.

        Raises
        -------
        ValueError
            The command is not in the tree.
        """
        self._commands.remove(command)

    def get(
        self,
        name: str,
        *,
        type: ApplicationCommandType = ApplicationCommandType.CHAT_INPUT,
        guild: SnowflakeLike | None = None,
    ) -> BaseCommand | None:
        """Returns a command by its name.

        Parameters
        -----------
        name: :class:`str`
            The command's name. Subcommands use the full name, such as ``"admin kick"``.
        type: :class:`ApplicationCommandType`
            The type of the command.
        guild: :class:`SnowflakeLike` | :data:`None`
            The guild the command is registered to, or :data:`None` for global commands.

        Returns
        --------
        :class:`BaseCommand` | :data:`None`
            The command, if it exists.
        """
        path = name.split(" ") if type == ApplicationCommandType.CHAT_INPUT else [name]
        return self._find(path, type, None if guild is None else _snowflake(guild))

    def _scope(self, guild_id: int | None) -> list[AnyCommand]:
        """Returns the global commands, or the commands of a guild.

        Parameters
        -----------
        guild_id: :class:`int` | :data:`None`
            The ID of the guild.

        Returns
        --------
        list[:class:`Command` | :class:`ContextMenu` | :class:`Group`]
            The commands.
        """
        return [
            c
            for c in self._commands
            if (not c.guild_ids if guild_id is None else guild_id in c.guild_ids)
        ]

    def _find(
        self, path: list[str], kind: Any, guild_id: int | None
    ) -> BaseCommand | None:
        """Returns the command with the given path.

        Parameters
        -----------
        path: list[:class:`str`]
            The names of the command, its group and its subcommand.
        kind: Any
            The type of the command.
        guild_id: :class:`int` | :data:`None`
            The ID of the guild the command is registered to.

        Returns
        --------
        :class:`BaseCommand` | :data:`None`
            The command, if it exists.
        """
        for command in self._scope(guild_id):
            if command.type == kind and command.name == path[0]:
                return command.find(path[1:])
        return None

    def command(
        self,
        name: str | None = None,
        *,
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], Command]:
        """A decorator that adds a slash command.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CommandCallback], :class:`Command`]
            The decorator that creates the command.
        """

        def decorator(callback: CommandCallback) -> Command:
            """Creates the command and adds it to the tree."""
            command = Command(callback, name=name, description=description, **options)
            self.add(command)
            return command

        return decorator

    def context_menu(
        self, name: str | None = None, **options: Unpack[CommandOptions]
    ) -> Callable[[CommandCallback], ContextMenu]:
        """A decorator that adds a context menu command.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CommandCallback], :class:`ContextMenu`]
            The decorator that creates the command.
        """

        def decorator(callback: CommandCallback) -> ContextMenu:
            """Creates the command and adds it to the tree."""
            command = ContextMenu(callback, name=name, **options)
            self.add(command)
            return command

        return decorator

    def group(
        self, name: str, description: str = "...", **options: Unpack[CommandOptions]
    ) -> Group:
        """Creates a group and adds it to the tree.

        Parameters
        -----------
        name: :class:`str`
            The group's name.
        description: :class:`str`
            The group's description.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        :class:`Group`
            The created group.
        """
        group = Group(name, description, **options)
        self.add(group)
        return group

    def error[F: CoroutineFunction](self, func: F) -> F:
        """A decorator that registers the error handler used by commands without their own.

        The coroutine receives the interaction and the exception.

        Parameters
        -----------
        func: F
            The coroutine to register.

        Raises
        -------
        TypeError
            The function is not a coroutine.

        Returns
        --------
        F
            The coroutine that was registered.
        """
        _check_callback(func)
        self._error_handler = func
        return func

    async def sync(
        self, http: Http, *, guild: SnowflakeLike | None = None
    ) -> list[ApplicationCommand]:
        """|coro|

        Registers the commands on Discord.

        This replaces the global commands and the commands of every guild that has its own in the
        tree. Commands that are registered on Discord but not in the tree are deleted, except for
        the entry point command of the application.

        Parameters
        -----------
        http: :class:`Http`
            The HTTP client used to make the requests.
        guild: :class:`SnowflakeLike` | :data:`None`
            The only guild whose commands are registered. The global commands are not changed if
            this is given.

        Raises
        -------
        HTTPException
            Registering the commands failed.
        ValueError
            A group does not have any commands.

        Returns
        --------
        list[:class:`ApplicationCommand`]
            The registered commands.
        """
        guild_ids = sorted(
            {guild_id for command in self._commands for guild_id in command.guild_ids}
        )
        scopes: list[int | None] = (
            [None, *guild_ids] if guild is None else [_snowflake(guild)]
        )
        # Everything is converted first, so an invalid command does not leave the sync half done.
        payloads = [
            (scope, [self._payload(command) for command in self._scope(scope)])
            for scope in scopes
        ]
        registered: list[ApplicationCommand] = []
        for scope, payload in payloads:
            registered += await http.sync_commands(payload, guild_id=scope)
        return registered

    @staticmethod
    def _payload(command: AnyCommand) -> dict[str, Any]:
        """Returns the data used to register a command.

        Parameters
        -----------
        command: :class:`Command` | :class:`ContextMenu` | :class:`Group`
            The command to convert.

        Raises
        -------
        ValueError
            A group does not have any commands.

        Returns
        --------
        dict[:class:`str`, Any]
            The data in Discord's format.
        """
        groups = [command] if isinstance(command, Group) else []
        while groups:
            group = groups.pop()
            if not group.commands:
                raise ValueError(
                    f"the group {group.qualified_name!r} does not have any commands"
                )
            groups += [
                child for child in group.commands.values() if isinstance(child, Group)
            ]
        return command.to_dict()

    async def dispatch(self, interaction: Interaction) -> bool:
        """|coro|

        Calls the command an interaction belongs to, or responds with the values suggested for
        its option.

        Exceptions are passed to the error handler of the command, of its groups or of the tree.
        They are raised if there is none.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction to handle.

        Returns
        --------
        :class:`bool`
            Whether the interaction belongs to a command in the tree.
        """
        data, path = interaction.data, interaction.command_path
        if data is None or not path:
            return False
        command = self._find(path, data.kind, data.guild_id)
        if not isinstance(command, (Command, ContextMenu)):
            log.warning(
                "the command %r is not in the tree; it may have to be synced again",
                " ".join(path),
            )
            return False
        try:
            if interaction.kind != InteractionType.APPLICATION_COMMAND_AUTOCOMPLETE:
                await command.invoke(interaction)
            elif isinstance(command, Command):
                await interaction.autocomplete(
                    [choice.to_dict() for choice in await command.suggest(interaction)]
                )
        except Exception as error:
            handler = self._error_handler_for(command)
            if handler is None:
                raise
            await handler(interaction, error)
        return True

    def _error_handler_for(self, command: BaseCommand) -> ErrorCallback | None:
        """Returns the error handler of a command, of its closest group that has one, or of the tree.

        Parameters
        -----------
        command: :class:`BaseCommand`
            The command that raised an exception.

        Returns
        --------
        Callable[..., Awaitable[Any]] | :data:`None`
            The error handler, if there is one.
        """
        current: BaseCommand | None = command
        while current is not None:
            if current._error_handler is not None:
                return current._error_handler
            current = current.parent
        return self._error_handler
