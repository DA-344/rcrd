"""The options of application commands, which are created from the parameters of a callback."""

from __future__ import annotations

import enum
import inspect
import re
import typing
from collections.abc import Awaitable, Callable, Iterable, Mapping, Sequence
from dataclasses import dataclass, replace
from typing import TYPE_CHECKING, Annotated, Any, Literal

from .._rcrd import Attachment, Member, Role, User
from .._typing import union_members
from ..channels import CHANNEL_CLASSES, Channel
from ..enums import ApplicationCommandOptionType as OptionType
from ..enums import ChannelType

if TYPE_CHECKING:
    from .._rcrd import Interaction

__all__ = ("Choice", "Option")

type ChoiceValue = str | int | float
"""A value that can be sent for a choice."""

type AutocompleteCallback = Callable[[Interaction, str], Awaitable[Iterable[Any]]]
"""A coroutine function that suggests values for an option. It receives the interaction and the text typed so far."""

MAX_CHOICES = 25
"""The number of choices an option can have."""

_NUMBERS = (OptionType.INTEGER, OptionType.NUMBER)
"""The option types that accept numbers."""

_BASIC_TYPES: dict[Any, OptionType] = {
    str: OptionType.STRING,
    int: OptionType.INTEGER,
    float: OptionType.NUMBER,
    bool: OptionType.BOOLEAN,
    Attachment: OptionType.ATTACHMENT,
}
"""The annotations that are converted to a single option type."""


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


def check_name(name: str) -> str:
    """Checks the name of a slash command or option.

    Parameters
    -----------
    name: :class:`str`
        The name to check.

    Raises
    -------
    ValueError
        Discord does not accept the name.

    Returns
    --------
    :class:`str`
        The name.
    """
    if not 1 <= len(name) <= 32 or name != name.lower() or re.search(r"\s", name):
        raise ValueError(
            f"names must have 1 to 32 characters, without spaces or uppercase letters, got {name!r}"
        )
    return name


def check_description(description: str) -> str:
    """Checks the description of a command or option.

    Parameters
    -----------
    description: :class:`str`
        The description to check.

    Raises
    -------
    ValueError
        Discord does not accept the description.

    Returns
    --------
    :class:`str`
        The description.
    """
    if not 1 <= len(description) <= 100:
        raise ValueError(
            f"descriptions must have 1 to 100 characters, got {len(description)}"
        )
    return description


def shorten(text: str) -> str:
    """Joins the lines of a text and shortens it to the length of a description.

    Parameters
    -----------
    text: :class:`str`
        The text to shorten.

    Returns
    --------
    :class:`str`
        The text, or ``...`` if it is empty.
    """
    text = " ".join(text.split())
    return (text if len(text) <= 100 else f"{text[:99]}…") or "..."


def parse_docstring(callback: Any) -> tuple[str, dict[str, str]]:
    """Reads the description of a callback and its parameters from the docstring.

    Parameters
    -----------
    callback: Any
        The callback to read.

    Returns
    --------
    tuple[:class:`str`, dict[:class:`str`, :class:`str`]]
        The first paragraph, and the descriptions in the ``Parameters`` section mapped by
        parameter name.
    """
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
    """The option type an annotation is converted to."""

    type: OptionType
    """The type of the option."""
    convert: Callable[[Any], Any] | None = None
    """The function that converts the value sent by Discord, if it has to be converted."""
    choices: tuple[Choice, ...] = ()
    """The values to choose from."""
    channel_types: tuple[ChannelType, ...] = ()
    """The types of channels that can be selected."""


def _to_user(value: Any) -> Any:
    """Returns the user of a member, as Discord sends members for options used in a guild.

    Parameters
    -----------
    value: Any
        The value of the option.

    Returns
    --------
    Any
        The user.
    """
    return value.user if isinstance(value, Member) else value


def _to_member(value: Any) -> Any:
    """Checks that the value of an option is a member.

    Parameters
    -----------
    value: Any
        The value of the option.

    Raises
    -------
    TypeError
        The user is not in the guild.

    Returns
    --------
    Any
        The member.
    """
    if isinstance(value, User):
        raise TypeError(f"the user {value.id} is not a member of the guild")
    return value


def _unwrap(annotation: Any) -> tuple[tuple[Any, ...], Option, bool]:
    """Splits an annotation into its types, its settings and whether it accepts :data:`None`.

    Parameters
    -----------
    annotation: Any
        The annotation of the parameter.

    Returns
    --------
    tuple[tuple[Any, ...], :class:`Option`, :class:`bool`]
        The members of the union or the only type, the settings, and whether the annotation
        accepts :data:`None`.
    """
    settings, optional = Option(), False
    while True:
        members = union_members(annotation)
        types = tuple(member for member in members if member is not type(None))
        optional = optional or len(types) < len(members)
        if len(types) != 1 or typing.get_origin(types[0]) is not Annotated:
            return types, settings, optional
        annotation, *metadata = typing.get_args(types[0])
        settings = next(
            (item for item in metadata if isinstance(item, Option)), settings
        )


def _resolve_choices(
    values: Sequence[Any], convert: Callable[[Any], Any] | None
) -> _Resolved:
    """Returns the option type of a list of choices.

    Parameters
    -----------
    values: Sequence[Any]
        The values or enum members to choose from.
    convert: Callable[[Any], Any] | :data:`None`
        The function that converts the chosen value.

    Raises
    -------
    TypeError
        The values are not all strings, integers or numbers.

    Returns
    --------
    :class:`_Resolved`
        The option type.
    """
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
    """Returns the option type of an annotation.

    Parameters
    -----------
    members: tuple[Any, ...]
        The members of the union, or the only type.

    Raises
    -------
    TypeError
        The annotation is not supported.

    Returns
    --------
    :class:`_Resolved`
        The option type.
    """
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
        ):
            raise TypeError("options must be normal or keyword-only parameters")
        if annotation is parameter.empty:
            raise TypeError("options must have a type annotation")
        members, settings, optional = _unwrap(annotation)
        resolved = _resolve(members)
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

        required = parameter.default is parameter.empty and not optional
        return cls(
            parameter=parameter.name,
            name=check_name(settings.name or parameter.name),
            description=shorten(description)
            if settings.description is None
            else check_description(settings.description),
            required=required,
            default=None if parameter.default is parameter.empty else parameter.default,
            resolved=resolved,
            settings=settings,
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

    def value(self, options: Mapping[str, Any]) -> Any:
        """Returns the value passed to the callback.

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
