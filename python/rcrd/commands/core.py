"""Slash commands, command groups and context menu commands."""

from __future__ import annotations

import inspect
import typing
from collections.abc import Awaitable, Callable, Iterable, Mapping, Sequence
from typing import TYPE_CHECKING, Any, TypedDict, Unpack

from .._rcrd import Member, Message, User
from .._typing import CoroutineFunction
from ..enums import (
    ApplicationCommandOptionType,
    ApplicationCommandType,
    ApplicationIntegrationType,
    InteractionContextType,
    Permissions,
)
from .options import (
    MAX_CHOICES,
    AutocompleteCallback,
    Choice,
    CommandParameter,
    _unwrap,
    check_description,
    check_name,
    parse_docstring,
    shorten,
)

if TYPE_CHECKING:
    from .._rcrd import Interaction
    from ..protocols import SnowflakeLike

__all__ = ("Command", "ContextMenu", "Group")

type CommandCallback = CoroutineFunction
"""A coroutine function that handles a command. It receives the interaction and the values of the options."""

type ErrorCallback = Callable[[Interaction, Exception], Awaitable[Any]]
"""A coroutine function that handles the exceptions of a command. It receives the interaction and the exception."""

MAX_OPTIONS = 25
"""The number of options a command can have, and of commands in a group."""


class CommandOptions(TypedDict, total=False):
    """The settings shared by every type of command. They are described in :class:`BaseCommand`."""

    guilds: Iterable[SnowflakeLike] | None
    """The guilds the command is registered to."""
    default_member_permissions: Permissions | int | None
    """The permissions a member needs to use the command."""
    nsfw: bool
    """Whether the command can only be used in age-restricted channels."""
    contexts: Sequence[InteractionContextType] | None
    """The contexts in which the command can be used."""
    integration_types: Sequence[ApplicationIntegrationType] | None
    """The installation types the command is available for."""
    name_localizations: Mapping[str, str] | None
    """The translations of the name."""
    description_localizations: Mapping[str, str] | None
    """The translations of the description."""


def _check_callback(callback: Any) -> str:
    """Checks that a callback is a coroutine function.

    Parameters
    -----------
    callback: Any
        The callback to check.

    Raises
    -------
    TypeError
        The callback is not a coroutine function.

    Returns
    --------
    :class:`str`
        The name of the callback.
    """
    name = getattr(callback, "__name__", repr(callback))
    if not inspect.iscoroutinefunction(callback):
        raise TypeError(f"{name} must be an async function")
    return name


def _parameters(callback: Any) -> list[tuple[inspect.Parameter, Any]]:
    """Returns the parameters of a callback after the interaction, with their annotations.

    Parameters
    -----------
    callback: Any
        The callback of the command.

    Raises
    -------
    TypeError
        The callback does not accept the interaction.

    Returns
    --------
    list[tuple[:class:`inspect.Parameter`, Any]]
        The parameters and their evaluated annotations.
    """
    parameters = list(inspect.signature(callback).parameters.values())
    if not parameters or parameters[0].kind not in (
        inspect.Parameter.POSITIONAL_ONLY,
        inspect.Parameter.POSITIONAL_OR_KEYWORD,
    ):
        raise TypeError(
            f"{callback.__name__} must accept the interaction as its first parameter"
        )
    # Only the options are evaluated, so the interaction can be imported for type checking only.
    function = inspect.unwrap(getattr(callback, "__func__", callback))
    annotations = {
        name: value
        for name, value in function.__annotations__.items()
        if name in {p.name for p in parameters[1:]}
    }
    holder = type("Options", (), {"__annotations__": annotations})
    hints = typing.get_type_hints(
        holder, globalns=function.__globals__, localns={}, include_extras=True
    )
    return [
        (parameter, hints.get(parameter.name, inspect.Parameter.empty))
        for parameter in parameters[1:]
    ]


class BaseCommand:
    """The base class of commands and groups.

    Parameters
    -----------
    name: :class:`str`
        The command's name.
    description: :class:`str`
        The command's description.
    guilds: Iterable[:class:`SnowflakeLike`] | :data:`None`
        The guilds the command is registered to. The command is global if this is :data:`None`.
    default_member_permissions: :class:`Permissions` | :class:`int` | :data:`None`
        The permissions a member needs to use the command. Guilds can override them.
    nsfw: :class:`bool`
        Whether the command can only be used in age-restricted channels.
    contexts: Sequence[:class:`InteractionContextType`] | :data:`None`
        The contexts in which the command can be used.
    integration_types: Sequence[:class:`ApplicationIntegrationType`] | :data:`None`
        The installation types the command is available for.
    name_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
        The translations of the name, mapped by :class:`Locale`.
    description_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
        The translations of the description, mapped by :class:`Locale`.
    """

    type: ApplicationCommandType = ApplicationCommandType.CHAT_INPUT
    """The type of the command."""

    def __init__(
        self,
        name: str,
        description: str,
        *,
        guilds: Iterable[SnowflakeLike] | None = None,
        default_member_permissions: Permissions | int | None = None,
        nsfw: bool = False,
        contexts: Sequence[InteractionContextType] | None = None,
        integration_types: Sequence[ApplicationIntegrationType] | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> None:
        """Creates a command. The parameters are described in the class."""
        self.name = name
        """:class:`str`: The command's name."""
        self.description = description
        """:class:`str`: The command's description."""
        self.guild_ids: frozenset[int] = frozenset(
            _snowflake(guild) for guild in guilds or ()
        )
        """frozenset[:class:`int`]: The IDs of the guilds the command is registered to. The command is global if this is empty."""
        self.default_member_permissions = default_member_permissions
        """:class:`Permissions` | :class:`int` | :data:`None`: The permissions a member needs to use the command."""
        self.nsfw = nsfw
        """:class:`bool`: Whether the command can only be used in age-restricted channels."""
        self.contexts = contexts
        """Sequence[:class:`InteractionContextType`] | :data:`None`: The contexts in which the command can be used."""
        self.integration_types = integration_types
        """Sequence[:class:`ApplicationIntegrationType`] | :data:`None`: The installation types the command is available for."""
        self.name_localizations = name_localizations
        """Mapping[:class:`str`, :class:`str`] | :data:`None`: The translations of the name."""
        self.description_localizations = description_localizations
        """Mapping[:class:`str`, :class:`str`] | :data:`None`: The translations of the description."""
        self.parent: Group | None = None
        """:class:`Group` | :data:`None`: The group the command belongs to."""
        self._error_handler: ErrorCallback | None = None

    def __repr__(self) -> str:
        """Returns the representation of the command."""
        return f"<{type(self).__name__} name={self.qualified_name!r}>"

    @property
    def qualified_name(self) -> str:
        """:class:`str`: The command's name, with the names of its groups."""
        return (
            self.name
            if self.parent is None
            else f"{self.parent.qualified_name} {self.name}"
        )

    def error[F: CoroutineFunction](self, func: F) -> F:
        """A decorator that registers the error handler of the command.

        The coroutine receives the interaction and the exception. The error handler of a group is
        also used by its commands, unless they have their own.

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

    def find(self, path: Sequence[str]) -> BaseCommand | None:
        """Returns the command with the given path below this one.

        Parameters
        -----------
        path: Sequence[:class:`str`]
            The names of the group and subcommand. The command itself is returned if this is empty.

        Returns
        --------
        :class:`BaseCommand` | :data:`None`
            The command, if it exists.
        """
        return None if path else self

    def _options(self) -> list[dict[str, Any]]:
        """Returns the options of the command in Discord's format."""
        return []

    def to_dict(self) -> dict[str, Any]:
        """Converts the command to a dictionary in Discord's format.

        Returns
        --------
        dict[:class:`str`, Any]
            The data used to register the command.
        """
        permissions = self.default_member_permissions
        data: dict[str, Any] = {
            "type": int(self.type),
            "name": self.name,
            "description": self.description,
            "options": self._options(),
            "default_member_permissions": None
            if permissions is None
            else str(int(permissions)),
            "nsfw": self.nsfw,
            "contexts": None
            if self.contexts is None
            else [int(context) for context in self.contexts],
            "integration_types": None
            if self.integration_types is None
            else [int(kind) for kind in self.integration_types],
            "name_localizations": self.name_localizations
            and dict(self.name_localizations),
            "description_localizations": self.description_localizations
            and dict(self.description_localizations),
        }
        return {key: value for key, value in data.items() if value is not None}

    def _to_option(self, kind: ApplicationCommandOptionType) -> dict[str, Any]:
        """Converts the command to the option that represents it inside a group.

        Parameters
        -----------
        kind: :class:`ApplicationCommandOptionType`
            The type of the option.

        Returns
        --------
        dict[:class:`str`, Any]
            The data of the option.
        """
        keys = (
            "name",
            "description",
            "options",
            "name_localizations",
            "description_localizations",
        )
        data = self.to_dict()
        return {"type": int(kind), **{key: data[key] for key in keys if key in data}}


def _snowflake(value: SnowflakeLike) -> int:
    """Returns the ID of an object.

    Parameters
    -----------
    value: :class:`SnowflakeLike`
        The ID or the object.

    Returns
    --------
    :class:`int`
        The ID.
    """
    return int(value) if isinstance(value, (int, str)) else value.id


class Command(BaseCommand):
    """Represents a slash command.

    The parameters of the callback after the interaction are converted to the options of the
    command. These annotations are supported:

    - :class:`str`, :class:`int`, :class:`float` and :class:`bool`
    - :class:`User`, :class:`Member`, :class:`Role` and unions of them
    - :class:`Channel` and its subclasses, which limit the types of channels
    - :class:`Attachment`
    - ``Literal`` and enums, whose values are shown as choices

    Parameters that have a default value or accept :data:`None` are optional. :class:`Option` can
    be used with ``Annotated`` to change the settings of an option.

    Parameters
    -----------
    callback: Callable[..., Awaitable[Any]]
        The coroutine that is called when the command is used.
    name: :class:`str` | :data:`None`
        The command's name. Defaults to the name of the callback.
    description: :class:`str` | :data:`None`
        The command's description. Defaults to the first paragraph of the callback's docstring.
    **options: Unpack[CommandOptions]
        The other parameters of :class:`BaseCommand`.

    Raises
    -------
    TypeError
        The callback is not a coroutine, or its signature is not supported.
    ValueError
        Discord does not accept the name, description or options.
    """

    def __init__(
        self,
        callback: CommandCallback,
        *,
        name: str | None = None,
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> None:
        """Creates a command and converts the parameters of the callback to options."""
        callback_name = _check_callback(callback)
        summary, documented = parse_docstring(callback)
        super().__init__(
            check_name(name or callback_name),
            shorten(summary) if description is None else check_description(description),
            **options,
        )
        self.callback = callback
        """Callable[..., Awaitable[Any]]: The coroutine that is called when the command is used."""
        self.parameters: dict[str, CommandParameter] = {}
        """dict[:class:`str`, :class:`CommandParameter`]: The options of the command, mapped by name."""
        self._autocompleters: dict[str, AutocompleteCallback] = {}

        for parameter, annotation in _parameters(callback):
            try:
                option = CommandParameter.create(
                    parameter, annotation, documented.get(parameter.name, "")
                )
            except (TypeError, ValueError) as error:
                raise type(error)(
                    f"{callback_name}, parameter {parameter.name!r}: {error}"
                ) from error
            if option.name in self.parameters:
                raise ValueError(
                    f"{callback_name} has two options called {option.name!r}"
                )
            self.parameters[option.name] = option
            if option.settings.autocomplete is not None:
                self.autocomplete(option.name)(option.settings.autocomplete)
        if len(self.parameters) > MAX_OPTIONS:
            raise ValueError(f"{callback_name} has more than {MAX_OPTIONS} options")

    def autocomplete[F: CoroutineFunction](self, option: str) -> Callable[[F], F]:
        """A decorator that registers the coroutine that suggests values for an option.

        The coroutine receives the interaction and the text typed so far. It returns up to 25
        values or :class:`Choice` objects. The other options are available in
        :attr:`Interaction.command_options`.

        Parameters
        -----------
        option: :class:`str`
            The name of the option or of its parameter.

        Raises
        -------
        TypeError
            The function is not a coroutine, or the option does not support autocomplete.
        ValueError
            The command does not have the option.

        Returns
        --------
        Callable[[F], F]
            The decorator that registers the coroutine.
        """
        found = next(
            (
                item
                for item in self.parameters.values()
                if option in (item.name, item.parameter)
            ),
            None,
        )
        if found is None:
            raise ValueError(f"{self.name} does not have an option called {option!r}")
        found.check_autocomplete()

        def decorator(func: F) -> F:
            """Registers the coroutine."""
            _check_callback(func)
            self._autocompleters[found.name] = func
            return func

        return decorator

    def _options(self) -> list[dict[str, Any]]:
        """Returns the options of the command in Discord's format."""
        # Discord requires the required options to come first.
        parameters = sorted(
            self.parameters.values(), key=lambda parameter: not parameter.required
        )
        return [
            parameter.to_dict(autocomplete=parameter.name in self._autocompleters)
            for parameter in parameters
        ]

    async def invoke(self, interaction: Interaction) -> None:
        """|coro|

        Calls the callback with the values in an interaction.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction created by the command.
        """
        options = interaction.command_options
        values = {
            parameter.parameter: parameter.value(options)
            for parameter in self.parameters.values()
        }
        await self.callback(interaction, **values)

    async def suggest(self, interaction: Interaction) -> list[Choice]:
        """|coro|

        Returns the values suggested for the option the user is typing in.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The autocomplete interaction.

        Returns
        --------
        list[:class:`Choice`]
            The suggested choices, up to 25.
        """
        focused = interaction.focused_option
        callback = None if focused is None else self._autocompleters.get(focused[0])
        if focused is None or callback is None:
            return []
        return [Choice.of(value) for value in await callback(interaction, focused[1])][
            :MAX_CHOICES
        ]


class ContextMenu(BaseCommand):
    """Represents a command in the context menu of users or messages.

    The callback receives the interaction and the object the command was used on. The annotation
    of the second parameter determines the type of the command: :class:`Message` creates a message
    command, while :class:`User`, :class:`Member` or a union of both creates a user command.

    Parameters
    -----------
    callback: Callable[..., Awaitable[Any]]
        The coroutine that is called when the command is used.
    name: :class:`str` | :data:`None`
        The command's name, which can have spaces and uppercase letters. Defaults to the name of
        the callback.
    **options: Unpack[CommandOptions]
        The other parameters of :class:`BaseCommand`.

    Raises
    -------
    TypeError
        The callback is not a coroutine, or its signature is not supported.
    ValueError
        Discord does not accept the name.
    """

    def __init__(
        self,
        callback: CommandCallback,
        *,
        name: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> None:
        """Creates a command and determines its type from the callback."""
        callback_name = _check_callback(callback)
        name = name or callback_name
        if not 1 <= len(name) <= 32:
            raise ValueError(f"names must have 1 to 32 characters, got {name!r}")
        super().__init__(name, "", **options)
        self.callback = callback
        """Callable[..., Awaitable[Any]]: The coroutine that is called when the command is used."""
        parameters = _parameters(callback)
        if len(parameters) != 1:
            raise TypeError(
                f"{callback_name} must accept the interaction and the user or message"
            )
        self._classes = set(_unwrap(parameters[0][1])[0])
        if self._classes == {Message}:
            self.type = ApplicationCommandType.MESSAGE
        elif self._classes <= {User, Member}:
            self.type = ApplicationCommandType.USER
        else:
            raise TypeError(
                f"{callback_name}: the second parameter must be annotated with User, Member or Message"
            )

    async def invoke(self, interaction: Interaction) -> None:
        """|coro|

        Calls the callback with the target of an interaction.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction created by the command.

        Raises
        -------
        TypeError
            The callback requires a member, but the user is not in the guild.
        """
        target: Any = interaction.target
        if isinstance(target, Member) and Member not in self._classes:
            target = target.user
        elif isinstance(target, User) and User not in self._classes:
            raise TypeError(f"the user {target.id} is not a member of the guild")
        await self.callback(interaction, target)


class Group(BaseCommand):
    """Represents a group of slash commands. The group itself cannot be used.

    Groups can contain other groups, which can only contain commands.

    .. code-block:: python3

        admin = commands.Group("admin", "Moderation commands.")

        @admin.command()
        async def kick(interaction: rcrd.Interaction, member: rcrd.Member) -> None:
            \"\"\"Kicks a member.\"\"\"
            await member.kick()
            await interaction.respond("Done.", ephemeral=True)

        client.commands.add(admin)

    Parameters
    -----------
    name: :class:`str`
        The group's name.
    description: :class:`str`
        The group's description.
    **options: Unpack[CommandOptions]
        The other parameters of :class:`BaseCommand`.

    Raises
    -------
    ValueError
        Discord does not accept the name or description.
    """

    def __init__(
        self, name: str, description: str = "...", **options: Unpack[CommandOptions]
    ) -> None:
        """Creates a group without commands."""
        super().__init__(check_name(name), check_description(description), **options)
        self.commands: dict[str, Command | Group] = {}
        """dict[:class:`str`, :class:`Command` | :class:`Group`]: The commands in the group, mapped by name."""

    def add(self, command: Command | Group) -> None:
        """Adds a command or another group.

        Parameters
        -----------
        command: :class:`Command` | :class:`Group`
            The command to add.

        Raises
        -------
        TypeError
            The object cannot be added to a group.
        ValueError
            The name is already used, the command belongs to another group, or the groups are
            nested too deeply.
        """
        if not isinstance(command, (Command, Group)):
            raise TypeError(f"{command!r} cannot be added to a group")
        if command.parent is not None:
            raise ValueError(f"{command.name!r} already belongs to a group")
        if command.name in self.commands:
            raise ValueError(
                f"{self.qualified_name!r} already has a command called {command.name!r}"
            )
        nested = isinstance(command, Group) and any(
            isinstance(child, Group) for child in command.commands.values()
        )
        if isinstance(command, Group) and (self.parent is not None or nested):
            raise ValueError("groups can only be nested once")
        if len(self.commands) >= MAX_OPTIONS:
            raise ValueError(
                f"{self.qualified_name!r} already has {MAX_OPTIONS} commands"
            )
        command.parent = self
        self.commands[command.name] = command

    def command(
        self,
        name: str | None = None,
        *,
        description: str | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> Callable[[CommandCallback], Command]:
        """A decorator that adds a command to the group.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        name_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
            The translations of the name, mapped by :class:`Locale`.
        description_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
            The translations of the description, mapped by :class:`Locale`.

        Returns
        --------
        Callable[[CommandCallback], :class:`Command`]
            The decorator that creates the command.
        """

        def decorator(callback: CommandCallback) -> Command:
            """Creates the command and adds it to the group."""
            command = Command(
                callback,
                name=name,
                description=description,
                name_localizations=name_localizations,
                description_localizations=description_localizations,
            )
            self.add(command)
            return command

        return decorator

    def group(self, name: str, description: str = "...") -> Group:
        """Creates a group and adds it to this one.

        Parameters
        -----------
        name: :class:`str`
            The group's name.
        description: :class:`str`
            The group's description.

        Returns
        --------
        :class:`Group`
            The created group.
        """
        group = Group(name, description)
        self.add(group)
        return group

    def find(self, path: Sequence[str]) -> BaseCommand | None:
        """Returns the command with the given path below this one.

        Parameters
        -----------
        path: Sequence[:class:`str`]
            The names of the group and subcommand. The group itself is returned if this is empty.

        Returns
        --------
        :class:`BaseCommand` | :data:`None`
            The command, if it exists.
        """
        if not path:
            return self
        child = self.commands.get(path[0])
        return None if child is None else child.find(path[1:])

    def _options(self) -> list[dict[str, Any]]:
        """Returns the commands in the group as options in Discord's format."""
        kinds = ApplicationCommandOptionType
        return [
            child._to_option(
                kinds.SUB_COMMAND_GROUP
                if isinstance(child, Group)
                else kinds.SUB_COMMAND
            )
            for child in self.commands.values()
        ]


type AnyCommand = Command | ContextMenu | Group
"""Any command that can be added to a :class:`CommandTree`."""
