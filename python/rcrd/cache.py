"""The cache used by the client.

Every gateway event is passed to the cache before it is dispatched. The default
cache is :class:`MemoryCache`, which stores the data in memory. Another cache can be
used by passing an object that implements :class:`Cache` to :class:`Client`.

The methods of a cache can either return a value or an awaitable. They are called in
the event loop, so methods that are not coroutines should not block.

Methods that are missing behave as if nothing was cached. Exceptions raised by a cache
are reported to :func:`sys.unraisablehook` and do not stop the client.

The cache also stores the ``cache_data`` of components. It is written before the method
that sends or edits a message returns, and can be read with ``get_cached_data``. The
``cache_data`` of a modal is stored for the user who opened it, until they open another modal
that has data.
"""

from __future__ import annotations

from collections.abc import Awaitable
from typing import TYPE_CHECKING, Any, Protocol, runtime_checkable

if TYPE_CHECKING:
    from ._rcrd import (
        Channel,
        Guild,
        Member,
        Message,
        Role,
        SnowflakeLike,
        User,
        VoiceState,
    )

__all__ = ("BaseCache", "Cache")

type _MaybeAwaitable[T] = T | Awaitable[T]


@runtime_checkable
class Cache(Protocol):
    """A protocol for caches.

    Custom caches can subclass :class:`BaseCache` to only implement some of the methods.
    """

    def update(self, event: str, payload: Any) -> _MaybeAwaitable[None]:
        """Updates the cache with a gateway event. This is called for every event that is received.

        Parameters
        -----------
        event: :class:`str`
            The name of the event.
        payload: Any
            The data of the event.
        """
        ...

    def current_user(self) -> _MaybeAwaitable[User | None]:
        """Returns the current user.

        Returns
        --------
        :class:`User` | :data:`None`
            The current user, or :data:`None` if it is not cached.
        """
        ...

    def user(self, user_id: SnowflakeLike) -> _MaybeAwaitable[User | None]:
        """Returns a cached user.

        Parameters
        -----------
        user_id: :class:`SnowflakeLike`
            The ID of the user.

        Returns
        --------
        :class:`User` | :data:`None`
            The user, or :data:`None` if it is not cached.
        """
        ...

    def guild(self, guild_id: SnowflakeLike) -> _MaybeAwaitable[Guild | None]:
        """Returns a cached guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        :class:`Guild` | :data:`None`
            The guild, or :data:`None` if it is not cached.
        """
        ...

    def guild_ids(self) -> _MaybeAwaitable[list[int]]:
        """Returns the IDs of the cached guilds.

        Returns
        --------
        list[:class:`int`]
            The IDs of the guilds.
        """
        ...

    def channel(self, channel_id: SnowflakeLike) -> _MaybeAwaitable[Channel | None]:
        """Returns a cached channel or thread.

        Parameters
        -----------
        channel_id: :class:`SnowflakeLike`
            The ID of the channel.

        Returns
        --------
        :class:`Channel` | :data:`None`
            The channel, or :data:`None` if it is not cached.
        """
        ...

    def guild_channels(self, guild_id: SnowflakeLike) -> _MaybeAwaitable[list[Channel]]:
        """Returns the cached channels and threads of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        list[:class:`Channel`]
            The channels and threads of the guild.
        """
        ...

    def member(
        self, guild_id: SnowflakeLike, user_id: SnowflakeLike
    ) -> _MaybeAwaitable[Member | None]:
        """Returns a cached member of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.
        user_id: :class:`SnowflakeLike`
            The ID of the user.

        Returns
        --------
        :class:`Member` | :data:`None`
            The member, or :data:`None` if it is not cached.
        """
        ...

    def members(self, guild_id: SnowflakeLike) -> _MaybeAwaitable[list[Member]]:
        """Returns the cached members of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        list[:class:`Member`]
            The members of the guild.
        """
        ...

    def role(
        self, guild_id: SnowflakeLike, role_id: SnowflakeLike
    ) -> _MaybeAwaitable[Role | None]:
        """Returns a cached role of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.
        role_id: :class:`SnowflakeLike`
            The ID of the role.

        Returns
        --------
        :class:`Role` | :data:`None`
            The role, or :data:`None` if it is not cached.
        """
        ...

    def message(self, message_id: SnowflakeLike) -> _MaybeAwaitable[Message | None]:
        """Returns a cached message.

        Parameters
        -----------
        message_id: :class:`SnowflakeLike`
            The ID of the message.

        Returns
        --------
        :class:`Message` | :data:`None`
            The message, or :data:`None` if it is not cached.
        """
        ...

    def voice_state(
        self, guild_id: SnowflakeLike, user_id: SnowflakeLike
    ) -> _MaybeAwaitable[VoiceState | None]:
        """Returns the cached voice state of a member.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.
        user_id: :class:`SnowflakeLike`
            The ID of the user.

        Returns
        --------
        :class:`VoiceState` | :data:`None`
            The voice state, or :data:`None` if it is not cached.
        """
        ...

    def voice_states(
        self, guild_id: SnowflakeLike
    ) -> _MaybeAwaitable[list[VoiceState]]:
        """Returns the cached voice states of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        list[:class:`VoiceState`]
            The voice states of the guild.
        """
        ...

    def get_component_data(
        self, custom_id: str, message_id: int
    ) -> _MaybeAwaitable[Any]:
        """Returns the data stored for a component of a message.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the component.
        message_id: :class:`int`
            The ID of the message.

        Returns
        --------
        Any
            The stored data, or :data:`None` if there is none.
        """
        ...

    def set_component_data(
        self, custom_id: str, message_id: int, data: Any
    ) -> _MaybeAwaitable[None]:
        """Stores data for a component of a message.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the component.
        message_id: :class:`int`
            The ID of the message.
        data: Any
            The data to store.
        """
        ...

    def remove_component_data(
        self, custom_id: str, message_id: int
    ) -> _MaybeAwaitable[None]:
        """Removes the data stored for a component of a message.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the component.
        message_id: :class:`int`
            The ID of the message.
        """
        ...

    def get_modal_data(self, custom_id: str, user_id: int) -> _MaybeAwaitable[Any]:
        """Returns the data stored for the modal a user has open.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the modal.
        user_id: :class:`int`
            The ID of the user.

        Returns
        --------
        Any
            The stored data, or :data:`None` if there is none.
        """
        ...

    def set_modal_data(
        self, custom_id: str, user_id: int, data: Any
    ) -> _MaybeAwaitable[None]:
        """Stores data for the modal a user has open.

        Users can only have one open modal, so this can replace the data of their previous one.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the modal.
        user_id: :class:`int`
            The ID of the user.
        data: Any
            The data to store.
        """
        ...


class BaseCache:
    """A base class for custom caches.

    Component and modal data is stored in memory, while every other method does nothing. Subclasses
    can override the methods they need.
    """

    def _components(self) -> dict[int, dict[str, Any]]:
        return self.__dict__.setdefault("_component_data", {})

    def get_component_data(
        self, custom_id: str, message_id: int
    ) -> _MaybeAwaitable[Any]:
        """Returns the data stored for a component of a message.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the component.
        message_id: :class:`int`
            The ID of the message.

        Returns
        --------
        Any
            The stored data, or :data:`None` if there is none.
        """
        return self._components().get(message_id, {}).get(custom_id)

    def set_component_data(
        self, custom_id: str, message_id: int, data: Any
    ) -> _MaybeAwaitable[None]:
        """Stores data for a component of a message.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the component.
        message_id: :class:`int`
            The ID of the message.
        data: Any
            The data to store.
        """
        self._components().setdefault(message_id, {})[custom_id] = data

    def remove_component_data(
        self, custom_id: str, message_id: int
    ) -> _MaybeAwaitable[None]:
        """Removes the data stored for a component of a message.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the component.
        message_id: :class:`int`
            The ID of the message.
        """
        store = self._components()
        if (components := store.get(message_id)) is not None:
            components.pop(custom_id, None)
            if not components:
                store.pop(message_id, None)

    def _modals(self) -> dict[int, tuple[str, Any]]:
        return self.__dict__.setdefault("_modal_data", {})

    def get_modal_data(self, custom_id: str, user_id: int) -> _MaybeAwaitable[Any]:
        """Returns the data stored for the modal a user has open.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the modal.
        user_id: :class:`int`
            The ID of the user.

        Returns
        --------
        Any
            The stored data, or :data:`None` if there is none.
        """
        stored, data = self._modals().get(user_id, (None, None))
        return data if stored == custom_id else None

    def set_modal_data(
        self, custom_id: str, user_id: int, data: Any
    ) -> _MaybeAwaitable[None]:
        """Stores data for the modal a user has open.

        Users can only have one open modal, so this can replace the data of their previous one.

        Parameters
        -----------
        custom_id: :class:`str`
            The custom ID of the modal.
        user_id: :class:`int`
            The ID of the user.
        data: Any
            The data to store.
        """
        self._modals()[user_id] = (custom_id, data)

    def update(self, event: str, payload: Any) -> _MaybeAwaitable[None]:
        """Removes the component data of deleted messages. Other events are ignored.

        Parameters
        -----------
        event: :class:`str`
            The name of the event.
        payload: Any
            The data of the event.
        """
        if event == "MESSAGE_DELETE":
            self._components().pop(payload.id, None)
        elif event == "MESSAGE_DELETE_BULK":
            for message_id in payload.ids:
                self._components().pop(message_id, None)

    def current_user(self) -> _MaybeAwaitable[User | None]:
        """Returns the current user.

        Returns
        --------
        :class:`User` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def user(self, user_id: SnowflakeLike) -> _MaybeAwaitable[User | None]:
        """Returns a cached user.

        Parameters
        -----------
        user_id: :class:`SnowflakeLike`
            The ID of the user.

        Returns
        --------
        :class:`User` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def guild(self, guild_id: SnowflakeLike) -> _MaybeAwaitable[Guild | None]:
        """Returns a cached guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        :class:`Guild` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def guild_ids(self) -> _MaybeAwaitable[list[int]]:
        """Returns the IDs of the cached guilds.

        Returns
        --------
        list[:class:`int`]
            Always an empty list, unless overridden.
        """
        return []

    def channel(self, channel_id: SnowflakeLike) -> _MaybeAwaitable[Channel | None]:
        """Returns a cached channel or thread.

        Parameters
        -----------
        channel_id: :class:`SnowflakeLike`
            The ID of the channel.

        Returns
        --------
        :class:`Channel` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def guild_channels(self, guild_id: SnowflakeLike) -> _MaybeAwaitable[list[Channel]]:
        """Returns the cached channels and threads of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        list[:class:`Channel`]
            Always an empty list, unless overridden.
        """
        return []

    def member(
        self, guild_id: SnowflakeLike, user_id: SnowflakeLike
    ) -> _MaybeAwaitable[Member | None]:
        """Returns a cached member of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.
        user_id: :class:`SnowflakeLike`
            The ID of the user.

        Returns
        --------
        :class:`Member` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def members(self, guild_id: SnowflakeLike) -> _MaybeAwaitable[list[Member]]:
        """Returns the cached members of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        list[:class:`Member`]
            Always an empty list, unless overridden.
        """
        return []

    def role(
        self, guild_id: SnowflakeLike, role_id: SnowflakeLike
    ) -> _MaybeAwaitable[Role | None]:
        """Returns a cached role of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.
        role_id: :class:`SnowflakeLike`
            The ID of the role.

        Returns
        --------
        :class:`Role` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def message(self, message_id: SnowflakeLike) -> _MaybeAwaitable[Message | None]:
        """Returns a cached message.

        Parameters
        -----------
        message_id: :class:`SnowflakeLike`
            The ID of the message.

        Returns
        --------
        :class:`Message` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def voice_state(
        self, guild_id: SnowflakeLike, user_id: SnowflakeLike
    ) -> _MaybeAwaitable[VoiceState | None]:
        """Returns the cached voice state of a member.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.
        user_id: :class:`SnowflakeLike`
            The ID of the user.

        Returns
        --------
        :class:`VoiceState` | :data:`None`
            Always :data:`None`, unless overridden.
        """
        return None

    def voice_states(
        self, guild_id: SnowflakeLike
    ) -> _MaybeAwaitable[list[VoiceState]]:
        """Returns the cached voice states of a guild.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Returns
        --------
        list[:class:`VoiceState`]
            Always an empty list, unless overridden.
        """
        return []
