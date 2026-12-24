"""The listeners that handle submitted modals.

A modal listener is called when a modal with a matching custom ID is submitted. Its parameters are
the fields of the modal: the name of a parameter is the ``custom_id`` of the field it receives.

.. code-block:: python3

    @client.modal_listener("ticket:{ticket_id}")
    async def on_ticket(
        interaction: rcrd.Interaction,
        ticket_id: int,
        subject: str,
        helper: rcrd.Member,
        details: str | None,
    ) -> None:
        await interaction.respond(f"#{ticket_id}: {subject}", ephemeral=True)

    await interaction.send_modal(
        "ticket:42",
        "Open a ticket",
        [
            rcrd.Label("Subject", rcrd.TextInput("subject")),
            rcrd.Label("Helper", rcrd.UserSelect("helper")),
            rcrd.Label("Details", rcrd.TextInput("details", required=False)),
        ],
        cache_data={"opened_by": interaction.author.id},
    )

Here, ``subject`` receives the text of ``TextInput("subject")``, and ``ticket_id`` receives the
placeholder in the custom ID of the modal. The order of the parameters does not matter, and fields
without a parameter are ignored. Values are converted to the annotated type:

- :class:`str`, :class:`int`, :class:`float`, :class:`bool`, enums and other callables that accept
  a string
- :class:`User`, :class:`Member`, :class:`Role`, :class:`Channel` and its subclasses,
  :class:`Attachment` and unions of them
- ``list`` of any of these, for fields that accept several values

A field whose custom ID is not a valid parameter name can be read from
:attr:`Interaction.modal_values`, which has every value before it is converted.

Fields that were left empty are passed as the default value of the parameter, or as :data:`None` if
the annotation accepts it.

A value that cannot be converted raises :exc:`ValueError`, which can be handled with
:meth:`ModalListener.error`.

Only the listener is kept in memory. The data of a modal that has to be available when it is
submitted can be stored in the cache with ``cache_data``, and is returned by
:meth:`Interaction.get_cached_data`.
"""

from __future__ import annotations

import inspect
import re
import typing
from collections.abc import Callable
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any

from ._rcrd import Attachment, Member, Role, User
from ._typing import (
    CoroutineFunction,
    callback_parameters,
    check_callback,
    resolve_alias,
    union_members,
)
from .channels import Channel
from .components import _compile, _converter, _example, _Listener, _placeholders

if TYPE_CHECKING:
    from ._rcrd import Interaction

__all__ = ("ModalListener", "modal_listener")


def _is_object(cls: Any) -> bool:
    return isinstance(cls, type) and issubclass(
        cls, (User, Member, Role, Attachment, Channel)
    )


@dataclass(frozen=True)
class _Field:
    name: str
    many: bool
    optional: bool
    default: Any
    classes: tuple[type[Any], ...]
    convert: Callable[[str], Any]

    @classmethod
    def create(cls, parameter: inspect.Parameter, annotation: Any) -> _Field:
        members = union_members(annotation)
        types = tuple(member for member in members if member is not type(None))
        optional = len(types) < len(members)
        many = len(types) == 1 and (
            types[0] is list or typing.get_origin(types[0]) is list
        )
        if many:
            types = union_members(next(iter(typing.get_args(types[0])), str))
        if any(_is_object(member) for member in types):
            if not all(_is_object(member) for member in types):
                raise TypeError(f"cannot convert a field to {annotation!r}")
            return cls(parameter.name, many, optional, parameter.default, types, str)
        if len(types) != 1:
            raise TypeError(f"cannot convert a field to {annotation!r}")
        return cls(
            parameter.name,
            many,
            optional,
            parameter.default,
            (),
            _converter(resolve_alias(types[0])),
        )

    def value(self, interaction: Interaction, values: dict[str, Any]) -> Any:
        raw = values.get(self.name)
        if raw is None or raw == "" or raw == []:
            if self.default is not inspect.Parameter.empty:
                return self.default
            if self.optional:
                return None
            if self.many:
                return []
            if self.name not in values:
                names = ", ".join(map(repr, values)) or "no fields"
                raise ValueError(
                    f"the modal does not have a field with the custom ID {self.name!r}, which is the name of a parameter (it has {names})"
                )
            if raw == "" and self.convert is str and not self.classes:
                return ""
            raise ValueError(f"the field {self.name!r} is empty")
        items = raw if isinstance(raw, list) else [raw]
        converted = [self._convert(interaction, item) for item in items]
        return converted if self.many else converted[0]

    def _convert(self, interaction: Interaction, item: Any) -> Any:
        if not self.classes:
            # Checkboxes are already booleans.
            return self.convert(item) if isinstance(item, str) else item
        found = interaction.resolve(item)
        if isinstance(found, Member) and Member not in self.classes:
            found = found.user
        if not isinstance(found, self.classes):
            names = " or ".join(cls.__name__ for cls in self.classes)
            raise ValueError(f"the value of the field {self.name!r} is not a {names}")
        return found


@dataclass(eq=False)
class ModalListener(_Listener):
    """Represents a listener created with :func:`modal_listener`."""

    fields: tuple[_Field, ...]
    """The parameters that receive the value of a field."""

    @classmethod
    def create(
        cls, template: str | re.Pattern[str], callback: CoroutineFunction
    ) -> ModalListener:
        """Creates a listener from a callback. The signature of the callback is checked.

        Parameters
        -----------
        template: :class:`str` | re.Pattern[:class:`str`]
            The template or regular expression the custom ID must match.
        callback: :class:`CoroutineFunction`
            The coroutine to call when a modal is submitted.

        Raises
        -------
        TypeError
            The callback is not a coroutine, or its signature is not supported.

        Returns
        --------
        :class:`ModalListener`
            The created listener.
        """
        name = check_callback(callback)
        pattern = _compile(template)
        parameters = callback_parameters(callback)
        converters = _placeholders(pattern, parameters)
        fields = []
        for parameter, annotation in parameters:
            if parameter.name in converters or parameter.kind is parameter.VAR_KEYWORD:
                continue
            if parameter.kind not in (
                parameter.POSITIONAL_OR_KEYWORD,
                parameter.KEYWORD_ONLY,
            ):
                raise TypeError(
                    f"{name}: fields must be normal or keyword-only parameters"
                )
            try:
                fields.append(_Field.create(parameter, annotation))
            except TypeError as error:
                raise TypeError(
                    f"{name}, parameter {parameter.name!r}: {error}"
                ) from error
        listener = cls(callback, pattern, converters, tuple(fields))
        listener._example = _example(template)
        return listener

    def match(self, custom_id: str) -> dict[str, Any] | None:
        """Checks whether the listener handles a modal.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the modal.

        Returns
        --------
        dict[:class:`str`, Any] | :data:`None`
            The converted placeholders, or :data:`None` if the listener does not handle the modal.
        """
        return self._match(custom_id)

    async def _invoke(self, interaction: Interaction, values: dict[str, Any]) -> None:
        submitted = interaction.modal_values
        fields = {
            field.name: field.value(interaction, submitted) for field in self.fields
        }
        await self.callback(interaction, **values, **fields)


def modal_listener(
    custom_id: str | re.Pattern[str],
) -> Callable[[CoroutineFunction], ModalListener]:
    """A decorator that creates a listener for submitted modals.

    The callback receives the interaction, the placeholders of the custom ID, and the fields of the
    modal. Every field is passed to the parameter that has its ``custom_id`` as name, converted to
    the annotated type:

    .. code-block:: python3

        @rcrd.modal_listener("ticket:{ticket_id}")
        async def on_ticket(
            interaction: rcrd.Interaction,
            ticket_id: int,       # {ticket_id} in the custom ID of the modal
            subject: str,         # rcrd.TextInput("subject")
            helper: rcrd.Member,  # rcrd.UserSelect("helper")
            details: str | None,  # rcrd.TextInput("details", required=False)
        ) -> None: ...

    The annotation can be :class:`str`, :class:`int`, :class:`float`, :class:`bool`, an enum or
    another callable that accepts a string. Fields that select or upload something can use
    :class:`User`, :class:`Member`, :class:`Role`, :class:`Channel` and its subclasses,
    :class:`Attachment`, or a union of them. Fields that accept several values use a ``list``.

    The listener has to be added to a client with :meth:`Client.add`.
    :meth:`Client.modal_listener` does both.

    Parameters
    -----------
    custom_id: :class:`str` | re.Pattern[:class:`str`]
        The template or regular expression the custom ID must match.

    Returns
    --------
    Callable[[CoroutineFunction], :class:`ModalListener`]
        The decorator that creates the listener.
    """
    return lambda callback: ModalListener.create(custom_id, callback)
