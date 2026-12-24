"""The types of dictionaries."""

from __future__ import annotations

from typing import TYPE_CHECKING, Required, TypedDict

if TYPE_CHECKING:
    from .protocols import SnowflakeLike

__all__ = ("ChannelPosition", "InteractionGuild", "RolePosition")


class ChannelPosition(TypedDict, total=False):
    """The new position of a channel, used by :meth:`Guild.edit_channel_positions`. Keys that are left out are not changed."""

    id: Required[SnowflakeLike]
    """The channel or its ID."""
    position: int | None
    """The new position."""
    parent_id: SnowflakeLike | None
    """The new category, or :data:`None` to remove the channel from its category."""
    lock_permissions: bool | None
    """Whether to copy the permissions of the new category."""


class RolePosition(TypedDict, total=False):
    """The new position of a role, used by :meth:`Guild.edit_role_positions`."""

    id: Required[SnowflakeLike]
    """The role or its ID."""
    position: int | None
    """The new position."""


class InteractionGuild(TypedDict):
    """The data of :attr:`Interaction.guild`. Use :meth:`Interaction.get_guild` to get the whole guild from the cache."""

    id: str
    """The ID of the guild."""
    locale: str
    """The preferred locale of the guild."""
    features: list[str]
    """The features enabled for the guild."""
