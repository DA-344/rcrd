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
them. This determines the types of components the listener handles. It can be left out, in
which case the listener handles every type.

The data stored with ``cache_data`` is also returned by :meth:`Interaction.get_cached_data`, and
can be changed with :meth:`Interaction.set_cached_data`.

:func:`component_listener` creates a listener without a client, which can be added later with
:meth:`Client.add`. Submitted modals are handled by the listeners created with
:func:`modal_listener`.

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
from collections.abc import Awaitable, Callable
from dataclasses import dataclass, field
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
from ._typing import (
    Bindable,
    CoroutineFunction,
    callback_parameters,
    callback_signature,
    check_callback,
    resolve_alias,
    union_members,
)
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
    "component_listener",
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

type ListenerErrorCallback = Callable[[Interaction, Exception], Awaitable[Any]]

type ComponentCallback = CoroutineFunction


def _compile(template: str | re.Pattern[str]) -> re.Pattern[str]:
    if isinstance(template, re.Pattern):
        return template
    parts = re.split(r"\{([A-Za-z_][A-Za-z0-9_]*)\}", template)
    regex = "".join(
        re.escape(part) if index % 2 == 0 else f"(?P<{part}>.+?)"
        for index, part in enumerate(parts)
    )
    return re.compile(f"^{regex}$")


def _example(template: str | re.Pattern[str]) -> str | None:
    if isinstance(template, re.Pattern):
        return None
    return re.sub(r"\{[A-Za-z_][A-Za-z0-9_]*\}", "0", template)


def _converter(annotation: Any) -> Callable[[str], Any]:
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


@dataclass(eq=False)
class _Listener(Bindable):
    callback: CoroutineFunction
    """The coroutine function that is called."""
    pattern: re.Pattern[str]
    """The regular expression the custom ID must match."""
    converters: dict[str, Callable[[str], Any]]
    """The functions that convert the placeholders, mapped by parameter name."""
    _error_handler: ListenerErrorCallback | None = field(
        default=None, init=False, repr=False
    )
    _example: str | None = field(default=None, init=False, repr=False)

    def _is_shadowed_by(self, other: _Listener) -> bool:
        # Only the first listener that matches a custom ID is called.
        return self._example is not None and bool(
            other.pattern.fullmatch(self._example)
        )

    async def __call__(self, *args: Any, **kwargs: Any) -> Any:
        """Calls the callback, so that the decorated function can still be used."""
        return await self.callback(*args, **kwargs)

    def error[F: CoroutineFunction](self, func: F) -> F:
        """A decorator that registers the error handler of the listener.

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
        check_callback(func)
        self._error_handler = func
        return func

    def _match(self, custom_id: str) -> dict[str, Any] | None:
        found = self.pattern.fullmatch(custom_id)
        if found is None:
            return None
        kwargs: dict[str, Any] = {}
        for name, convert in self.converters.items():
            value = found.group(name)
            kwargs[name] = convert(value) if value is not None else None
        return kwargs

    async def _invoke(self, interaction: Interaction, values: dict[str, Any]) -> None:
        raise NotImplementedError

    async def invoke(self, interaction: Interaction, values: dict[str, Any]) -> None:
        """|coro|

        Calls the callback, and the error handler if it raises an exception.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction to handle.
        values: dict[:class:`str`, Any]
            The converted placeholders, as returned by ``match``.
        """
        try:
            await self._invoke(interaction, values)
        except Exception as error:
            if self._error_handler is None:
                raise
            await self._error_handler(interaction, error)


def _placeholders(
    pattern: re.Pattern[str], parameters: list[tuple[inspect.Parameter, Any]]
) -> dict[str, Callable[[str], Any]]:
    by_name = {
        parameter.name: annotation
        for parameter, annotation in parameters
        if parameter.kind in (parameter.POSITIONAL_OR_KEYWORD, parameter.KEYWORD_ONLY)
    }
    takes_kwargs = any(p.kind is p.VAR_KEYWORD for p, _ in parameters)
    return {
        group: _converter(by_name[group]) if group in by_name else str
        for group in pattern.groupindex
        if group in by_name or takes_kwargs
    }


@dataclass(eq=False)
class ComponentListener(_Listener):
    """Represents a listener created with :func:`component_listener`."""

    types: tuple[type[Any], ...]
    """The component classes the listener handles."""
    takes_component: bool
    """Whether the callback receives the component."""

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
        name = check_callback(callback)
        pattern = _compile(template)
        parameters = callback_parameters(callback)
        first, annotation = parameters[0] if parameters else (None, None)
        takes_component = (
            first is not None
            and first.kind in (first.POSITIONAL_ONLY, first.POSITIONAL_OR_KEYWORD)
            and first.name not in pattern.groupindex
        )
        types = tuple(DISPATCHABLE)
        if first is not None and takes_component:
            if annotation is first.empty:
                raise TypeError(
                    f"{name}: annotate the component parameter with its class, e.g. `{first.name}: rcrd.Button`"
                )
            types = _component_types(annotation, name)
            parameters = parameters[1:]
        converters = _placeholders(pattern, parameters)
        arguments = (None, None) if takes_component else (None,)
        try:
            callback_signature(callback).bind(*arguments, **dict.fromkeys(converters))
        except TypeError as error:
            raise TypeError(
                f"{name}: the custom_id groups do not match the callback signature ({error})"
            ) from error
        listener = cls(callback, pattern, converters, types, takes_component)
        listener._example = _example(template)
        return listener

    def _is_shadowed_by(self, other: _Listener) -> bool:
        return (
            isinstance(other, ComponentListener)
            and not self.component_types.isdisjoint(other.component_types)
            and super()._is_shadowed_by(other)
        )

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
        return self._match(custom_id)

    async def _invoke(self, interaction: Interaction, values: dict[str, Any]) -> None:
        if self.takes_component:
            await self.callback(interaction, self.component_for(interaction), **values)
        else:
            await self.callback(interaction, **values)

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


def component_listener(
    custom_id: str | re.Pattern[str],
) -> Callable[[ComponentCallback], ComponentListener]:
    """A decorator that creates a listener for component interactions without adding it to a client.

    The listener has to be added with :meth:`Client.add`. :meth:`Client.component_listener` does
    both.

    Parameters
    -----------
    custom_id: :class:`str` | re.Pattern[:class:`str`]
        The template or regular expression the custom ID must match.

    Returns
    --------
    Callable[[:class:`ComponentCallback`], :class:`ComponentListener`]
        The decorator that creates the listener.
    """
    return lambda callback: ComponentListener.create(custom_id, callback)
