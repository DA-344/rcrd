"""The options of application commands, which are created from the parameters of a callback."""

from __future__ import annotations

import abc
import enum
import inspect
import re
import typing
from collections.abc import Awaitable, Callable, Iterable, Mapping, Sequence
from dataclasses import dataclass, replace
from typing import TYPE_CHECKING, Annotated, Any, Literal

from .._rcrd import Attachment, Member, Role, User
from .._typing import maybe_await, union_members
from ..channels import CHANNEL_CLASSES, Channel
from ..enums import ApplicationCommandOptionType as OptionType
from ..enums import ChannelType
from .errors import InvalidValue

if TYPE_CHECKING:
    from .._rcrd import Interaction
    from .context import Context

__all__ = ("Choice", "Converter", "Option")

type ChoiceValue = str | int | float

type AutocompleteCallback = Callable[[Interaction, str], Awaitable[Iterable[Any]]]

MAX_CHOICES = 25

_NUMBERS = (OptionType.INTEGER, OptionType.NUMBER)

_BASIC_TYPES: dict[Any, OptionType] = {
    str: OptionType.STRING,
    int: OptionType.INTEGER,
    float: OptionType.NUMBER,
    bool: OptionType.BOOLEAN,
    Attachment: OptionType.ATTACHMENT,
}


@dataclass(frozen=True)
class Choice:
    """Represents a value that can be chosen for an option.

    Parameters
    -----------
    name: :class:`str`
        The name shown to the user, up to 100 characters.
    value: :class:`str` | :class:`int` | :class:`float`
        The value passed to the command.
    name_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
        The translations of the name, mapped by :class:`Locale`.
    """

    name: str
    """The name shown to the user."""
    value: ChoiceValue
    """The value passed to the command."""
    name_localizations: Mapping[str, str] | None = None
    """The translations of the name."""

    @classmethod
    def of(cls, value: Any) -> Choice:
        """Creates a choice from a value, which is also used as its name.

        Parameters
        -----------
        value: Any
            The value of the choice. Choices are returned unchanged, and enum members use their
            own name.

        Returns
        --------
        :class:`Choice`
            The created choice.
        """
        if isinstance(value, Choice):
            return value
        if isinstance(value, enum.Enum):
            return cls(value.name, value.value)
        return cls(str(value), value)

    def to_dict(self) -> dict[str, Any]:
        """Converts the choice to a dictionary in Discord's format.

        Returns
        --------
        dict[:class:`str`, Any]
            The data of the choice.
        """
        data: dict[str, Any] = {"name": self.name, "value": self.value}
        if self.name_localizations:
            data["name_localizations"] = dict(self.name_localizations)
        return data


@dataclass(frozen=True)
class Option:
    """Describes an option of a command. Every setting is optional.

    It is added to the annotation of a parameter:

    .. code-block:: python3

        @client.command()
        async def roll(
            interaction: rcrd.Interaction,
            sides: Annotated[int, commands.Option("The number of sides.", min_value=2)] = 6,
        ) -> None:
            ...

    Parameters
    -----------
    description: :class:`str` | :data:`None`
        The description, up to 100 characters. Defaults to the description of the parameter in
        the docstring of the callback.
    name: :class:`str` | :data:`None`
        The name shown to the user. Defaults to the name of the parameter.
    choices: Sequence[Any] | :data:`None`
        The values to choose from, up to 25. They can be :class:`Choice` objects or plain values.
    channel_types: Sequence[:class:`ChannelType`] | :data:`None`
        The types of channels that can be selected. Defaults to the types of the annotated class.
    min_value: :class:`int` | :class:`float` | :data:`None`
        The minimum value of a number.
    max_value: :class:`int` | :class:`float` | :data:`None`
        The maximum value of a number.
    min_length: :class:`int` | :data:`None`
        The minimum length of a text.
    max_length: :class:`int` | :data:`None`
        The maximum length of a text.
    autocomplete: Callable[..., Awaitable[Any]] | :data:`None`
        The coroutine that suggests values while the user is typing. It can also be set with
        :meth:`Command.autocomplete`.
    name_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
        The translations of the name, mapped by :class:`Locale`.
    description_localizations: Mapping[:class:`str`, :class:`str`] | :data:`None`
        The translations of the description, mapped by :class:`Locale`.
    """

    description: str | None = None
    """The description of the option."""
    name: str | None = None
    """The name shown to the user."""
    choices: Sequence[Any] | None = None
    """The values to choose from."""
    channel_types: Sequence[ChannelType] | None = None
    """The types of channels that can be selected."""
    min_value: int | float | None = None
    """The minimum value of a number."""
    max_value: int | float | None = None
    """The maximum value of a number."""
    min_length: int | None = None
    """The minimum length of a text."""
    max_length: int | None = None
    """The maximum length of a text."""
    autocomplete: AutocompleteCallback | None = None
    """The coroutine that suggests values."""
    name_localizations: Mapping[str, str] | None = None
    """The translations of the name."""
    description_localizations: Mapping[str, str] | None = None
    """The translations of the description."""


class Converter[T](abc.ABC):
    """The base class of converters, which create the value of an option from a text.

    A converter is added to the annotation of a parameter, after the type the callback receives:

    .. code-block:: python3

        class TagConverter(commands.Converter[Tag]):
            async def convert(self, ctx: rcrd.Context, text: str) -> Tag:
                tag = await database.find_tag(ctx.guild_id, text)
                if tag is None:
                    raise commands.UsageError(f"There is no tag called {text}.")
                return tag

        @client.duet()
        async def show(ctx: rcrd.Context, tag: Annotated[Tag, TagConverter]) -> None:
            await ctx.respond(tag.content)

    An instance can be used too, for converters with parameters. Functions that only need the text,
    such as ``Annotated[date, date.fromisoformat]``, do not need a class. They can be coroutine
    functions.

    Slash commands show these options as texts. The choices and the length limits of an
    :class:`Option` are checked before the text is converted.

    A :exc:`UsageError` raised by a converter is passed to the error handlers unchanged, and a
    :exc:`ValueError` is replaced by :exc:`InvalidValue`.
    """

    @abc.abstractmethod
    async def convert(self, ctx: Context[Any], text: str) -> T:
        """|coro|

        Converts a text.

        Parameters
        -----------
        ctx: :class:`Context`
            The context of the command.
        text: :class:`str`
            The text given by the user.

        Raises
        -------
        UsageError
            The text cannot be converted. The message is meant for the user.
        ValueError
            The text cannot be converted.

        Returns
        --------
        T
            The value passed to the callback.
        """


type AnyConverter = Converter[Any] | Callable[[str], Any]


def _find_converter(metadata: Iterable[Any]) -> AnyConverter | None:
    for item in metadata:
        cls = typing.get_origin(item) or item
        if isinstance(cls, type) and issubclass(cls, Converter):
            return item()
        # Metadata of other libraries is ignored, which is not callable.
        if isinstance(item, Converter) or (callable(item) and cls is not Option):
            return item
    return None


def check_name(name: str) -> str:
    if not 1 <= len(name) <= 32 or name != name.lower() or re.search(r"\s", name):
        raise ValueError(
            f"names must have 1 to 32 characters, without spaces or uppercase letters, got {name!r}"
        )
    return name


def check_description(description: str) -> str:
    if not 1 <= len(description) <= 100:
        raise ValueError(
            f"descriptions must have 1 to 100 characters, got {len(description)}"
        )
    return description


def shorten(text: str) -> str:
    text = " ".join(text.split())
    return (text if len(text) <= 100 else f"{text[:99]}…") or "..."


def parse_docstring(callback: Any) -> tuple[str, dict[str, str]]:
    doc = inspect.getdoc(callback) or ""
    summary = re.split(r"\n\s*\n", doc, maxsplit=1)[0]
    parameters: dict[str, str] = {}
    section = re.search(
        r"^Parameters\n-+\n(.*?)(?=^\S[^\n]*\n-{3,}$|\Z)", doc, re.MULTILINE | re.DOTALL
    )
    if section is not None:
        for match in re.finditer(
            r"^(\w+)[^\n]*\n((?:[ \t]+[^\n]*(?:\n|\Z)|\n)+)", section[1], re.MULTILINE
        ):
            parameters[match[1]] = match[2]
    return ("" if summary.startswith("Parameters\n-") else summary), parameters


@dataclass(frozen=True)
class _Resolved:
    type: OptionType
    convert: Callable[[Any], Any] | None = None
    choices: tuple[Choice, ...] = ()
    channel_types: tuple[ChannelType, ...] = ()


def _to_user(value: Any) -> Any:
    return value.user if isinstance(value, Member) else value


def _to_member(value: Any) -> Any:
    if isinstance(value, User):
        raise TypeError(f"the user {value.id} is not a member of the guild")
    return value


def _unwrap(
    annotation: Any,
) -> tuple[tuple[Any, ...], Option, bool, AnyConverter | None]:
    settings, optional, converter = Option(), False, None
    while True:
        members = union_members(annotation)
        types = tuple(member for member in members if member is not type(None))
        optional = optional or len(types) < len(members)
        if len(types) != 1 or typing.get_origin(types[0]) is not Annotated:
            return types, settings, optional, converter
        annotation, *metadata = typing.get_args(types[0])
        settings = next(
            (item for item in metadata if isinstance(item, Option)), settings
        )
        converter = _find_converter(metadata) or converter


def _resolve_choices(
    values: Sequence[Any], convert: Callable[[Any], Any] | None
) -> _Resolved:
    choices = tuple(Choice.of(value) for value in values)
    kinds = {
        next(
            (
                base
                for base in (bool, str, int, float)
                if isinstance(choice.value, base)
            ),
            None,
        )
        for choice in choices
    }
    if kinds == {int, float}:
        kinds = {float}
    kind = kinds.pop() if len(kinds) == 1 else None
    if kind not in (str, int, float):
        raise TypeError("choices must all be strings, integers or numbers")
    return _Resolved(_BASIC_TYPES[kind], convert, choices)


def _resolve(members: tuple[Any, ...]) -> _Resolved:
    if not members:
        raise TypeError("None cannot be used as the type of an option")
    if len(members) == 1:
        annotation = members[0]
        if typing.get_origin(annotation) is Literal:
            return _resolve_choices(typing.get_args(annotation), None)
        if isinstance(annotation, type) and issubclass(annotation, enum.Enum):
            return _resolve_choices(list(annotation), annotation)
        if annotation in _BASIC_TYPES:
            return _Resolved(_BASIC_TYPES[annotation])

    classes = set(members)
    if classes <= {User, Member}:
        convert = {frozenset({User}): _to_user, frozenset({Member}): _to_member}.get(
            frozenset(classes)
        )
        return _Resolved(OptionType.USER, convert)
    if classes == {Role}:
        return _Resolved(OptionType.ROLE)
    if classes <= {User, Member, Role}:
        return _Resolved(
            OptionType.MENTIONABLE,
            _to_user
            if Member not in classes
            else _to_member
            if User not in classes
            else None,
        )
    if all(isinstance(cls, type) and issubclass(cls, Channel) for cls in members):
        if Channel in classes:
            return _Resolved(OptionType.CHANNEL)
        kinds = tuple(
            ChannelType(kind)
            for kind, cls in CHANNEL_CLASSES.items()
            if kind >= 0 and issubclass(cls, members)
        )
        return _Resolved(OptionType.CHANNEL, channel_types=kinds)
    names = " | ".join(getattr(cls, "__name__", repr(cls)) for cls in members)
    raise TypeError(f"{names} cannot be used as the type of an option")


@dataclass(frozen=True)
class CommandParameter:
    """Represents a parameter of a callback and the option it is converted to."""

    parameter: str
    """The name of the parameter."""
    name: str
    """The name of the option."""
    description: str
    """The description of the option."""
    required: bool
    """Whether a value is required."""
    default: Any
    """The value passed to the callback if the option is not used."""
    resolved: _Resolved
    """The type of the option."""
    settings: Option
    """The settings of the option."""
    converter: AnyConverter | None = None
    """The converter that creates the value from the text, if there is one."""
    variadic: bool = False
    """Whether every remaining value of a message is received, which is the case for ``*args``."""
    takes_rest: bool = False
    """Whether the rest of a message is received as one value, which is the case for keyword-only
    parameters. Files are not part of the text, so this is false for them."""

    @classmethod
    def create(
        cls, parameter: inspect.Parameter, annotation: Any, description: str
    ) -> CommandParameter:
        """Creates an option from a parameter.

        Parameters
        -----------
        parameter: :class:`inspect.Parameter`
            The parameter of the callback.
        annotation: Any
            The evaluated annotation of the parameter.
        description: :class:`str`
            The description used if the settings do not include one.

        Raises
        -------
        TypeError
            The parameter cannot be converted to an option.
        ValueError
            Discord does not accept the settings.

        Returns
        --------
        :class:`CommandParameter`
            The created option.
        """
        if parameter.kind not in (
            parameter.POSITIONAL_OR_KEYWORD,
            parameter.KEYWORD_ONLY,
            parameter.VAR_POSITIONAL,
        ):
            raise TypeError("options must be normal, keyword-only or *args parameters")
        if annotation is parameter.empty:
            raise TypeError("options must have a type annotation")
        members, settings, optional, converter = _unwrap(annotation)
        resolved = (
            _resolve(members) if converter is None else _Resolved(OptionType.STRING)
        )
        if settings.choices is not None:
            chosen = _resolve_choices(settings.choices, resolved.convert)
            if chosen.type != resolved.type and not (
                chosen.type is OptionType.INTEGER and resolved.type is OptionType.NUMBER
            ):
                raise TypeError("the choices do not have the annotated type")
            resolved = replace(resolved, choices=chosen.choices)
        if settings.channel_types is not None:
            if resolved.type is not OptionType.CHANNEL:
                raise TypeError("channel_types can only be used with channels")
            resolved = replace(resolved, channel_types=tuple(settings.channel_types))
        if len(resolved.choices) > MAX_CHOICES:
            raise ValueError(
                f"options can have up to {MAX_CHOICES} choices, use autocomplete for more"
            )
        if (
            not (settings.min_value is None and settings.max_value is None)
            and resolved.type not in _NUMBERS
        ):
            raise TypeError("min_value and max_value can only be used with numbers")
        if (
            not (settings.min_length is None and settings.max_length is None)
            and resolved.type is not OptionType.STRING
        ):
            raise TypeError("min_length and max_length can only be used with strings")

        variadic = parameter.kind is parameter.VAR_POSITIONAL
        required = (
            parameter.default is parameter.empty and not optional and not variadic
        )
        default = () if variadic else None
        return cls(
            parameter=parameter.name,
            name=check_name(settings.name or parameter.name),
            description=shorten(description)
            if settings.description is None
            else check_description(settings.description),
            required=required,
            default=default
            if parameter.default is parameter.empty
            else parameter.default,
            resolved=resolved,
            settings=settings,
            converter=converter,
            variadic=variadic,
            takes_rest=parameter.kind is parameter.KEYWORD_ONLY
            and resolved.type is not OptionType.ATTACHMENT,
        )

    def check_autocomplete(self) -> None:
        """Checks that values can be suggested for the option.

        Raises
        -------
        TypeError
            The option has choices, or does not accept text or numbers.
        """
        if self.resolved.choices or self.resolved.type not in (
            OptionType.STRING,
            *_NUMBERS,
        ):
            raise TypeError(
                f"{self.name}: autocomplete can only be used with strings and numbers that do not have choices"
            )

    def mismatch(self, kind: int, value: Any) -> str | None:
        """Compares the option with a value sent by Discord.

        Parameters
        -----------
        kind: :class:`int`
            The type of the option that is registered on Discord.
        value: Any
            The value as sent by Discord.

        Returns
        --------
        :class:`str` | :data:`None`
            The reason why Discord must have another version of the option, if there is one.
        """
        expected, settings = self.resolved.type, self.settings
        # Whole numbers are also valid values for other numbers.
        if kind != expected and not (
            expected is OptionType.NUMBER and kind == OptionType.INTEGER
        ):
            name = next((t.name for t in OptionType if t == kind), kind)
            return f"the option {self.name!r} has the type {name} instead of {expected.name}"
        choices = self.resolved.choices
        if choices and value not in [choice.value for choice in choices]:
            return f"the option {self.name!r} does not have the choice {value!r}"
        size, least, most = value, settings.min_value, settings.max_value
        if expected is OptionType.STRING:
            size, least, most = len(value), settings.min_length, settings.max_length
        if (least is not None and size < least) or (most is not None and size > most):
            return f"the value of the option {self.name!r} is outside of its limits"
        return None

    def value(self, options: Mapping[str, Any]) -> Any:
        """Returns the value passed to the callback. If the option has a :attr:`converter`, this is
        the text that has to be converted with :meth:`convert`.

        Parameters
        -----------
        options: Mapping[:class:`str`, Any]
            The values of the options, mapped by name.

        Returns
        --------
        Any
            The converted value, or the default if the option was not used.
        """
        if self.name not in options:
            return self.default
        value = options[self.name]
        return value if self.resolved.convert is None else self.resolved.convert(value)

    async def convert(self, ctx: Context[Any], text: str) -> Any:
        """|coro|

        Converts a text with the :attr:`converter`. It is returned unchanged if there is none.

        Parameters
        -----------
        ctx: :class:`Context`
            The context of the command.
        text: :class:`str`
            The text given by the user.

        Raises
        -------
        InvalidValue
            The converter raised a :exc:`ValueError`.

        Returns
        --------
        Any
            The value passed to the callback.
        """
        converter = self.converter
        if converter is None:
            return text
        try:
            if isinstance(converter, Converter):
                return await maybe_await(converter.convert(ctx, text))
            return await maybe_await(converter(text))
        except ValueError as error:
            raise InvalidValue(f"`{self.name}` is not valid.", self, text) from error

    def to_dict(self, *, autocomplete: bool) -> dict[str, Any]:
        """Converts the option to a dictionary in Discord's format.

        Parameters
        -----------
        autocomplete: :class:`bool`
            Whether values are suggested for the option.

        Returns
        --------
        dict[:class:`str`, Any]
            The data of the option.
        """
        settings = self.settings
        data: dict[str, Any] = {
            "type": int(self.resolved.type),
            "name": self.name,
            "description": self.description,
            "required": self.required,
            "choices": [choice.to_dict() for choice in self.resolved.choices],
            "channel_types": [int(kind) for kind in self.resolved.channel_types],
            "min_value": settings.min_value,
            "max_value": settings.max_value,
            "min_length": settings.min_length,
            "max_length": settings.max_length,
            "autocomplete": autocomplete or None,
            "name_localizations": settings.name_localizations
            and dict(settings.name_localizations),
            "description_localizations": settings.description_localizations
            and dict(settings.description_localizations),
        }
        return {
            key: value
            for key, value in data.items()
            if value is not None and value != []
        }
