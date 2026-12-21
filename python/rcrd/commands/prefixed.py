"""Commands that are used by sending a message, and duets, which are also slash commands."""

from __future__ import annotations

import math
import re
from collections.abc import Awaitable, Callable, Iterable, Mapping
from typing import TYPE_CHECKING, Any, Unpack, overload

from .._rcrd import HTTPException, Member, User
from .._typing import check_callback
from ..channels import Channel
from ..enums import ApplicationCommandOptionType as OptionType
from ..enums import InteractionContextType, Permissions
from .context import Context
from .core import (
    Command,
    CommandCallback,
    CommandNode,
    CommandOptions,
    Group,
    SharedOptions,
    _created,
    create_parameters,
)
from .errors import InvalidValue, MissingPermissions, MissingValue, WrongContext
from .hooks import handle_error, run_command
from .options import (
    CommandParameter,
    _to_user,
    check_description,
    check_name,
    parse_docstring,
    shorten,
)

if TYPE_CHECKING:
    from .._rcrd import Message, Role
    from ..client import Client
    from .tree import CommandTree

__all__ = ("Duet", "PrefixCommand", "duet", "prefix_command")

_TRUE = frozenset({"1", "true", "yes", "y", "on"})
_FALSE = frozenset({"0", "false", "no", "n", "off"})

_MENTIONS: dict[OptionType, str] = {
    OptionType.USER: r"<@!?(\d+)>",
    OptionType.ROLE: r"<@&(\d+)>",
    OptionType.MENTIONABLE: r"<@[!&]?(\d+)>",
    OptionType.CHANNEL: r"<#(\d+)>",
}


async def _fetch(request: Awaitable[Any]) -> Any:
    try:
        return await request
    except HTTPException as error:
        if error.status in (400, 403, 404):
            return None
        raise


class _Resolver:
    def __init__(self, client: Client, message: Message) -> None:
        self.client = client
        self.message = message

    async def _cached(self, method: str, *ids: int) -> Any:
        function = getattr(self.client.cache, method, None)
        result = None if function is None else function(*ids)
        return await result if isinstance(result, Awaitable) else result

    async def user(self, user_id: int, *, member: bool) -> User | Member | None:
        guild_id, http = self.message.guild_id, self.client.http
        if member and guild_id is not None:
            found = await self._cached("member", guild_id, user_id)
            if found is None or found.user is None:
                found = await _fetch(http.fetch_member(guild_id, user_id))
            if found is not None:
                return found
        mentioned = (user for user in self.message.mentions if user.id == user_id)
        return (
            next(mentioned, None)
            or await self._cached("user", user_id)
            or await _fetch(http.fetch_user(user_id))
        )

    async def role(self, role_id: int) -> Role | None:
        guild_id = self.message.guild_id
        if guild_id is None:
            return None
        return await self._cached("role", guild_id, role_id) or await _fetch(
            self.client.http.fetch_role(guild_id, role_id)
        )

    async def channel(self, channel_id: int) -> Channel | None:
        channel = await self._cached("channel", channel_id) or await _fetch(
            self.client.http.fetch_channel(channel_id)
        )
        if channel is None or channel.guild_id != self.message.guild_id:
            return None
        return channel


def split_word(text: str) -> tuple[str, str]:
    match = re.match(r'\s*(?:"([^"]*)"(?=\s|$)|(\S+))\s*', text)
    if match is None:
        return "", ""
    return match[2] if match[1] is None else match[1], text[match.end() :]


async def _find_object(
    parameter: CommandParameter, text: str, resolver: _Resolver
) -> Any:
    kind = parameter.resolved.type
    match = re.fullmatch(rf"{_MENTIONS[kind]}|(\d{{15,20}})", text)
    object_id = 0 if match is None else int(match[1] or match[2])
    value: Any = None
    if 0 < object_id < 2**64:
        if kind is OptionType.CHANNEL:
            value = await resolver.channel(object_id)
            allowed = parameter.resolved.channel_types
            if value is not None and allowed and value.kind not in allowed:
                raise InvalidValue(
                    f"`{parameter.name}` is not the right type of channel.",
                    parameter,
                    text,
                )
        elif kind is not OptionType.ROLE and not text.startswith("<@&"):
            value = await resolver.user(
                object_id, member=parameter.resolved.convert is not _to_user
            )
        if value is None and kind in (OptionType.ROLE, OptionType.MENTIONABLE):
            value = await resolver.role(object_id)
    if value is None:
        raise InvalidValue(
            f"`{parameter.name}` was not found. Use a mention or an ID.",
            parameter,
            text,
        )
    return value


def _convert_text(parameter: CommandParameter, text: str) -> str | int | float | bool:
    kind, settings, label = parameter.resolved.type, parameter.settings, parameter.name
    if choices := parameter.resolved.choices:
        wanted = text.casefold()
        for choice in choices:
            if wanted in (choice.name.casefold(), str(choice.value).casefold()):
                return choice.value
        names = ", ".join(f"`{choice.name}`" for choice in choices)
        raise InvalidValue(f"`{label}` must be one of {names}.", parameter, text)
    if kind is OptionType.BOOLEAN:
        if text.casefold() not in _TRUE | _FALSE:
            raise InvalidValue(f"`{label}` must be `yes` or `no`.", parameter, text)
        return text.casefold() in _TRUE
    if kind is OptionType.STRING:
        if settings.min_length is not None and len(text) < settings.min_length:
            raise InvalidValue(
                f"`{label}` must have at least {settings.min_length} characters.",
                parameter,
                text,
            )
        if settings.max_length is not None and len(text) > settings.max_length:
            raise InvalidValue(
                f"`{label}` must have at most {settings.max_length} characters.",
                parameter,
                text,
            )
        return text
    whole = kind is OptionType.INTEGER
    try:
        value = int(text) if whole else float(text)
    except ValueError:
        value = math.nan
    # Integers are not checked with isfinite, which does not support large ones.
    if isinstance(value, float) and not math.isfinite(value):
        raise InvalidValue(
            f"`{label}` must be a {'whole ' if whole else ''}number.", parameter, text
        )
    if settings.min_value is not None and value < settings.min_value:
        raise InvalidValue(
            f"`{label}` must be at least {settings.min_value}.", parameter, text
        )
    if settings.max_value is not None and value > settings.max_value:
        raise InvalidValue(
            f"`{label}` must be at most {settings.max_value}.", parameter, text
        )
    return value


async def _convert(
    parameter: CommandParameter, text: str, context: Context, resolver: _Resolver
) -> Any:
    if parameter.resolved.type not in _MENTIONS:
        value = _convert_text(parameter, text)
        if parameter.converter is not None:
            return await parameter.convert(context, str(value))
    else:
        value = await _find_object(parameter, text, resolver)
        if isinstance(value, User) and parameter.resolved.convert is not None:
            try:
                return parameter.resolved.convert(value)
            except TypeError as error:
                raise InvalidValue(
                    f"`{parameter.name}` must be a member of this server.",
                    parameter,
                    text,
                ) from error
    convert = parameter.resolved.convert
    return value if convert is None else convert(value)


class _TextCommand(CommandNode):
    callback: CommandCallback
    """The coroutine that is called when the command is used."""
    aliases: tuple[str, ...]
    """The other names that can be used with a prefix."""
    _uses_context = True

    async def _check_settings(self, context: Context, resolver: _Resolver) -> None:
        in_guild = context.guild_id is not None
        place = (
            InteractionContextType.GUILD if in_guild else InteractionContextType.BOT_DM
        )
        current: CommandNode
        for current in (self, *self.parents):
            if current.guild_ids and context.guild_id not in current.guild_ids:
                raise WrongContext("This command cannot be used here.")
            if current.contexts is not None and place not in current.contexts:
                raise WrongContext("This command cannot be used here.")
            if in_guild and current.default_member_permissions is not None:
                needed = int(current.default_member_permissions)
                member = context.member
                granted = 0 if member is None else int(await member.fetch_permissions())
                # No permissions means that only administrators can use the command.
                allowed = needed != 0 and granted & needed == needed
                if not allowed and not granted & int(Permissions.ADMINISTRATOR):
                    raise MissingPermissions(Permissions(needed & ~granted))
            if in_guild and current.nsfw and not await self._is_nsfw(context, resolver):
                raise WrongContext(
                    "This command can only be used in age-restricted channels."
                )

    @staticmethod
    async def _is_nsfw(context: Context, resolver: _Resolver) -> bool:
        channel = await resolver.channel(context.channel_id or 0)
        # Threads do not have the setting, so it is read from their channel.
        if channel is not None and channel.nsfw is None and channel.parent_id:
            channel = await resolver.channel(channel.parent_id)
        return channel is not None and bool(channel.nsfw)

    def _check_rest(self) -> None:
        texts: list[CommandParameter] = []
        files: list[CommandParameter] = []
        for option in self.parameters.values():
            is_file = option.resolved.type is OptionType.ATTACHMENT
            (files if is_file else texts).append(option)
        for options in (texts, files):
            for option in options[:-1]:
                if option.variadic or option.takes_rest:
                    raise TypeError(
                        f"{self.name}: the parameter {option.parameter!r} receives the rest of the message, so there is nothing left for {options[-1].parameter!r}"
                    )

    def _call(self, context: Context, values: Mapping[str, Any]) -> Awaitable[Any]:
        options = list(self.parameters.values())
        index = next((i for i, o in enumerate(options) if o.variadic), None)
        if index is None:
            return self.callback(context, **values)
        # Everything before *args has to be positional, and everything after it is keyword-only.
        return self.callback(
            context,
            *(values[option.parameter] for option in options[:index]),
            *values[options[index].parameter],
            **{o.parameter: values[o.parameter] for o in options[index + 1 :]},
        )

    async def _parse(
        self, text: str, context: Context, resolver: _Resolver
    ) -> dict[str, Any]:
        options = list(self.parameters.values())
        files = list(resolver.message.attachments)
        worded = [o for o in options if o.resolved.type is not OptionType.ATTACHMENT]
        values: dict[str, Any] = {}
        for option in options:
            value = option.default
            if option.resolved.type is OptionType.ATTACHMENT:
                given = bool(files)
                if option.variadic:
                    value, files = tuple(files), []
                elif given:
                    value = files.pop(0)
            elif option.variadic:
                given, items = bool(text.strip()), []
                while text.strip():
                    word, text = split_word(text)
                    items.append(await _convert(option, word, context, resolver))
                value = tuple(items)
            else:
                given = bool(text.strip())
                word, rest = split_word(text)
                free_text = (
                    option.resolved.type is OptionType.STRING
                    and not option.resolved.choices
                    and option.converter is None
                )
                takes_rest = option.takes_rest or (option is worded[-1] and free_text)
                if takes_rest and rest:
                    # The last text does not need quotes.
                    word, rest = text.strip(), ""
                text = rest
                if given:
                    value = await _convert(option, word, context, resolver)
            if not given and option.required:
                raise MissingValue(
                    f"`{option.name}` is missing. Usage: `{self.usage}`", option
                )
            values[option.parameter] = value
        return values

    async def invoke_text(self, client: Client, message: Message, text: str) -> None:
        """|coro|

        Calls the callback with the values in a message. Exceptions are passed to the error
        handlers, or raised if there is none.

        Parameters
        -----------
        client: :class:`Client`
            The client that received the message.
        message: :class:`Message`
            The message that used the command.
        text: :class:`str`
            The content of the message after the name of the command.
        """
        assert isinstance(self, (PrefixCommand, Duet))
        context = client.get_context(message, self)
        resolver = _Resolver(client, message)
        try:
            await self._check_settings(context, resolver)
            await run_command(
                context,
                client.commands,
                lambda: self._parse(text, context, resolver),
                lambda values: self._call(context, values),
            )
        except Exception as error:
            await handle_error(context, error, self, client.commands)


def _check_aliases(aliases: Iterable[str]) -> tuple[str, ...]:
    if isinstance(aliases, str):
        raise TypeError("aliases must be a list of strings")
    return tuple(check_name(alias) for alias in aliases)


class PrefixCommand(_TextCommand):
    """Represents a command that is used by sending a message, such as ``!ping``.

    The callback receives a :class:`Context`. Its other parameters support the same annotations
    as the ones of :class:`Command`. Values are separated by spaces, unless they are inside double
    quotes. The last parameter receives the rest of the message if it is a :class:`str`.

    Two kinds of parameters receive everything that is left, whatever their type is. There can only
    be one of them, except that files are counted separately because they are not part of the text:

    - A keyword-only parameter, such as ``*, reason: str``, converts the rest of the message as one
      value.
    - ``*numbers: int`` converts every remaining value, and is empty if there is none.

    The prefix is set with the ``prefix`` parameter of :class:`Client`. Reading messages requires
    :attr:`Intents.MESSAGE_CONTENT`, except in direct messages.

    Parameters
    -----------
    callback: Callable[..., Awaitable[Any]]
        The coroutine that is called when the command is used.
    name: :class:`str` | :data:`None`
        The command's name. Defaults to the name of the callback.
    aliases: Iterable[:class:`str`]
        The other names of the command.
    description: :class:`str` | :data:`None`
        The command's description. Defaults to the first paragraph of the callback's docstring.
    **options: Unpack[SharedOptions]
        The other parameters of :class:`CommandNode`, such as ``default_member_permissions``.

    Raises
    -------
    TypeError
        The callback is not a coroutine, or its signature is not supported.
    ValueError
        The name, an alias, the description or an option is not valid.
    """

    def __init__(
        self,
        callback: CommandCallback,
        *,
        name: str | None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[SharedOptions],
    ) -> None:
        """Creates a command and converts the parameters of the callback to options."""
        callback_name = check_callback(callback)
        summary, documented = parse_docstring(callback)
        CommandNode.__init__(self, check_name(name or callback_name), **options)
        self.aliases = _check_aliases(aliases)
        """tuple[:class:`str`, ...]: The other names of the command."""
        self.description = (
            shorten(summary) if description is None else check_description(description)
        )
        """:class:`str`: The command's description."""
        self.callback = callback
        """Callable[..., Awaitable[Any]]: The coroutine that is called when the command is used."""
        self.parameters = create_parameters(callback, documented, allow_variadic=True)
        """dict[:class:`str`, :class:`CommandParameter`]: The options of the command, mapped by name."""
        self._check_rest()


class Duet(_TextCommand, Command):
    """Represents a command that can be used both as a slash command and with a prefix.

    The callback receives a :class:`Context` instead of an interaction:

    .. code-block:: python3

        client = rcrd.Client(intents=..., prefix="!")

        @client.duet(aliases=["hi"])
        async def greet(ctx: rcrd.Context, member: rcrd.Member) -> None:
            \"\"\"Greets a member.\"\"\"
            await ctx.respond(f"Hello, {member.mention}!")

    This can be used with ``/greet``, ``!greet`` and ``!hi``. See :class:`PrefixCommand` for how
    messages are read. ``*args`` cannot be used, because slash commands do not support it.

    The ``guilds``, ``default_member_permissions``, ``nsfw`` and ``contexts`` settings are also
    checked when a prefix is used. Permissions that a guild has changed in its settings only
    apply to the slash command.

    Error handlers, including the ones of groups, bundles and the tree, receive the context too.

    Parameters
    -----------
    callback: Callable[..., Awaitable[Any]]
        The coroutine that is called when the command is used.
    name: :class:`str` | :data:`None`
        The command's name. Defaults to the name of the callback.
    aliases: Iterable[:class:`str`]
        The other names that can be used with a prefix.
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
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> None:
        """Creates a duet and converts the parameters of the callback to options."""
        Command.__init__(self, callback, name=name, description=description, **options)
        self.aliases = _check_aliases(aliases)
        """tuple[:class:`str`, ...]: The other names that can be used with a prefix."""
        self._check_rest()

    async def _invoke(self, context: Context, tree: CommandTree | None) -> None:
        await run_command(
            context,
            tree,
            lambda: self._values(context),
            lambda values: self.callback(context, **values),
        )


@overload
def prefix_command(
    name: str | None = None,
    *,
    cls: None = None,
    aliases: Iterable[str] = (),
    description: str | None = None,
    **options: Unpack[SharedOptions],
) -> Callable[[CommandCallback], PrefixCommand]: ...
@overload
def prefix_command[P: PrefixCommand](
    name: str | None = None,
    *,
    cls: Callable[..., P],
    aliases: Iterable[str] = (),
    description: str | None = None,
    **options: Unpack[SharedOptions],
) -> Callable[[CommandCallback], P]: ...
def prefix_command(
    name: str | None = None,
    *,
    cls: Callable[..., PrefixCommand] = PrefixCommand,
    aliases: Iterable[str] = (),
    description: str | None = None,
    **options: Unpack[SharedOptions],
) -> Callable[[CommandCallback], PrefixCommand]:
    """A decorator that creates a command that is used with a prefix.

    The command has to be added with :meth:`Client.add`. :meth:`Client.prefix_command` does both.

    Parameters
    -----------
    name: :class:`str` | :data:`None`
        The command's name. Defaults to the name of the callback.
    cls: Callable[..., :class:`PrefixCommand`]
        The class of the command. See :func:`command`.
    aliases: Iterable[:class:`str`]
        The other names of the command.
    description: :class:`str` | :data:`None`
        The command's description. Defaults to the first paragraph of the callback's docstring.
    **options: Unpack[SharedOptions]
        The other parameters of :class:`CommandNode`, such as ``default_member_permissions``.

    Returns
    --------
    Callable[[CommandCallback], :class:`PrefixCommand`]
        The decorator that creates the command.
    """
    return lambda callback: _created(
        cls,
        PrefixCommand,
        callback,
        name=name,
        aliases=aliases,
        description=description,
        **options,
    )


@overload
def duet(
    name: str | None = None,
    *,
    cls: None = None,
    aliases: Iterable[str] = (),
    description: str | None = None,
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], Duet]: ...
@overload
def duet[D: Duet](
    name: str | None = None,
    *,
    cls: Callable[..., D],
    aliases: Iterable[str] = (),
    description: str | None = None,
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], D]: ...
def duet(
    name: str | None = None,
    *,
    cls: Callable[..., Duet] = Duet,
    aliases: Iterable[str] = (),
    description: str | None = None,
    **options: Unpack[CommandOptions],
) -> Callable[[CommandCallback], Duet]:
    """A decorator that creates a command that can be used as a slash command and with a prefix.

    The command has to be added with :meth:`Client.add`. :meth:`Client.duet` does both.

    Parameters
    -----------
    name: :class:`str` | :data:`None`
        The command's name. Defaults to the name of the callback.
    cls: Callable[..., :class:`Duet`]
        The class of the duet. See :func:`command`.
    aliases: Iterable[:class:`str`]
        The other names that can be used with a prefix.
    description: :class:`str` | :data:`None`
        The command's description. Defaults to the first paragraph of the callback's docstring.
    **options: Unpack[CommandOptions]
        The other parameters of :class:`BaseCommand`, such as ``guilds``.

    Returns
    --------
    Callable[[CommandCallback], :class:`Duet`]
        The decorator that creates the duet.
    """
    return lambda callback: _created(
        cls,
        Duet,
        callback,
        name=name,
        aliases=aliases,
        description=description,
        **options,
    )


Group.duet_cls = Duet
Group.prefix_command_cls = PrefixCommand
