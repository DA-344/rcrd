"""Bundles, which are classes that hold commands and listeners.

.. code-block:: python3

    class Moderation(
        rcrd.Bundle,
        default_member_permissions=rcrd.Permissions.KICK_MEMBERS,
        contexts=[rcrd.InteractionContextType.GUILD],
    ):
        def __init__(self, database: Database) -> None:
            self.database = database

        mod = rcrd.Group("mod", "Moderation commands.")

        @mod.command()
        async def kick(self, interaction: rcrd.Interaction, member: rcrd.Member) -> None:
            ...

        @rcrd.modal_listener("appeal:{case_id}")
        async def on_appeal(self, interaction: rcrd.Interaction, case_id: int) -> None:
            ...

        @rcrd.before_invoke
        async def log_use(self, ctx: rcrd.Context) -> None:
            await self.database.log(ctx.command.qualified_name)

    client.add(Moderation(database))

The decorators are the ones that do not need a client. The settings given after the base class are
used by every command that does not have its own. Checks and hooks only apply to the commands of
the bundle.

The objects in the class are templates. Every instance has its own copies, whose callbacks receive
the instance as ``self``, so a bundle does not have to call ``super().__init__()``.
"""

from __future__ import annotations

from collections.abc import Iterable, Iterator, Sequence
from typing import TYPE_CHECKING, Any, ClassVar, Self

from ._typing import Bindable, needs_self
from .commands.core import BaseCommand, CommandNode, Group, _snowflake
from .commands.hooks import Hook

if TYPE_CHECKING:
    from .enums import (
        ApplicationIntegrationType,
        InteractionContextType,
        Permissions,
    )
    from .protocols import SnowflakeLike

__all__ = ("Bundle",)


def is_template(item: Any) -> bool:
    if isinstance(item, Group):
        return any(is_template(child) for child in item.commands.values())
    return needs_self(getattr(item, "callback", None))


class Bundle:
    """The base class of bundles, which hold commands, listeners and hooks.

    The settings are given when the class is defined. They are inherited by its subclasses and
    used by the commands and groups that do not have their own. Iterating over an instance returns
    the commands and listeners that are added to the client, without the commands inside groups.

    Parameters
    -----------
    guilds: Iterable[:class:`SnowflakeLike`] | :data:`None`
        The guilds the commands are registered to.
    default_member_permissions: :class:`Permissions` | :class:`int` | :data:`None`
        The permissions a member needs to use the commands.
    nsfw: :class:`bool` | :data:`None`
        Whether the commands can only be used in age-restricted channels.
    contexts: Sequence[:class:`InteractionContextType`] | :data:`None`
        The contexts in which the commands can be used.
    integration_types: Sequence[:class:`ApplicationIntegrationType`] | :data:`None`
        The installation types the commands are available for.

    Raises
    -------
    TypeError
        A command belongs to a group that is not defined in the class.
    """

    _bundle_templates: ClassVar[dict[str, Bindable]] = {}
    _bundle_settings: ClassVar[dict[str, Any]] = {}
    _bundle_items: list[Any]
    _hooks: list[Hook]

    def __init_subclass__(
        cls,
        *,
        guilds: Iterable[SnowflakeLike] | None = None,
        default_member_permissions: Permissions | int | None = None,
        nsfw: bool | None = None,
        contexts: Sequence[InteractionContextType] | None = None,
        integration_types: Sequence[ApplicationIntegrationType] | None = None,
        **kwargs: Any,
    ) -> None:
        super().__init_subclass__(**kwargs)
        given = {
            "guild_ids": None
            if guilds is None
            else frozenset(_snowflake(guild) for guild in guilds),
            "default_member_permissions": default_member_permissions,
            "nsfw": nsfw,
            "contexts": contexts,
            "integration_types": integration_types,
        }
        cls._bundle_settings = {
            **cls._bundle_settings,
            **{name: value for name, value in given.items() if value is not None},
        }
        templates: dict[str, Bindable] = {}
        for base in reversed(cls.__mro__):
            for name, value in vars(base).items():
                # An attribute replaces the object with the same name in a base class.
                templates.pop(name, None)
                if isinstance(value, Bindable):
                    templates[name] = value
        roots = {id(value) for value in templates.values()}
        for name, value in templates.items():
            if isinstance(value, CommandNode) and id(value.root) not in roots:
                raise TypeError(
                    f"{cls.__name__}.{name} belongs to the group {value.root.name!r}, which must be defined in the bundle"
                )
        cls._bundle_templates = templates

    def __new__(cls, *args: Any, **kwargs: Any) -> Self:
        self = super().__new__(cls)
        self._bundle_items, self._hooks = [], []
        bound: dict[int, Any] = {}
        for template in cls._bundle_templates.values():
            if id(template) in bound or (
                isinstance(template, CommandNode) and template.parent is not None
            ):
                continue
            item = template._bind(self, bound)
            if isinstance(item, Hook):
                self._hooks.append(item)
                continue
            if isinstance(item, CommandNode):
                self._apply_settings(item)
            self._bundle_items.append(item)
        for name, template in cls._bundle_templates.items():
            setattr(self, name, bound[id(template)])
        return self

    def __iter__(self) -> Iterator[Any]:
        """Returns an iterator over the commands and listeners that are added to the client."""
        return iter(tuple(self._bundle_items))

    def walk(self) -> Iterator[CommandNode]:
        """Returns an iterator over every command and group of the bundle.

        Returns
        --------
        Iterator[:class:`CommandNode`]
            The commands and groups. Groups are followed by their commands.
        """
        for item in self:
            if isinstance(item, CommandNode):
                yield item
            if isinstance(item, Group):
                yield from item.walk()

    def _apply_settings(self, command: CommandNode) -> None:
        for name, value in self._bundle_settings.items():
            if name == "integration_types" and not isinstance(command, BaseCommand):
                continue
            current = getattr(command, name)
            # Permissions can be 0, which only allows administrators and must not be replaced.
            if current is None or current is False or current == frozenset():
                setattr(command, name, value)
