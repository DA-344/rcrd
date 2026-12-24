"""Slash commands, command groups and context menu commands."""

from __future__ import annotations

import inspect
import re
from collections.abc import Awaitable, Callable, Iterable, Iterator, Mapping, Sequence
from types import MappingProxyType
from typing import (
    TYPE_CHECKING,
    Any,
    ClassVar,
    Self,
    TypedDict,
    Unpack,
    cast,
    overload,
)

from .._rcrd import Member, Message, User
from .._typing import (
    Bindable,
    CoroutineFunction,
    added,
    bind_callback,
    callback_parameters,
    check_callback,
    class_templates,
)
from ..enums import (
    ApplicationCommandOptionType,
    ApplicationCommandType,
    ApplicationIntegrationType,
    InteractionContextType,
    Permissions,
)
from .context import Context
from .errors import UnsyncedCommand
from .hooks import Hook, HookHolder, run_command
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
    from .._rcrd import Interaction, InteractionData
    from ..bundles import Bundle
    from ..protocols import SnowflakeLike
    from .prefixed import Duet, PrefixCommand
    from .tree import CommandTree

__all__ = ("Command", "ContextMenu", "Group", "command", "context_menu")

type CommandCallback = CoroutineFunction

type ErrorCallback = Callable[..., Awaitable[Any]]

MAX_OPTIONS = 25


class SharedOptions(TypedDict, total=False):
    """The settings shared by slash commands and prefix commands. They are described in :class:`CommandNode`."""

    guilds: Iterable[SnowflakeLike] | None
    """The guilds the command is registered to."""
    default_member_permissions: Permissions | int | None
    """The permissions a member needs to use the command."""
    nsfw: bool
    """Whether the command can only be used in age-restricted channels."""
    contexts: Sequence[InteractionContextType] | None
    """The contexts in which the command can be used."""


class CommandOptions(SharedOptions, total=False):
    """The settings shared by every type of command. They are described in :class:`BaseCommand`."""

    integration_types: Sequence[ApplicationIntegrationType] | None
    """The installation types the command is available for."""
    name_localizations: Mapping[str, str] | None
    """The translations of the name."""
    description_localizations: Mapping[str, str] | None
    """The translations of the description."""


class GroupOptions(CommandOptions, total=False):
    """The settings of groups. The others are described in :class:`BaseCommand`."""

    aliases: Iterable[str]
    """The other names that can be used with a prefix."""


def create_parameters(
    callback: CommandCallback,
    documented: Mapping[str, str],
    *,
    allow_variadic: bool = False,
) -> dict[str, CommandParameter]:
    callback_name = getattr(callback, "__name__", repr(callback))
    parameters: dict[str, CommandParameter] = {}
    for parameter, annotation in callback_parameters(callback):
        try:
            option = CommandParameter.create(
                parameter, annotation, documented.get(parameter.name, "")
            )
            if option.variadic and not allow_variadic:
                raise TypeError("*args can only be used in prefix commands")
        except (TypeError, ValueError) as error:
            raise type(error)(
                f"{callback_name}, parameter {parameter.name!r}: {error}"
            ) from error
        if option.name in parameters:
            raise ValueError(f"{callback_name} has two options called {option.name!r}")
        parameters[option.name] = option
    if len(parameters) > MAX_OPTIONS:
        raise ValueError(f"{callback_name} has more than {MAX_OPTIONS} options")
    return parameters


def _check_aliases(aliases: Iterable[str]) -> tuple[str, ...]:
    if isinstance(aliases, str):
        raise TypeError("aliases must be a list of strings")
    return tuple(check_name(alias) for alias in aliases)


def _snowflake(value: SnowflakeLike) -> int:
    return int(value) if isinstance(value, (int, str)) else value.id


class CommandNode(Bindable, HookHolder):
    """The base class of every command and group.

    Commands can be navigated like paths:

    .. code-block:: python3

        ban = client.commands / "mod" / "users" / "ban"
        ban.parent          # <Group name='mod users'>
        ban.parents         # (<Group name='mod users'>, <Group name='mod'>)
        ban.root            # <Group name='mod'>
        ban.parts           # ('mod', 'users', 'ban')
        ban.qualified_name  # 'mod users ban'

    Parameters
    -----------
    name: :class:`str`
        The command's name.
    guilds: Iterable[:class:`SnowflakeLike`] | :data:`None`
        The guilds the command can be used in.
    default_member_permissions: :class:`Permissions` | :class:`int` | :data:`None`
        The permissions a member needs to use the command.
    nsfw: :class:`bool`
        Whether the command can only be used in age-restricted channels.
    contexts: Sequence[:class:`InteractionContextType`] | :data:`None`
        The contexts in which the command can be used.
    """

    _uses_context: ClassVar[bool] = False
    description: str
    """The command's description."""
    parameters: Mapping[str, CommandParameter] = MappingProxyType({})
    """The options of the command, mapped by name. Groups and context menu commands do not have any."""

    def __init__(
        self,
        name: str,
        *,
        guilds: Iterable[SnowflakeLike] | None = None,
        default_member_permissions: Permissions | int | None = None,
        nsfw: bool = False,
        contexts: Sequence[InteractionContextType] | None = None,
    ) -> None:
        """Creates a node without a group."""
        self.name = name
        """:class:`str`: The command's name."""
        self.guild_ids: frozenset[int] = frozenset(
            _snowflake(guild) for guild in guilds or ()
        )
        """frozenset[:class:`int`]: The IDs of the guilds the command can be used in. The command is global if this is empty."""
        self.default_member_permissions = default_member_permissions
        """:class:`Permissions` | :class:`int` | :data:`None`: The permissions a member needs to use the command."""
        self.nsfw = nsfw
        """:class:`bool`: Whether the command can only be used in age-restricted channels."""
        self.contexts = contexts
        """Sequence[:class:`InteractionContextType`] | :data:`None`: The contexts in which the command can be used."""
        self.parent: Group | None = None
        """:class:`Group` | :data:`None`: The group the command belongs to."""
        self.bundle: Bundle | None = None
        """:class:`Bundle` | :data:`None`: The bundle the command was defined in."""
        self._hooks: list[Hook] = []
        self._error_handler: ErrorCallback | None = None

    def __repr__(self) -> str:
        return f"<{type(self).__name__} name={self.qualified_name!r}>"

    def error[F: CoroutineFunction](self, func: F) -> F:
        """A decorator that registers the error handler of the command.

        The coroutine receives the same object as the callback of the command, which is an
        :class:`Interaction` or :class:`Context`, and the exception. The error handler of a group
        is also used by its commands, unless they have their own. See :func:`error_handler` for the
        order of the handlers. Exceptions are raised if there is none.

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

    def __truediv__(self, name: str) -> CommandNode:
        """Returns the command with the given name below this one.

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
        found = self.find(name.split())
        if found is None:
            raise KeyError(f"{self.qualified_name} {name}")
        return found

    @property
    def parents(self) -> tuple[Group, ...]:
        """tuple[:class:`Group`, ...]: The groups the command belongs to, starting with the closest one."""
        parents: list[Group] = []
        current = self.parent
        while current is not None:
            parents.append(current)
            current = current.parent
        return tuple(parents)

    @property
    def root(self) -> CommandNode:
        """:class:`CommandNode`: The outermost group, or the command itself if it does not have one."""
        return self if self.parent is None else self.parent.root

    @property
    def parts(self) -> tuple[str, ...]:
        """tuple[:class:`str`, ...]: The names of the groups, followed by the command's name."""
        return (*(group.name for group in reversed(self.parents)), self.name)

    @property
    def qualified_name(self) -> str:
        """:class:`str`: The command's name, with the names of its groups."""
        return " ".join(self.parts)

    @property
    def usage(self) -> str:
        """:class:`str`: The command's name and options, such as ``ban <member> [reason]``. Options
        that accept several values are shown as ``[members...]``.
        """
        options = (
            f"<{option.name}>"
            if option.required
            else f"[{option.name}{'...' if option.variadic else ''}]"
            for option in self.parameters.values()
        )
        return " ".join((self.qualified_name, *options))

    def find(self, path: Sequence[str]) -> CommandNode | None:
        """Returns the command with the given path below this one.

        Parameters
        -----------
        path: Sequence[:class:`str`]
            The names of the group and subcommand. The command itself is returned if this is empty.

        Returns
        --------
        :class:`CommandNode` | :data:`None`
            The command, if it exists.
        """
        return None if path else self

    def _bind(self, instance: Any, bound: dict[int, Any]) -> Self:
        result = super()._bind(instance, bound)
        result.parent = None
        result._hooks = [hook._bind(instance, bound) for hook in self._hooks]
        return result


class BaseCommand(CommandNode):
    """The base class of application commands and groups.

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
        CommandNode.__init__(
            self,
            name,
            guilds=guilds,
            default_member_permissions=default_member_permissions,
            nsfw=nsfw,
            contexts=contexts,
        )
        self.description = description
        """:class:`str`: The command's description."""
        self.integration_types = integration_types
        """Sequence[:class:`ApplicationIntegrationType`] | :data:`None`: The installation types the command is available for."""
        self.name_localizations = name_localizations
        """Mapping[:class:`str`, :class:`str`] | :data:`None`: The translations of the name."""
        self.description_localizations = description_localizations
        """Mapping[:class:`str`, :class:`str`] | :data:`None`: The translations of the description."""

    def _options(self) -> list[dict[str, Any]]:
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
        keys = (
            "name",
            "description",
            "options",
            "name_localizations",
            "description_localizations",
        )
        data = self.to_dict()
        return {"type": int(kind), **{key: data[key] for key in keys if key in data}}


def _leaf_options(data: InteractionData) -> dict[str, dict[str, Any]]:
    kinds = ApplicationCommandOptionType
    options = data.options
    while options and options[0]["type"] in (
        kinds.SUB_COMMAND,
        kinds.SUB_COMMAND_GROUP,
    ):
        options = options[0].get("options") or []
    return {option["name"]: option for option in options}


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
    be used with ``Annotated`` to change the settings of an option, and a :class:`Converter` to
    create other types from a text.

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
        callback_name = check_callback(callback)
        summary, documented = parse_docstring(callback)
        super().__init__(
            check_name(name or callback_name),
            shorten(summary) if description is None else check_description(description),
            **options,
        )
        self.callback = callback
        """Callable[..., Awaitable[Any]]: The coroutine that is called when the command is used."""
        self.parameters = create_parameters(callback, documented)
        """dict[:class:`str`, :class:`CommandParameter`]: The options of the command, mapped by name."""
        self._autocompleters: dict[str, AutocompleteCallback] = {}

        for option in self.parameters.values():
            if option.settings.autocomplete is not None:
                self.autocomplete(option.name)(option.settings.autocomplete)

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
            check_callback(func)
            self._autocompleters[found.name] = func
            return func

        return decorator

    def _options(self) -> list[dict[str, Any]]:
        # Discord requires the required options to come first.
        parameters = sorted(
            self.parameters.values(), key=lambda parameter: not parameter.required
        )
        return [
            parameter.to_dict(autocomplete=parameter.name in self._autocompleters)
            for parameter in parameters
        ]

    async def _values(self, context: Context) -> dict[str, Any]:
        interaction = context._used_interaction
        given = {} if interaction.data is None else _leaf_options(interaction.data)
        for name, option in given.items():
            parameter = self.parameters.get(name)
            reason = (
                f"the option {name!r} does not exist"
                if parameter is None
                else parameter.mismatch(option["type"], option.get("value"))
            )
            if reason is not None:
                raise UnsyncedCommand(self, reason)
        for parameter in self.parameters.values():
            if parameter.required and parameter.name not in given:
                raise UnsyncedCommand(
                    self, f"the option {parameter.name!r} is required but missing"
                )
        options = interaction.command_options
        values: dict[str, Any] = {}
        for parameter in self.parameters.values():
            value = parameter.value(options)
            if parameter.converter is not None and parameter.name in options:
                value = await parameter.convert(context, value)
            values[parameter.parameter] = value
        return values

    def _bind(self, instance: Any, bound: dict[int, Any]) -> Self:
        result = super()._bind(instance, bound)
        result._autocompleters = {
            name: bind_callback(callback, instance)
            for name, callback in self._autocompleters.items()
        }
        return result

    async def _invoke(self, context: Context, tree: CommandTree | None) -> None:
        interaction = context._used_interaction
        await run_command(
            context,
            tree,
            lambda: self._values(context),
            lambda values: self.callback(interaction, **values),
        )

    async def invoke(self, interaction: Interaction) -> None:
        """|coro|

        Calls the command with the values in an interaction. The checks and hooks of the client
        are not called.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction created by the command.
        """
        await self._invoke(Context(self, interaction=interaction), None)

    async def suggest(self, interaction: Interaction) -> list[Choice]:
        """|coro|

        Returns the values suggested for the option the user is typing in.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The autocomplete interaction.

        Raises
        -------
        UnsyncedCommand
            Values are not suggested for the option.

        Returns
        --------
        list[:class:`Choice`]
            The suggested choices, up to 25.
        """
        focused = interaction.focused_option
        if focused is None:
            return []
        callback = self._autocompleters.get(focused[0])
        if callback is None:
            raise UnsyncedCommand(
                self, f"the option {focused[0]!r} does not have autocomplete"
            )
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
        callback_name = check_callback(callback)
        name = name or callback_name
        if not 1 <= len(name) <= 32:
            raise ValueError(f"names must have 1 to 32 characters, got {name!r}")
        super().__init__(name, "", **options)
        self.callback = callback
        """Callable[..., Awaitable[Any]]: The coroutine that is called when the command is used."""
        parameters = callback_parameters(callback)
        if len(parameters) != 1:
            raise TypeError(
                f"{callback_name} must accept the interaction and the user or message"
            )
        self._target_name = parameters[0][0].name
        self._classes = set(_unwrap(parameters[0][1])[0])
        if self._classes == {Message}:
            self.type = ApplicationCommandType.MESSAGE
        elif self._classes <= {User, Member}:
            self.type = ApplicationCommandType.USER
        else:
            raise TypeError(
                f"{callback_name}: the second parameter must be annotated with User, Member or Message"
            )

    async def _invoke(self, context: Context, tree: CommandTree | None) -> None:
        interaction = context._used_interaction

        def arguments() -> dict[str, Any]:
            target: Any = interaction.target
            if isinstance(target, Member) and Member not in self._classes:
                target = target.user
            elif isinstance(target, User) and User not in self._classes:
                raise TypeError(f"the user {target.id} is not a member of the guild")
            return {self._target_name: target}

        await run_command(
            context,
            tree,
            arguments,
            lambda values: self.callback(interaction, *values.values()),
        )

    async def invoke(self, interaction: Interaction) -> None:
        """|coro|

        Calls the command with the target of an interaction. The checks and hooks of the client
        are not called.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction created by the command.
        """
        await self._invoke(Context(self, interaction=interaction), None)


def _created[T](cls: Callable[..., T], expected: type, *args: Any, **kwargs: Any) -> T:
    created = cls(*args, **kwargs)
    if not isinstance(created, expected):
        raise TypeError(
            f"{cls!r} did not create a {expected.__name__}, got {created!r}"
        )
    return created


def check_templates(cls: type, templates: Mapping[str, Bindable], kind: str) -> None:
    roots = {id(value) for value in templates.values()}
    for name, value in templates.items():
        if isinstance(value, CommandNode) and id(value.root) not in roots:
            raise TypeError(
                f"{cls.__name__}.{name} belongs to the group {value.root.name!r}, which must be defined in the {kind}"
            )


class Group(BaseCommand):
    """Represents a group of slash commands. The group itself cannot be used.

    Groups can contain other groups, which can only contain commands. Duets and prefix commands in
    a group are used with its name, such as ``!admin kick``. A group that only has prefix commands is
    not registered on Discord.

    .. code-block:: python3

        admin = commands.Group("admin", "Moderation commands.")

        @admin.command()
        async def kick(interaction: rcrd.Interaction, member: rcrd.Member) -> None:
            \"\"\"Kicks a member.\"\"\"
            await member.kick()
            await interaction.respond("Done.", ephemeral=True)

        client.add(admin)

    :meth:`Client.create_group` creates a group and adds it to the client.

    A subclass can define its commands as methods, with the decorators that do not need a client.
    Every instance gets its own copies of them, whose callbacks receive the group as ``self``:

    .. code-block:: python3

        class Tags(rcrd.Group, name="tag", guilds=[GUILD_ID]):
            \"\"\"Commands for tags.\"\"\"

            def __init__(self, database: Database) -> None:
                super().__init__()
                self.database = database

            @rcrd.command()
            async def show(self, interaction: rcrd.Interaction, name: str) -> None:
                \"\"\"Shows a tag.\"\"\"
                await interaction.respond(await self.database.tag(name))

            edit = rcrd.Group("edit", "Changes tags.")

            @edit.command()
            async def rename(self, interaction: rcrd.Interaction, name: str, new_name: str) -> None:
                ...

            @rcrd.check
            async def is_staff(self, ctx: rcrd.Context) -> bool:
                return await self.database.is_staff(ctx.author)

        client.add(Tags(database))

    The settings given after the base class are used when the constructor does not receive them.
    The name defaults to the name of the class in lowercase and the description to the first
    paragraph of its docstring. Checks and hooks defined in the class apply to the commands of the
    group, and an :func:`error_handler` handles their errors. The commands cannot have the name of
    a method of :class:`Group`, which can be given with the ``name`` parameter of the decorator.

    The class attributes :attr:`command_cls`, :attr:`group_cls`, :attr:`duet_cls` and
    :attr:`prefix_command_cls` are the classes created by :meth:`command`, :meth:`group`,
    :meth:`duet` and :meth:`prefix_command`.

    Parameters
    -----------
    name: :class:`str` | :data:`None`
        The group's name. It can only be omitted in subclasses.
    description: :class:`str` | :data:`None`
        The group's description.
    aliases: Iterable[:class:`str`]
        The other names of the group. Like the ones of a :class:`Duet`, they can only be used with a
        prefix.
    **options: Unpack[CommandOptions]
        The other parameters of :class:`BaseCommand`.

    Raises
    -------
    ValueError
        Discord does not accept the name or description.
    TypeError
        The name is missing.
    """

    command_cls: ClassVar[type[Command]] = Command
    """The class of the commands created with :meth:`command`."""
    group_cls: ClassVar[type[Group]]
    """The class of the groups created with :meth:`group`."""
    duet_cls: ClassVar[type[Duet]]
    """The class of the duets created with :meth:`duet`."""
    prefix_command_cls: ClassVar[type[PrefixCommand]]
    """The class of the commands created with :meth:`prefix_command`."""
    _group_templates: ClassVar[dict[str, Bindable]] = {}
    _group_settings: ClassVar[dict[str, Any]] = {}

    def __init_subclass__(
        cls,
        *,
        name: str | None = None,
        description: str | None = None,
        **options: Unpack[GroupOptions],
    ) -> None:
        super().__init_subclass__()
        settings = {**cls._group_settings, **options}
        if name is not None:
            settings["name"] = check_name(name)
        if description is not None:
            settings["description"] = check_description(description)
        elif doc := vars(cls).get("__doc__"):
            summary = re.split(r"\n\s*\n", inspect.cleandoc(doc), maxsplit=1)[0]
            settings["description"] = shorten(summary)
        cls._group_settings = settings
        templates = class_templates(cls)
        from .prefixed import PrefixCommand

        for attribute, value in templates.items():
            if not isinstance(value, (Command, Group, PrefixCommand, Hook)):
                raise TypeError(
                    f"{cls.__name__}.{attribute} cannot be defined in a group; use a Bundle"
                )
            if hasattr(Group, attribute):
                raise TypeError(
                    f"{cls.__name__}.{attribute} replaces Group.{attribute}; give the command its name with the name parameter of the decorator"
                )
        check_templates(cls, templates, "group")
        cls._group_templates = templates

    def __init__(
        self,
        name: str | None = None,
        description: str | None = None,
        **options: Unpack[GroupOptions],
    ) -> None:
        """Creates a group, with the commands defined in its class. The parameters are described in the class."""
        settings: dict[str, Any] = {**type(self)._group_settings, **options}
        class_name = settings.pop("name", None)
        name = class_name if name is None else name
        default_description = settings.pop("description", "...")
        aliases = _check_aliases(settings.pop("aliases", ()))
        if name is None:
            if type(self) is Group:
                raise TypeError("Group() missing the name of the group")
            name = type(self).__name__.lower()
        super().__init__(
            check_name(name),
            check_description(
                default_description if description is None else description
            ),
            **settings,
        )
        self.aliases = aliases
        """tuple[:class:`str`, ...]: The other names that can be used with a prefix."""
        self.commands: dict[str, Command | Group | PrefixCommand] = {}
        """dict[:class:`str`, :class:`Command` | :class:`Group` | :class:`PrefixCommand`]: The commands in the group, mapped by name."""
        self._add_templates()

    def _add_templates(self) -> None:
        templates = type(self)._group_templates
        bound: dict[int, Any] = {}
        for template in templates.values():
            if id(template) in bound or (
                isinstance(template, CommandNode) and template.parent is not None
            ):
                continue
            item = template._bind(self, bound)
            if isinstance(item, Hook) and item.kind == "error":
                self._error_handler = item.callback
            elif isinstance(item, Hook):
                self._hooks.append(item)
            else:
                # The other templates were checked when the class was created.
                self.add(cast("Command | Group | PrefixCommand", item))
        for attribute, template in templates.items():
            setattr(self, attribute, bound[id(template)])

    def add(self, command: Command | Group | PrefixCommand) -> None:
        """Adds a command or another group.

        Parameters
        -----------
        command: :class:`Command` | :class:`Group` | :class:`PrefixCommand`
            The command to add.

        Raises
        -------
        TypeError
            The object cannot be added to a group.
        ValueError
            The name is already used, the command belongs to another group, or the groups are
            nested too deeply.
        """
        from .prefixed import PrefixCommand

        if not isinstance(command, (Command, Group, PrefixCommand)):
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
        registered = [
            child
            for child in self.commands.values()
            if not isinstance(child, PrefixCommand)
        ]
        if len(registered) >= MAX_OPTIONS and not isinstance(command, PrefixCommand):
            raise ValueError(
                f"{self.qualified_name!r} already has {MAX_OPTIONS} commands"
            )
        command.parent = self
        self.commands[command.name] = command

    @overload
    def command(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        description: str | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> Callable[[CommandCallback], Command]: ...
    @overload
    def command[C: Command](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., C],
        description: str | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> Callable[[CommandCallback], C]: ...
    def command(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., Command] | None = None,
        description: str | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> Callable[[CommandCallback], Command]:
        """A decorator that adds a command to the group.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`Command`] | :data:`None`
            The class of the command. Defaults to :attr:`command_cls`. See :func:`command`.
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

        create = command(
            name,
            cls=cls or self.command_cls,
            description=description,
            name_localizations=name_localizations,
            description_localizations=description_localizations,
        )
        return added(create, self.add)

    @overload
    def duet(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> Callable[[CommandCallback], Duet]: ...
    @overload
    def duet[D: Duet](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., D],
        aliases: Iterable[str] = (),
        description: str | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> Callable[[CommandCallback], D]: ...
    def duet(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., Duet] | None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        name_localizations: Mapping[str, str] | None = None,
        description_localizations: Mapping[str, str] | None = None,
    ) -> Callable[[CommandCallback], Duet]:
        """A decorator that adds a duet to the group. With a prefix, it is used with the names of
        its groups, such as ``!admin kick``.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`Duet`] | :data:`None`
            The class of the duet. Defaults to :attr:`duet_cls`. See :func:`command`.
        aliases: Iterable[:class:`str`]
            The other names that can be used with a prefix.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        name_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
            The translations of the name, mapped by :class:`Locale`.
        description_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
            The translations of the description, mapped by :class:`Locale`.

        Returns
        --------
        Callable[[CommandCallback], :class:`Duet`]
            The decorator that creates the duet.
        """
        from .prefixed import duet

        create = duet(
            name,
            cls=cls or self.duet_cls,
            aliases=aliases,
            description=description,
            name_localizations=name_localizations,
            description_localizations=description_localizations,
        )
        return added(create, self.add)

    @overload
    def prefix_command(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[SharedOptions],
    ) -> Callable[[CommandCallback], PrefixCommand]: ...
    @overload
    def prefix_command[P: PrefixCommand](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., P],
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[SharedOptions],
    ) -> Callable[[CommandCallback], P]: ...
    def prefix_command(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., PrefixCommand] | None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[SharedOptions],
    ) -> Callable[[CommandCallback], PrefixCommand]:
        """A decorator that adds a command to the group that can only be used with a prefix, such as
        ``!admin kick``.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`PrefixCommand`] | :data:`None`
            The class of the command. Defaults to :attr:`prefix_command_cls`. See
            :func:`command`.
        aliases: Iterable[:class:`str`]
            The other names of the command.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        **options: Unpack[SharedOptions]
            The other parameters of :class:`CommandNode`, such as ``guilds``.

        Returns
        --------
        Callable[[CommandCallback], :class:`PrefixCommand`]
            The decorator that creates the command.
        """
        from .prefixed import prefix_command

        create = prefix_command(
            name,
            cls=cls or self.prefix_command_cls,
            aliases=aliases,
            description=description,
            **options,
        )
        return added(create, self.add)

    @overload
    def group(
        self,
        name: str,
        description: str = "...",
        *,
        cls: None = None,
        aliases: Iterable[str] = (),
    ) -> Group: ...
    @overload
    def group[G: Group](
        self,
        name: str,
        description: str = "...",
        *,
        cls: Callable[..., G],
        aliases: Iterable[str] = (),
    ) -> G: ...
    def group(
        self,
        name: str,
        description: str = "...",
        *,
        cls: Callable[..., Group] | None = None,
        aliases: Iterable[str] = (),
    ) -> Group:
        """Creates a group and adds it to this one.

        Parameters
        -----------
        name: :class:`str`
            The group's name.
        description: :class:`str`
            The group's description.
        cls: Callable[..., :class:`Group`] | :data:`None`
            The class of the group. Defaults to :attr:`group_cls`.
        aliases: Iterable[:class:`str`]
            The other names of the group, which can be used with a prefix.

        Returns
        --------
        :class:`Group`
            The created group.
        """
        # A custom class only has to accept the aliases if they are used.
        aliases = _check_aliases(aliases)
        options = {"aliases": aliases} if aliases else {}
        group = _created(cls or self.group_cls, Group, name, description, **options)
        self.add(group)
        return group

    def find(self, path: Sequence[str]) -> CommandNode | None:
        """Returns the command with the given path below this one.

        Parameters
        -----------
        path: Sequence[:class:`str`]
            The names of the group and subcommand. The group itself is returned if this is empty.

        Returns
        --------
        :class:`CommandNode` | :data:`None`
            The command, if it exists.
        """
        if not path:
            return self
        child = self.commands.get(path[0])
        return None if child is None else child.find(path[1:])

    def _options(self) -> list[dict[str, Any]]:
        kinds = ApplicationCommandOptionType
        options = []
        for child in self.commands.values():
            if isinstance(child, Command):
                options.append(child._to_option(kinds.SUB_COMMAND))
            elif isinstance(child, Group) and child._has_slash_commands:
                options.append(child._to_option(kinds.SUB_COMMAND_GROUP))
        return options

    @property
    def _has_slash_commands(self) -> bool:
        return any(isinstance(command, Command) for command in self.walk())

    def walk(self) -> Iterator[CommandNode]:
        """Returns an iterator over every command and group below this one.

        Returns
        --------
        Iterator[:class:`CommandNode`]
            The commands and groups. Groups are followed by their commands.
        """
        for command in tuple(self.commands.values()):
            yield command
            if isinstance(command, Group):
                yield from command.walk()

    def _bind(self, instance: Any, bound: dict[int, Any]) -> Self:
        result = super()._bind(instance, bound)
        result.commands = {}
        for name, command in self.commands.items():
            child = command._bind(instance, bound)
            child.parent = result
            result.commands[name] = child
        # The attributes of a subclass refer to its commands.
        for attribute in type(self)._group_templates:
            value = vars(result).get(attribute)
            if id(value) in bound:
                setattr(result, attribute, bound[id(value)])
        return result


Group.group_cls = Group


type AnyCommand = Command | ContextMenu | Group


@overload
def command(
    name: str | None = None,
    *,
    cls: None = None,
    description: str | None = None,
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], Command]: ...
@overload
def command[C: Command](
    name: str | None = None,
    *,
    cls: Callable[..., C],
    description: str | None = None,
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], C]: ...
def command(
    name: str | None = None,
    *,
    cls: Callable[..., Command] = Command,
    description: str | None = None,
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], Command]:
    """A decorator that creates a slash command without adding it to a client.

    The command has to be added with :meth:`Client.add`. :meth:`Client.command` does both.

    ``cls`` creates the command from the callback and the other arguments, which makes it possible
    to use a subclass of :class:`Command`. Its other parameters can be given with
    :func:`functools.partial`, which also creates a decorator for every command of a bot:

    .. code-block:: python3

        class CooldownCommand(commands.Command):
            def __init__(self, callback: CommandCallback, *, cooldown: float = 0, **options: Any) -> None:
                super().__init__(callback, **options)
                self.cooldown = cooldown

        @rcrd.command(cls=functools.partial(CooldownCommand, cooldown=5))
        async def ping(interaction: rcrd.Interaction) -> None: ...

        command = functools.partial(rcrd.command, cls=CooldownCommand)

    Parameters
    -----------
    name: :class:`str` | :data:`None`
        The command's name. Defaults to the name of the callback.
    cls: Callable[..., :class:`Command`]
        The class of the command, or another function that creates it.
    description: :class:`str` | :data:`None`
        The command's description. Defaults to the first paragraph of the callback's docstring.
    **options: Unpack[CommandOptions]
        The other parameters of :class:`BaseCommand`, such as ``guilds``.

    Raises
    -------
    TypeError
        ``cls`` did not create a :class:`Command`.

    Returns
    --------
    Callable[[CommandCallback], :class:`Command`]
        The decorator that creates the command.
    """
    return lambda callback: _created(
        cls, Command, callback, name=name, description=description, **options
    )


@overload
def context_menu(
    name: str | None = None, *, cls: None = None, **options: Unpack[CommandOptions]
) -> Callable[[CommandCallback], ContextMenu]: ...
@overload
def context_menu[M: ContextMenu](
    name: str | None = None,
    *,
    cls: Callable[..., M],
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], M]: ...
def context_menu(
    name: str | None = None,
    *,
    cls: Callable[..., ContextMenu] = ContextMenu,
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], ContextMenu]:
    """A decorator that creates a context menu command without adding it to a client.

    The command has to be added with :meth:`Client.add`. :meth:`Client.context_menu` does both.

    Parameters
    -----------
    name: :class:`str` | :data:`None`
        The command's name. Defaults to the name of the callback.
    cls: Callable[..., :class:`ContextMenu`]
        The class of the command. See :func:`command`.
    **options: Unpack[CommandOptions]
        The other parameters of :class:`BaseCommand`, such as ``guilds``.

    Returns
    --------
    Callable[[CommandCallback], :class:`ContextMenu`]
        The decorator that creates the command.
    """
    return lambda callback: _created(cls, ContextMenu, callback, name=name, **options)
