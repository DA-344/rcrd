"""The tree that registers application commands and calls them."""

from __future__ import annotations

from collections.abc import Callable, Iterator
from typing import TYPE_CHECKING, Any, ClassVar, Generic, Unpack, overload

from .._rcrd import ApplicationCommand, Message
from .._typing import ClientT, CoroutineFunction, added, check_callback
from ..enums import ApplicationCommandType, InteractionType
from .context import Context
from .core import (
    AnyCommand,
    Command,
    CommandCallback,
    CommandNode,
    CommandOptions,
    ContextMenu,
    ErrorCallback,
    Group,
    GroupOptions,
    _created,
    _snowflake,
    command,
    context_menu,
)
from .errors import UnknownCommand, UnsyncedCommand
from .hooks import Hook, HookHolder, handle_error, passes_checks
from .prefixed import Duet, PrefixCommand, split_word

if TYPE_CHECKING:
    from .._rcrd import Http, Interaction
    from ..protocols import SnowflakeLike

__all__ = ("CommandTree",)


def _same_name(
    command: AnyCommand | PrefixCommand, other: AnyCommand | PrefixCommand
) -> bool:
    if isinstance(command, PrefixCommand):
        names = {command.name, *command.aliases}
        return isinstance(other, PrefixCommand) and not names.isdisjoint(
            (other.name, *other.aliases)
        )
    return (
        not isinstance(other, PrefixCommand)
        and other.type == command.type
        and other.name == command.name
    )


class CommandTree(HookHolder, Generic[ClientT]):  # noqa: UP046
    """Holds the commands of a client.

    Application commands have to be registered on Discord with :meth:`sync` before they can be used. This is
    only needed again when their name, description, options or settings change.

    The class can be replaced by a subclass, which is given as the third type argument of
    :class:`Client`. The type argument of the tree is the client, which types :attr:`client`.
    The class attributes choose the classes created by the decorators of the tree and of the
    client, and :meth:`on_error` handles the errors that no other handler handles:

    .. code-block:: python3

        class Tree(commands.CommandTree["Bot"]):
            command_cls = CooldownCommand

            async def on_error(self, target: rcrd.Context | rcrd.Interaction, error: Exception) -> None:
                await self.client.report(error)

        class Bot(rcrd.Client[rcrd.Interaction, rcrd.Context, Tree]): ...

    Parameters
    -----------
    client: :class:`Client` | :data:`None`
        The client the tree belongs to. Contexts are created with its :meth:`Client.get_context`.
    """

    command_cls: ClassVar[type[Command]] = Command
    """The class of the slash commands created with :meth:`command` and :meth:`Client.command`."""
    context_menu_cls: ClassVar[type[ContextMenu]] = ContextMenu
    """The class of the commands created with :meth:`context_menu` and :meth:`Client.context_menu`."""
    group_cls: ClassVar[type[Group]] = Group
    """The class of the groups created with :meth:`group` and :meth:`Client.create_group`."""
    duet_cls: ClassVar[type[Duet]] = Duet
    """The class of the duets created with :meth:`Client.duet`."""
    prefix_command_cls: ClassVar[type[PrefixCommand]] = PrefixCommand
    """The class of the commands created with :meth:`Client.prefix_command`."""

    def __init__(self, client: ClientT | None = None) -> None:
        """Creates an empty tree. The parameters are described in the class."""
        self._client = client
        self._commands: list[AnyCommand] = []
        self._prefix_commands: list[PrefixCommand] = []
        self._error_handler: ErrorCallback | None = None
        self._hooks: list[Hook] = []

    def __iter__(self) -> Iterator[AnyCommand]:
        """Returns an iterator over the application commands in the tree. Subcommands are not included."""
        return iter(tuple(self._commands))

    def __len__(self) -> int:
        """Returns the number of application commands in the tree. Subcommands are not included."""
        return len(self._commands)

    @property
    def client(self) -> ClientT:
        """:class:`Client`: The client the tree belongs to.

        :exc:`RuntimeError` is raised if the tree was created without one.
        """
        if self._client is None:
            raise RuntimeError("the tree does not belong to a client")
        return self._client

    def _context(
        self,
        command: Command | ContextMenu | PrefixCommand | None,
        source: Interaction | Message,
    ) -> Context:
        if self._client is not None:
            return self._client.get_context(source, command)
        if isinstance(source, Message):
            return Context(command, message=source)
        return Context(command, interaction=source)

    async def on_error(
        self, target: Context | Interaction | None, error: Exception
    ) -> None:
        """|coro|

        Handles the errors of commands that do not have another error handler, including the one
        registered with :meth:`error`. This raises the exception, and can be overridden in a
        subclass.

        Parameters
        -----------
        target: :class:`Context` | :class:`Interaction` | :data:`None`
            The same object the callback of the command receives.
        error: :class:`Exception`
            The exception.
        """
        raise error

    @property
    def prefix_commands(self) -> tuple[PrefixCommand, ...]:
        """tuple[:class:`PrefixCommand`, ...]: The commands that can only be used with a prefix."""
        return tuple(self._prefix_commands)

    def walk(self) -> Iterator[CommandNode]:
        """Returns an iterator over every command and group, including prefix commands.

        Returns
        --------
        Iterator[:class:`CommandNode`]
            The commands and groups. Groups are followed by their commands.
        """
        for item in (*self._commands, *self._prefix_commands):
            yield item
            if isinstance(item, Group):
                yield from item.walk()

    def __truediv__(self, name: str) -> CommandNode:
        """Returns the command with the given name, such as ``tree / "admin" / "kick"``.

        Use :meth:`get` to choose the guild or the type of the command.

        Parameters
        -----------
        name: :class:`str`
            The name, or several names separated by spaces.

        Raises
        -------
        KeyError
            The command does not exist.

        Returns
        --------
        :class:`CommandNode`
            The command.
        """
        for item in (*self._commands, *self._prefix_commands):
            if item.name == name:
                return item
            path = name.split()
            if path and item.name == path[0]:
                found = item.find(path[1:])
                if found is not None:
                    return found
        raise KeyError(name)

    def add(self, command: AnyCommand | PrefixCommand) -> None:
        """Adds a command, context menu command, group or prefix command.

        Parameters
        -----------
        command: :class:`Command` | :class:`ContextMenu` | :class:`Group` | :class:`PrefixCommand`
            The command to add.

        Raises
        -------
        TypeError
            The object is not a command.
        ValueError
            The command belongs to a group, or its name is already used by a command with the same
            type in the same place.
        """
        if not isinstance(command, (Command, ContextMenu, Group, PrefixCommand)):
            raise TypeError(f"{command!r} is not a command")
        if command.parent is not None:
            raise ValueError(
                f"{command.name!r} belongs to the group {command.parent.qualified_name!r}"
            )
        existing = (
            self._prefix_commands
            if isinstance(command, PrefixCommand)
            else self._commands
        )
        for other in existing:
            same_place = other.guild_ids & command.guild_ids or not (
                other.guild_ids or command.guild_ids
            )
            if same_place and _same_name(command, other):
                raise ValueError(f"there is already a command called {command.name!r}")
        if isinstance(command, PrefixCommand):
            self._prefix_commands.append(command)
        else:
            self._commands.append(command)

    def remove(self, command: AnyCommand | PrefixCommand) -> None:
        """Removes a command. It stays registered on Discord until the next :meth:`sync`.

        Parameters
        -----------
        command: :class:`Command` | :class:`ContextMenu` | :class:`Group` | :class:`PrefixCommand`
            The command to remove.

        Raises
        -------
        ValueError
            The command is not in the tree.
        """
        if isinstance(command, PrefixCommand):
            self._prefix_commands.remove(command)
        else:
            self._commands.remove(command)

    def get(
        self,
        name: str,
        *,
        type: ApplicationCommandType = ApplicationCommandType.CHAT_INPUT,
        guild: SnowflakeLike | None = None,
    ) -> CommandNode | None:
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
        return [
            c
            for c in self._commands
            if (not c.guild_ids if guild_id is None else guild_id in c.guild_ids)
        ]

    def _find(
        self, path: list[str], kind: Any, guild_id: int | None
    ) -> CommandNode | None:
        for item in self._scope(guild_id):
            if item.type == kind and item.name == path[0]:
                return item.find(path[1:])
        return None

    def find_text(
        self, text: str, guild_id: int | None
    ) -> tuple[PrefixCommand | Duet, str] | None:
        """Finds the command a message without its prefix belongs to.

        Parameters
        -----------
        text: :class:`str`
            The content of the message after the prefix.
        guild_id: :class:`int` | :data:`None`
            The ID of the guild the message was sent in.

        Returns
        --------
        tuple[:class:`PrefixCommand` | :class:`Duet`, :class:`str`] | :data:`None`
            The command and the text after its name, if it exists.
        """
        command, rest, _ = self._search_text(text, guild_id)
        return None if command is None else (command, rest)

    def _search_text(
        self, text: str, guild_id: int | None
    ) -> tuple[PrefixCommand | Duet | None, str, Group | None]:
        candidates: list[AnyCommand | PrefixCommand] = [
            *(
                command
                for command in self._prefix_commands
                if not command.guild_ids or guild_id in command.guild_ids
            ),
            *(self._scope(guild_id) if guild_id is not None else ()),
            *self._scope(None),
        ]
        path: list[str] = []
        group: Group | None = None
        while True:
            word, rest = split_word(text)
            name = word.casefold()
            for item in candidates:
                if isinstance(item, (PrefixCommand, Duet)):
                    if name in (item.name, *item.aliases):
                        return item, rest, group
            named = [c for c in candidates if isinstance(c, Group)]
            groups = [c for c in named if c.name == name] or [
                c for c in named if name in c.aliases
            ]
            if name:
                path.append(name)
            if not groups:
                # The name is needed to report that the command does not exist.
                return None, " ".join(path), group
            # A guild and a global group can have the same name.
            group, text = groups[0], rest
            candidates = [c for item in groups for c in item.commands.values()]

    @overload
    def command(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], Command]: ...
    @overload
    def command[C: Command](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., C],
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], C]: ...
    def command(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., Command] | None = None,
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], Command]:
        """A decorator that adds a slash command.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`Command`] | :data:`None`
            The class of the command. Defaults to :attr:`command_cls`. See :func:`command`.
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
        create = command(
            name, cls=cls or self.command_cls, description=description, **options
        )
        return added(create, self.add)

    @overload
    def context_menu(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], ContextMenu]: ...
    @overload
    def context_menu[M: ContextMenu](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., M],
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], M]: ...
    def context_menu(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., ContextMenu] | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], ContextMenu]:
        """A decorator that adds a context menu command.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`ContextMenu`] | :data:`None`
            The class of the command. Defaults to :attr:`context_menu_cls`.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CommandCallback], :class:`ContextMenu`]
            The decorator that creates the command.
        """
        create = context_menu(name, cls=cls or self.context_menu_cls, **options)
        return added(create, self.add)

    @overload
    def group(
        self,
        name: str,
        description: str = "...",
        *,
        cls: None = None,
        **options: Unpack[GroupOptions],
    ) -> Group: ...
    @overload
    def group[G: Group](
        self,
        name: str,
        description: str = "...",
        *,
        cls: Callable[..., G],
        **options: Unpack[GroupOptions],
    ) -> G: ...
    def group(
        self,
        name: str,
        description: str = "...",
        *,
        cls: Callable[..., Group] | None = None,
        **options: Unpack[GroupOptions],
    ) -> Group:
        """Creates a group and adds it to the tree.

        Parameters
        -----------
        name: :class:`str`
            The group's name.
        description: :class:`str`
            The group's description.
        cls: Callable[..., :class:`Group`] | :data:`None`
            The class of the group. Defaults to :attr:`group_cls`.
        **options: Unpack[GroupOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``, and ``aliases``.

        Returns
        --------
        :class:`Group`
            The created group.
        """
        group = _created(cls or self.group_cls, Group, name, description, **options)
        self.add(group)
        return group

    def error[F: CoroutineFunction](self, func: F) -> F:
        """A decorator that registers the error handler used by commands without one, if their groups
        and bundle do not have one either.

        The coroutine receives the same object as the callback of the command, which is an
        :class:`Interaction` or :class:`Context`, and the exception.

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
        check_callback(func)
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
            (
                scope,
                [
                    payload
                    for command in self._scope(scope)
                    if (payload := self._payload(command)) is not None
                ],
            )
            for scope in scopes
        ]
        registered: list[ApplicationCommand] = []
        for scope, payload in payloads:
            registered += await http.sync_commands(payload, guild_id=scope)
        return registered

    @staticmethod
    def _payload(command: AnyCommand) -> dict[str, Any] | None:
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
        if isinstance(command, Group) and not command._has_slash_commands:
            return None
        return command.to_dict()

    async def dispatch(self, interaction: Interaction) -> bool:
        """|coro|

        Calls the command an interaction belongs to, or responds with the values suggested for
        its option. Nothing is suggested to users who do not pass the checks of the command.

        Exceptions are passed to the error handler of the command, of its groups, of its bundle or
        of the tree. They are raised if there is none.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction to handle.

        Returns
        --------
        :class:`bool`
            Whether the interaction belongs to a command in the tree. :exc:`UnknownCommand` or
            :exc:`UnsyncedCommand` is passed to the error handlers if it does not.
        """
        data, path = interaction.data, interaction.command_path
        if data is None or not path:
            return False
        command = self._find(path, data.kind, data.guild_id)
        if not isinstance(command, (Command, ContextMenu)):
            await self._reject(interaction, path, data.kind, data.guild_id)
            return False
        context = self._context(command, interaction)
        try:
            if interaction.kind != InteractionType.APPLICATION_COMMAND_AUTOCOMPLETE:
                await command._invoke(context, self)
            elif isinstance(command, Command):
                allowed = await passes_checks(context, self)
                choices = await command.suggest(interaction) if allowed else []
                await interaction.autocomplete([choice.to_dict() for choice in choices])
        except Exception as error:
            target = context if command._uses_context else interaction
            await handle_error(target, error, command, self)
        return True

    async def _reject(
        self, interaction: Interaction, path: list[str], kind: Any, guild_id: int | None
    ) -> None:
        name = " ".join(path)
        closest = None
        for length in range(len(path), 0, -1):
            closest = closest or self._find(path[:length], kind, guild_id)
        same = (c for c in self._commands if c.type == kind and c.name == path[0])
        moved = next(same, None)
        error: UnknownCommand | UnsyncedCommand
        if closest is not None:
            reason = f"{name!r} is not a slash command"
            error = UnsyncedCommand(closest, reason)
        elif moved is not None:
            place = "globally" if guild_id is None else f"in the guild {guild_id}"
            error = UnsyncedCommand(moved, f"it is also registered {place}")
        else:
            error = UnknownCommand(name)
        node = closest or moved
        target = interaction
        if node is not None and node._uses_context:
            target = self._context(None, interaction)
        await handle_error(target, error, node, self)
