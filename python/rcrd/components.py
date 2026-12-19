"""The components of messages and modals, and the listeners that handle them.

A component listener is called when a component with a matching custom ID is used:

.. code-block:: python3

    @client.component_listener("ticket:close:{ticket_id}")
    async def close_ticket(interaction: rcrd.Interaction, component: rcrd.Button, ticket_id: int):
        data = await component.get_cached_data()
        await interaction.respond(f"Closing #{ticket_id} opened by <@{data['opened_by']}>", ephemeral=True)

    button = rcrd.Button(
        style=rcrd.ButtonStyle.DANGER,
        label="Close",
        custom_id="ticket:close:42",
        cache_data=lambda: {"opened_by": author.id},
    )
    await channel.send(components=[rcrd.ActionRow([button])])

The ``component`` parameter must be annotated with a component class, or with a union of
them. This determines the types of components the listener handles.

Placeholders in the custom ID are passed to the parameters with the same name. They are
converted to the annotated type, which can be ``int``, ``float``, ``bool``, ``str`` or any
other callable that accepts a string.

Listeners that are registered when the client starts also handle components that were
sent earlier. The data returned by ``get_cached_data`` is only available after a restart
if the cache is persistent.

Messages that use layout components, such as :class:`Container`, :class:`Collapsible` and
:class:`OverflowMenu`, must have the :attr:`MessageFlags.IS_COMPONENTS_V2` flag. Their text
is displayed with :class:`TextDisplay` instead of the content of the message.

:class:`Component`, :class:`MessageComponent` and :class:`ModalComponent` can be used with
:func:`isinstance` to check whether an object is a component and where it can be used. Some
components can be used in both messages and modals.
"""

from __future__ import annotations

import inspect
import re
import typing
from collections.abc import Callable
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

from ._component_types import (
    Component,
    ComponentLike,
    MessageComponent,
    MessageComponentLike,
    ModalComponent,
    ModalComponentLike,
)
from ._rcrd import (
    ActionRow,
    Button,
    ChannelSelect,
    Checkbox,
    CheckboxGroup,
    ChoiceOption,
    Collapsible,
    CollapsibleItem,
    ColorPicker,
    ComponentEmbed,
    Container,
    FileComponent,
    FileUpload,
    Label,
    MediaGallery,
    MediaGalleryItem,
    MentionableSelect,
    MenuActionItem,
    OverflowMenu,
    OverflowMenuGroup,
    PartialEmoji,
    RadioGroup,
    RoleSelect,
    Section,
    SelectDefaultValue,
    SelectOption,
    Separator,
    StringSelect,
    TextDisplay,
    TextInput,
    Thumbnail,
    UnfurledMediaItem,
    UserSelect,
)
from ._typing import CoroutineFunction, resolve_alias, union_members
from .enums import ComponentType

if TYPE_CHECKING:
    from ._rcrd import Interaction

__all__ = (
    "DISPATCHABLE",
    "ActionRow",
    "Button",
    "ChannelSelect",
    "Checkbox",
    "CheckboxGroup",
    "ChoiceOption",
    "Collapsible",
    "CollapsibleItem",
    "ColorPicker",
    "Component",
    "ComponentEmbed",
    "ComponentLike",
    "ComponentListener",
    "ComponentType",
    "Container",
    "FileComponent",
    "FileUpload",
    "InteractiveComponent",
    "Label",
    "MediaGallery",
    "MediaGalleryItem",
    "MentionableSelect",
    "MenuActionItem",
    "MessageComponent",
    "MessageComponentLike",
    "ModalComponent",
    "ModalComponentLike",
    "OverflowMenu",
    "OverflowMenuGroup",
    "PartialEmoji",
    "RadioGroup",
    "RoleSelect",
    "Section",
    "SelectDefaultValue",
    "SelectOption",
    "Separator",
    "StringSelect",
    "TextDisplay",
    "TextInput",
    "Thumbnail",
    "UnfurledMediaItem",
    "UserSelect",
)

type InteractiveComponent = (
    Button
    | StringSelect
    | UserSelect
    | RoleSelect
    | MentionableSelect
    | ChannelSelect
    | MenuActionItem
)
"""The components that send an interaction when they are used."""

DISPATCHABLE: dict[type[Any], ComponentType] = {
    Button: ComponentType.BUTTON,
    StringSelect: ComponentType.STRING_SELECT,
    UserSelect: ComponentType.USER_SELECT,
    RoleSelect: ComponentType.ROLE_SELECT,
    MentionableSelect: ComponentType.MENTIONABLE_SELECT,
    ChannelSelect: ComponentType.CHANNEL_SELECT,
    MenuActionItem: ComponentType.MENU_ACTION_ITEM,
}
"""The component classes that listeners can handle, mapped to their type."""

type ComponentCallback = CoroutineFunction
"""A coroutine function that handles a component interaction."""


def _compile(template: str | re.Pattern[str]) -> re.Pattern[str]:
    """Converts a custom ID template to a regular expression.

    Parameters
    -----------
    template: :class:`str` | re.Pattern[:class:`str`]
        The template or regular expression.

    Returns
    --------
    re.Pattern[:class:`str`]
        The regular expression that matches the template. Regular expressions are returned
        unchanged.
    """
    if isinstance(template, re.Pattern):
        return template
    parts = re.split(r"\{([A-Za-z_][A-Za-z0-9_]*)\}", template)
    regex = "".join(
        re.escape(part) if index % 2 == 0 else f"(?P<{part}>.+?)"
        for index, part in enumerate(parts)
    )
    return re.compile(f"^{regex}$")


def _converter(annotation: Any) -> Callable[[str], Any]:
    """Returns the function that converts a placeholder to its annotated type.

    Parameters
    -----------
    annotation: Any
        The annotation of the parameter.

    Raises
    -------
    TypeError
        The annotation is not supported.

    Returns
    --------
    Callable[[:class:`str`], Any]
        The function that converts the text of the placeholder.
    """
    annotation = resolve_alias(annotation)
    if annotation in (inspect.Parameter.empty, str, Any):
        return str
    if annotation is bool:
        return lambda value: value.lower() in ("1", "true", "yes", "on")
    members = union_members(annotation)
    if len(members) > 1:
        return _converter(
            next(member for member in members if member is not type(None))
        )
    if callable(annotation):
        return typing.cast("Callable[[str], Any]", annotation)
    raise TypeError(f"cannot convert a custom_id placeholder to {annotation!r}")


def _component_types(annotation: Any, where: str) -> tuple[type[Any], ...]:
    """Returns the component classes in an annotation.

    Parameters
    -----------
    annotation: Any
        The annotation of the component parameter.
    where: :class:`str`
        The name of the callback, used in error messages.

    Raises
    -------
    TypeError
        The annotation is not an interactive component class.

    Returns
    --------
    tuple[type[Any], ...]
        The component classes.
    """
    types = tuple(
        member for member in union_members(annotation) if member is not type(None)
    )
    for candidate in types:
        if candidate not in DISPATCHABLE:
            names = ", ".join(cls.__name__ for cls in DISPATCHABLE)
            raise TypeError(
                f"{where}: the component parameter must be annotated with one of {names}, got {candidate!r}"
            )
    return types


@dataclass(frozen=True)
class ComponentListener:
    """Represents a listener registered with :meth:`Client.component_listener`."""

    callback: ComponentCallback
    """The coroutine function that is called when a component is used."""
    pattern: re.Pattern[str]
    """The regular expression the custom ID must match."""
    types: tuple[type[Any], ...]
    """The component classes the listener handles."""
    converters: dict[str, Callable[[str], Any]]
    """The functions that convert the placeholders, mapped by parameter name."""

    @classmethod
    def create(
        cls, template: str | re.Pattern[str], callback: ComponentCallback
    ) -> ComponentListener:
        """Creates a listener from a callback. The signature of the callback is checked.

        Parameters
        -----------
        template: :class:`str` | re.Pattern[:class:`str`]
            The template or regular expression the custom ID must match.
        callback: :class:`ComponentCallback`
            The coroutine to call when a component is used.

        Raises
        -------
        TypeError
            The callback is not a coroutine, or its signature does not match the template.

        Returns
        --------
        :class:`ComponentListener`
            The created listener.
        """
        name = getattr(callback, "__qualname__", repr(callback))
        if not inspect.iscoroutinefunction(callback):
            raise TypeError(f"{name} must be an async function")
        pattern = _compile(template)
        signature = inspect.signature(callback)
        parameters = list(signature.parameters.values())
        positional = [
            p
            for p in parameters
            if p.kind in (p.POSITIONAL_ONLY, p.POSITIONAL_OR_KEYWORD)
        ]
        if len(positional) < 2:
            raise TypeError(f"{name} must take (interaction, component, ...)")
        hints = typing.get_type_hints(callback)
        component = positional[1].name
        if component not in hints:
            raise TypeError(
                f"{name}: annotate the component parameter with its class, e.g. `{component}: rcrd.Button`"
            )
        types = _component_types(hints[component], name)
        converters: dict[str, Callable[[str], Any]] = {}
        takes_kwargs = any(p.kind is p.VAR_KEYWORD for p in parameters)
        by_name = {p.name: p for p in parameters if p not in positional[:2]}
        for group in pattern.groupindex:
            if group in by_name and by_name[group].kind in (
                inspect.Parameter.POSITIONAL_OR_KEYWORD,
                inspect.Parameter.KEYWORD_ONLY,
            ):
                converters[group] = _converter(
                    hints.get(group, inspect.Parameter.empty)
                )
            elif takes_kwargs:
                converters[group] = str
        try:
            signature.bind(None, None, **dict.fromkeys(converters))
        except TypeError as error:
            raise TypeError(
                f"{name}: the custom_id groups do not match the callback signature ({error})"
            ) from error
        return cls(callback, pattern, types, converters)

    @property
    def component_types(self) -> frozenset[ComponentType]:
        """frozenset[:class:`ComponentType`]: The component types the listener handles."""
        return frozenset(DISPATCHABLE[cls] for cls in self.types)

    def match(self, custom_id: str, component_type: Any) -> dict[str, Any] | None:
        """Checks whether the listener handles a component.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the component.
        component_type: Any
            The type of the component.

        Returns
        --------
        dict[:class:`str`, Any] | :data:`None`
            The keyword arguments for the callback, or :data:`None` if the listener does not handle
            the component.
        """
        if component_type not in self.component_types:
            return None
        found = self.pattern.fullmatch(custom_id)
        if found is None:
            return None
        kwargs: dict[str, Any] = {}
        for name, convert in self.converters.items():
            value = found.group(name)
            kwargs[name] = convert(value) if value is not None else None
        return kwargs

    def component_for(self, interaction: Interaction) -> InteractiveComponent:
        """Returns the component used in an interaction.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction to get the component from.

        Raises
        -------
        ValueError
            The component does not have the expected type.

        Returns
        --------
        :class:`InteractiveComponent`
            The component that was used.
        """
        component = interaction.component
        if isinstance(component, self.types):
            return typing.cast("InteractiveComponent", component)
        raise ValueError(
            f"component {interaction.custom_id!r} does not match the interaction's component type"
        )
