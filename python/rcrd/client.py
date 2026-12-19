"""The client that connects to Discord."""

from __future__ import annotations

import asyncio
import inspect
import logging
import re
from collections.abc import Awaitable, Callable, Coroutine, Mapping
from typing import TYPE_CHECKING, Any, Unpack, cast

from ._events import EVENT_NAMES, _Listeners
from ._rcrd import GatewayClient, Interaction
from ._typing import CoroutineFunction
from .commands import Command, CommandTree, ContextMenu
from .components import ComponentListener
from .enums import Intents, InteractionType, Status

if TYPE_CHECKING:
    from ._rcrd import Activity, ApplicationCommand, GuildRef, Http, SnowflakeLike, User
    from .cache import Cache
    from .commands.core import CommandOptions

__all__ = ("Client", "default_intents")

log = logging.getLogger("rcrd")
"""The logger used by the library."""

PRIVILEGED_INTENTS = (
    Intents.GUILD_MEMBERS | Intents.GUILD_PRESENCES | Intents.MESSAGE_CONTENT
)
"""The intents that must be enabled in the developer portal."""

ALIASES = {
    "MESSAGE": "MESSAGE_CREATE",
    "MESSAGE_EDIT": "MESSAGE_UPDATE",
    "MEMBER_JOIN": "GUILD_MEMBER_ADD",
    "MEMBER_REMOVE": "GUILD_MEMBER_REMOVE",
}
"""The short names that can be used with :meth:`Client.event`, mapped to the name of the event."""


def default_intents() -> Intents:
    """Returns every intent that is not privileged.

    Returns
    --------
    :class:`Intents`
        The default intents.
    """
    every = Intents(0)
    for intent in Intents:
        every |= intent
    return every & ~PRIVILEGED_INTENTS


class Client(_Listeners):
    """Represents a client that connects to Discord.

    Event listeners can be registered with :meth:`event`, which uses the name of the
    coroutine, or with :meth:`listen`, which accepts the name of the event.

    Parameters
    -----------
    intents: :class:`Intents` | :class:`int`
        The gateway intents to subscribe to. :func:`default_intents` returns the ones that are
        not privileged.
    cache: :class:`Cache` | :data:`None`
        The cache to use. Defaults to the built-in :class:`MemoryCache`.
    shard_count: :class:`int` | :data:`None`
        The number of shards to use. Defaults to the number recommended by Discord.
    compress: :class:`bool` | :data:`None`
        Whether to receive compressed gateway messages.
    large_threshold: :class:`int` | :data:`None`
        The number of members above which a guild no longer sends its offline members,
        between 50 and 250.
    sync_commands: :class:`bool`
        Whether :meth:`start` registers the application commands on Discord before connecting.
        See :meth:`sync_commands` for what this replaces.
    """

    def __init__(
        self,
        *,
        intents: Intents | int,
        cache: Cache | None = None,
        shard_count: int | None = None,
        compress: bool | None = None,
        large_threshold: int | None = None,
        sync_commands: bool = False,
    ) -> None:
        """Creates a client. No connection is made until the client is started.

        Parameters
        -----------
        intents: :class:`Intents` | :class:`int`
            The gateway intents to subscribe to. :func:`default_intents` returns the ones that are
            not privileged.
        cache: :class:`Cache` | :data:`None`
            The cache to use. Defaults to the built-in :class:`MemoryCache`.
        shard_count: :class:`int` | :data:`None`
            The number of shards to use. Defaults to the number recommended by Discord.
        compress: :class:`bool` | :data:`None`
            Whether to receive compressed gateway messages.
        large_threshold: :class:`int` | :data:`None`
            The number of members above which a guild no longer sends its offline members,
            between 50 and 250.
        sync_commands: :class:`bool`
            Whether :meth:`start` registers the application commands on Discord before connecting.
            See :meth:`sync_commands` for what this replaces.
        """
        self.intents = Intents(intents) if not isinstance(intents, Intents) else intents
        self._cache = cache
        self._options: dict[str, Any] = {
            "shard_count": shard_count,
            "compress": compress,
            "large_threshold": large_threshold,
        }
        self._handlers: dict[str, list[Callable[[Any], Awaitable[Any]]]] = {}
        self._error_handler: Callable[[str, BaseException], Awaitable[Any]] | None = (
            None
        )
        self._waiters: dict[
            str, list[tuple[asyncio.Future[Any], Callable[[Any], bool] | None]]
        ] = {}
        self._tasks: set[asyncio.Task[Any]] = set()
        self._gateway: GatewayClient | None = None
        self._component_listeners: list[ComponentListener] = []
        self._sync_commands = sync_commands
        self._commands = CommandTree()

    @property
    def gateway(self) -> GatewayClient:
        """:class:`GatewayClient`: The underlying gateway client.

        This raises :exc:`RuntimeError` if the client is not logged in.
        """
        if self._gateway is None:
            raise RuntimeError(
                "the client is not logged in; call login() or start() first"
            )
        return self._gateway

    @property
    def http(self) -> Http:
        """:class:`Http`: The HTTP client used to make requests."""
        return self.gateway.http

    @property
    def cache(self) -> Cache:
        """:class:`Cache`: The cache used by the client."""
        return cast("Cache", self.gateway.cache)

    @property
    def user(self) -> User | None:
        """:class:`User` | :data:`None`: The current user. This is :data:`None` until the client has logged in."""
        return self._gateway.authenticated_user if self._gateway is not None else None

    async def get_user(self) -> User | None:
        """|coro|

        Returns the current user from the cache.

        Raises
        -------
        RuntimeError
            The client is not logged in.

        Returns
        --------
        :class:`User` | :data:`None`
            The current user, or :data:`None` if it is not cached.
        """
        return await self.gateway.get_user()

    @property
    def is_ready(self) -> bool:
        """:class:`bool`: Whether the connection is ready."""
        return self._gateway is not None and self._gateway.is_ready

    def guild(self, guild_id: SnowflakeLike) -> GuildRef:
        """Creates a reference to a guild that only holds its ID.
        This does not make a request, so the guild is not checked.

        Parameters
        -----------
        guild_id: :class:`SnowflakeLike`
            The ID of the guild.

        Raises
        -------
        RuntimeError
            The client is not logged in.

        Returns
        --------
        :class:`GuildRef`
            The reference to the guild.
        """
        return self.gateway.guild(guild_id)

    def event[F: CoroutineFunction](self, func: F) -> F:
        """A decorator that registers an event listener.
        The event is determined by the name of the coroutine, which must be ``on_`` followed by the
        name of the event. For example, ``on_message_create`` listens to ``MESSAGE_CREATE``. The
        short names ``on_message``, ``on_message_edit``, ``on_member_join`` and ``on_member_remove``
        are also supported.
        A coroutine called ``on_error`` receives the name of the event and the exception when a
        listener raises one.

        Parameters
        -----------
        func: F
            The coroutine to register.

        Raises
        -------
        TypeError
            The function is not a coroutine.
        ValueError
            The name of the function does not belong to a known event.

        Returns
        --------
        F
            The coroutine that was registered.
        """
        handler = func
        callback_name = getattr(func, "__name__", "")
        if not callback_name.startswith("on_"):
            raise ValueError(
                f"event handlers are named on_<event>, got {callback_name!r}"
            )
        if not inspect.iscoroutinefunction(func):
            raise TypeError(f"{callback_name} must be an async function")
        name = callback_name[3:].upper()
        if name == "ERROR":
            self._error_handler = func
            return handler
        self._listen(ALIASES.get(name, name))(func)
        return handler

    def _listen(self, event: str) -> Callable[[Any], Any]:
        """Creates the decorator used to register event listeners.

        Parameters
        -----------
        event: :class:`str`
            The name of the event.

        Raises
        -------
        ValueError
            The event is not known.

        Returns
        --------
        Callable[[Any], Any]
            The decorator that registers the listener.
        """
        event = event.upper()
        if event not in EVENT_NAMES:
            raise ValueError(f"unknown event {event!r}")

        def decorator(func: Any) -> Any:
            """Registers the listener."""
            if not inspect.iscoroutinefunction(func):
                raise TypeError(
                    f"{getattr(func, '__name__', func)!r} must be an async function"
                )
            self._handlers.setdefault(event, []).append(func)
            return func

        return decorator

    @property
    def commands(self) -> CommandTree:
        """:class:`CommandTree`: The application commands of the client."""
        return self._commands

    def command(
        self,
        name: str | None = None,
        *,
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CoroutineFunction], Command]:
        """A decorator that adds a slash command. This is a shortcut for :meth:`CommandTree.command`.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CoroutineFunction], :class:`Command`]
            The decorator that creates the command.
        """
        return self._commands.command(name, description=description, **options)

    def context_menu(
        self, name: str | None = None, **options: Unpack[CommandOptions]
    ) -> Callable[[CoroutineFunction], ContextMenu]:
        """A decorator that adds a context menu command. This is a shortcut for
        :meth:`CommandTree.context_menu`.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CoroutineFunction], :class:`ContextMenu`]
            The decorator that creates the command.
        """
        return self._commands.context_menu(name, **options)

    async def sync_commands(
        self, *, guild: SnowflakeLike | None = None
    ) -> list[ApplicationCommand]:
        """|coro|

        Registers the application commands on Discord.

        This replaces the global commands and the commands of every guild that has its own.
        Commands that are registered on Discord but were not added to the client are deleted.

        Parameters
        -----------
        guild: :class:`SnowflakeLike` | :data:`None`
            The only guild whose commands are registered. The global commands are not changed if
            this is given.

        Raises
        -------
        HTTPException
            Registering the commands failed.
        RuntimeError
            The client is not logged in.

        Returns
        --------
        list[:class:`ApplicationCommand`]
            The registered commands.
        """
        return await self._commands.sync(self.http, guild=guild)

    def component_listener[F: CoroutineFunction](
        self, custom_id: str | re.Pattern[str]
    ) -> Callable[[F], F]:
        """A decorator that registers a listener for component interactions.
        The coroutine receives the interaction and the component that was used. The component
        parameter must be annotated with a component class, which determines the type of component
        the listener handles.
        Placeholders in the template, such as ``ticket_id`` in ``"ticket:close:{ticket_id}"``, are
        passed to the parameters with the same name and converted to their annotated type.
        Only the first listener that matches an interaction is called.

        Parameters
        -----------
        custom_id: :class:`str` | re.Pattern[:class:`str`]
            The template or regular expression the custom ID must match.

        Returns
        --------
        Callable[[F], F]
            The decorator that registers the listener.
        """

        def decorator(func: F) -> F:
            """Registers the listener."""
            self._component_listeners.append(ComponentListener.create(custom_id, func))
            return func

        return decorator

    def remove_component_listener(self, func: Callable[..., Awaitable[Any]]) -> None:
        """Removes a coroutine from the component listeners.

        Parameters
        -----------
        func: Callable[..., Awaitable[Any]]
            The coroutine to remove.
        """
        self._component_listeners = [
            listener
            for listener in self._component_listeners
            if listener.callback is not func
        ]

    def remove_listener(
        self, event: str, func: Callable[[Any], Awaitable[Any]]
    ) -> None:
        """Removes a coroutine from the listeners of an event.
        Nothing happens if the coroutine is not registered.

        Parameters
        -----------
        event: :class:`str`
            The name of the event.
        func: Callable[[Any], Awaitable[Any]]
            The coroutine to remove.
        """
        handlers = self._handlers.get(event.upper(), [])
        if func in handlers:
            handlers.remove(func)

    async def _wait_for(
        self, event: str, check: Callable[[Any], bool] | None, timeout: float | None
    ) -> Any:
        """|coro|

        Waits for an event that passes the check.

        Parameters
        -----------
        event: :class:`str`
            The name of the event.
        check: Callable[[Any], :class:`bool`] | :data:`None`
            The function that decides whether an event is accepted. Every event is accepted if
            this is :data:`None`.
        timeout: :class:`float` | :data:`None`
            The number of seconds to wait, or :data:`None` to wait indefinitely.

        Raises
        -------
        ValueError
            The event is not known.
        TimeoutError
            No event was accepted in time.

        Returns
        --------
        Any
            The data of the event.
        """
        event = event.upper()
        if event not in EVENT_NAMES:
            raise ValueError(f"unknown event {event!r}")
        future: asyncio.Future[Any] = asyncio.get_running_loop().create_future()
        waiters = self._waiters.setdefault(event, [])
        waiters.append((future, check))
        try:
            return await asyncio.wait_for(future, timeout)
        finally:
            entry = (future, check)
            if entry in waiters:
                waiters.remove(entry)

    async def on_error(self, event: str, error: BaseException) -> None:
        """|coro|

        The default error handler, which logs the exception.

        Parameters
        -----------
        event: :class:`str`
            The name of the event whose listener raised the exception.
        error: :class:`BaseException`
            The exception that was raised.
        """
        log.error("unhandled exception in %s handler", event, exc_info=error)

    async def login(self, token: str) -> None:
        """|coro|

        Logs in with the given token, without connecting to the gateway.

        Parameters
        -----------
        token: :class:`str`
            The bot token.

        Raises
        -------
        HTTPException
            Logging in failed.
        """
        options = {
            key: value for key, value in self._options.items() if value is not None
        }
        gateway = GatewayClient(token, self.intents, cache=self._cache, **options)
        await gateway.login()
        self._gateway = gateway

    async def connect(self) -> None:
        """|coro|

        Connects to the gateway and dispatches events until the connection is closed.

        Raises
        -------
        RuntimeError
            The client is not logged in.
        """
        gateway = self.gateway
        await gateway.start()
        while True:
            item = await gateway.next_event()
            if item is None:
                break
            name, payload, _shard = item
            self.dispatch(name, payload)

    async def start(self, token: str) -> None:
        """|coro|

        Logs in and connects to the gateway. The client is closed when the connection ends.

        Parameters
        -----------
        token: :class:`str`
            The bot token.

        Raises
        -------
        HTTPException
            Logging in failed.
        """
        await self.login(token)
        try:
            if self._sync_commands:
                await self.sync_commands()
            await self.connect()
        finally:
            await self.close()

    def run(self, token: str, *, log_level: int | None = logging.INFO) -> None:
        """Runs the client until it is closed or interrupted.
        This blocks the current thread and manages the event loop. Use :meth:`start` if an event
        loop is already running.

        Parameters
        -----------
        token: :class:`str`
            The bot token.
        log_level: :class:`int` | :data:`None`
            The level of the logging set up by the library. No logging is set up if this is
            :data:`None`, or if it was already configured.
        """
        if log_level is not None and not logging.getLogger().handlers:
            logging.basicConfig(
                level=log_level,
                format="%(asctime)s %(levelname)s %(name)s: %(message)s",
            )
        try:
            asyncio.run(self.start(token))
        except KeyboardInterrupt:
            pass

    async def close(self) -> None:
        """|coro|

        Closes the connection to Discord and cancels the running listeners.
        """
        if self._gateway is not None:
            self._gateway.close()
        for task in list(self._tasks):
            task.cancel()

    def dispatch(self, event: str, payload: Any) -> None:
        """Dispatches an event to its listeners and to the calls waiting for it.

        Parameters
        -----------
        event: :class:`str`
            The name of the event.
        payload: Any
            The data of the event.
        """
        for future, check in list(self._waiters.get(event, ())):
            if future.done():
                continue
            try:
                if check is None or check(payload):
                    future.set_result(payload)
            except Exception as error:
                future.set_exception(error)
        for handler in self._handlers.get(event, ()):
            self._spawn(self._run_handler(event, handler, payload), f"rcrd:{event}")
        if (
            self._component_listeners
            and event == "INTERACTION_CREATE"
            and isinstance(payload, Interaction)
        ):
            self._dispatch_component(payload)
        if (
            len(self._commands)
            and event == "INTERACTION_CREATE"
            and isinstance(payload, Interaction)
            and payload.command_path
        ):
            name = f"command:{' '.join(payload.command_path)}"
            self._spawn(
                self._run_handler(name, self._commands.dispatch, payload),
                f"rcrd:{name}",
            )

    def _spawn(self, coro: Coroutine[Any, Any, None], name: str) -> None:
        """Runs a coroutine in the background and keeps track of it until it finishes.

        Parameters
        -----------
        coro: Coroutine[Any, Any, :data:`None`]
            The coroutine to run.
        name: :class:`str`
            The name of the task.
        """
        task = asyncio.create_task(coro, name=name)
        self._tasks.add(task)
        task.add_done_callback(self._tasks.discard)

    def _dispatch_component(self, interaction: Interaction) -> None:
        """Calls the first component listener that matches an interaction.

        Parameters
        -----------
        interaction: :class:`Interaction`
            The interaction to dispatch.
        """
        data = interaction.data
        if interaction.kind != InteractionType.MESSAGE_COMPONENT or data is None:
            return
        custom_id = interaction.custom_id
        if custom_id is None:
            return
        listeners = tuple(self._component_listeners)
        name = f"component:{custom_id}"

        async def run(payload: Interaction) -> None:
            """Calls the listener with the component and the converted placeholders."""
            for listener in listeners:
                kwargs = listener.match(custom_id, data.component_type)
                if kwargs is not None:
                    await listener.callback(
                        payload, listener.component_for(payload), **kwargs
                    )
                    return

        self._spawn(self._run_handler(name, run, interaction), f"rcrd:{name}")

    async def _run_handler(
        self, event: str, handler: Callable[[Any], Awaitable[Any]], payload: Any
    ) -> None:
        """|coro|

        Calls a listener and passes any exception it raises to the error handler.

        Parameters
        -----------
        event: :class:`str`
            The name of the event.
        handler: Callable[[Any], Awaitable[Any]]
            The listener to call.
        payload: Any
            The data of the event.
        """
        try:
            await handler(payload)
        except asyncio.CancelledError:
            raise
        except Exception as error:
            try:
                if self._error_handler is not None:
                    await self._error_handler(event, error)
                else:
                    await self.on_error(event, error)
            except Exception:
                log.exception("error handler raised")

    def update_presence(
        self,
        status: Status | str = Status.ONLINE,
        *,
        activity: Activity | Mapping[str, Any] | None = None,
        afk: bool = False,
        since: int | None = None,
    ) -> None:
        """Changes the client's presence.

        Parameters
        -----------
        status: :class:`Status` | :class:`str`
            The status to show.
        activity: :class:`Activity` | Mapping[:class:`str`, Any] | :data:`None`
            The activity to show, such as ``{"name": "a game", "type": 0}``.
        afk: :class:`bool`
            Whether the client is AFK.
        since: :class:`int` | :data:`None`
            When the client went idle, in Unix milliseconds.

        Raises
        -------
        RuntimeError
            The client is not logged in.
        """
        self.gateway.update_presence(status, activity=activity, afk=afk, since=since)
