"""The client that connects to Discord."""

from __future__ import annotations

import asyncio
import logging
import re
import typing
from collections.abc import Awaitable, Callable, Coroutine, Iterable, Mapping, Sequence
from contextvars import ContextVar
from dataclasses import dataclass
from pathlib import Path
from types import ModuleType
from typing import TYPE_CHECKING, Any, ClassVar, Generic, Unpack, cast, overload

from ._events import EVENT_NAMES, _Listeners
from ._rcrd import GatewayClient, Http, Interaction, MemoryRateLimiter, Message
from ._typing import (
    Bindable,
    CacheT,
    ContextT,
    CoroutineFunction,
    InteractionT,
    TreeT,
    added,
    check_callback,
    generic_arguments,
    maybe_await,
    resolve_class,
)
from .bundles import Bundle, is_template
from .commands import (
    Command,
    CommandTree,
    Context,
    ContextMenu,
    Duet,
    Group,
    Hook,
    PrefixCommand,
    UnknownCommand,
    after_invoke,
    before_invoke,
    check,
    command,
    context_menu,
    duet,
    prefix_command,
)
from .commands.core import _created, _snowflake
from .commands.hooks import handle_error
from .components import ComponentListener, _Listener, component_listener
from .enums import Intents, InteractionType, Status, TeamMembershipState
from .modals import ModalListener, modal_listener
from .modules import (
    LoadedModule,
    ModuleSource,
    forget,
    import_source,
    module_path,
)

if TYPE_CHECKING:
    from ._rcrd import (
        Activity,
        ApplicationCommand,
        GuildRef,
        SnowflakeLike,
        User,
        VoiceConnection,
    )
    from .commands.core import (
        CommandCallback,
        CommandOptions,
        GroupOptions,
        SharedOptions,
    )
    from .commands.hooks import HookCallback
    from .ratelimits import RateLimiter
    from .voice import VoiceProtocol

__all__ = ("Client", "EventListener", "default_intents", "event", "listen")

type PrefixValue = str | Sequence[str] | None

type Prefix = PrefixValue | Callable[[Message], PrefixValue | Awaitable[PrefixValue]]

log = logging.getLogger("rcrd")

PRIVILEGED_INTENTS = (
    Intents.GUILD_MEMBERS | Intents.GUILD_PRESENCES | Intents.MESSAGE_CONTENT
)

ALIASES = {
    "MESSAGE": "MESSAGE_CREATE",
    "MESSAGE_EDIT": "MESSAGE_UPDATE",
    "MEMBER_JOIN": "GUILD_MEMBER_ADD",
    "MEMBER_REMOVE": "GUILD_MEMBER_REMOVE",
}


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


def _without_prefix(content: str, prefix: str | Sequence[str]) -> str | None:
    prefixes = (prefix,) if isinstance(prefix, str) else prefix
    matching = [len(item) for item in prefixes if content.startswith(item)]
    return content[max(matching) :] if matching else None


def _warn_if_shadowed(listener: _Listener, others: Sequence[_Listener]) -> None:
    for other in others:
        if listener._is_shadowed_by(other):
            log.warning(
                "%s was added before %s and matches some of its custom IDs, such as %r. Only the first listener is called, so add the most specific one first",
                getattr(other.callback, "__qualname__", other.callback),
                getattr(listener.callback, "__qualname__", listener.callback),
                listener._example,
            )
            return


@dataclass(eq=False)
class EventListener(Bindable):
    """Represents an event listener created with :func:`event` or :func:`listen`."""

    event: str
    """The name of the event, or ``ERROR`` and ``SETUP`` for the special listeners."""
    callback: CoroutineFunction
    """The coroutine function that receives the data of the event."""

    async def __call__(self, *args: Any, **kwargs: Any) -> Any:
        """Calls the callback, so that the decorated function can still be used."""
        return await self.callback(*args, **kwargs)


def event(func: CoroutineFunction) -> EventListener:
    """A decorator that creates an event listener without adding it to a client.

    The listener has to be added with :meth:`Client.add`. :meth:`Client.event` does both, and
    describes the names the coroutine can have.

    Parameters
    -----------
    func: CoroutineFunction
        The coroutine that receives the data of the event.

    Raises
    -------
    TypeError
        The function is not a coroutine.
    ValueError
        The name of the function does not belong to a known event.

    Returns
    --------
    :class:`EventListener`
        The created listener.
    """
    callback_name = getattr(func, "__name__", "")
    if not callback_name.startswith("on_"):
        raise ValueError(f"event handlers are named on_<event>, got {callback_name!r}")
    check_callback(func)
    name = callback_name[3:].upper()
    if name in ("ERROR", "SETUP"):
        return EventListener(name, func)
    return listen(ALIASES.get(name, name))(func)


def listen(event: str) -> Callable[[CoroutineFunction], EventListener]:
    """A decorator that creates an event listener without adding it to a client.

    The listener has to be added with :meth:`Client.add`. :meth:`Client.listen` does both.

    Parameters
    -----------
    event: :class:`str`
        The name of the event, such as ``"MESSAGE_CREATE"``.

    Raises
    -------
    ValueError
        The event is not known.

    Returns
    --------
    Callable[[CoroutineFunction], :class:`EventListener`]
        The decorator that creates the listener.
    """
    name = event.upper()
    if name not in EVENT_NAMES:
        raise ValueError(f"unknown event {event!r}")

    def decorator(func: CoroutineFunction) -> EventListener:
        check_callback(func)
        return EventListener(name, func)

    return decorator


type Addable = (
    Command
    | ContextMenu
    | Group
    | PrefixCommand
    | ComponentListener
    | ModalListener
    | EventListener
    | Hook
    | Bundle
)

_loading: ContextVar[tuple[Client, list[Any]] | None] = ContextVar(
    "_loading", default=None
)

type _Classes = tuple[type[Interaction], type[Context[Any]], type[CommandTree[Any]]]

_DEFAULT_CLASSES: _Classes = (Interaction, Context, CommandTree)


def _resolve_classes(
    arguments: tuple[Any, ...], module: str, inherited: _Classes
) -> _Classes:
    classes: list[type] = list(inherited)
    for index, (value, expected) in enumerate(zip(arguments, _DEFAULT_CLASSES)):
        resolved = resolve_class(value, module, expected)
        if resolved is not None:
            classes[index] = resolved
    return cast("_Classes", tuple(classes))


class Client(
    _Listeners[InteractionT],
    Generic[InteractionT, ContextT, TreeT, CacheT],  # noqa: UP046
):
    """Represents a client that connects to Discord.

    Event listeners can be registered with :meth:`event`, which uses the name of the
    coroutine, or with :meth:`listen`, which accepts the name of the event.

    The type arguments are the classes of the interactions, of the contexts of commands and of the
    tree that holds the commands. The client creates instances of them, so the subclasses can add
    attributes and methods that are typed everywhere they are received:

    .. code-block:: python3

        class MyInteraction(rcrd.Interaction):
            async def respond_error(self, text: str) -> None:
                await self.respond(f"⚠️ {text}", ephemeral=True)

        class MyContext(rcrd.Context["Bot"]): ...

        class Tree(commands.CommandTree["Bot"]): ...

        class Bot(rcrd.Client[MyInteraction, MyContext, Tree]):
            def __init__(self, database: Database) -> None:
                super().__init__(intents=rcrd.default_intents())
                self.database = database

        bot = Bot(database)
        bot.commands                               # Tree
        await bot.wait_for("INTERACTION_CREATE")   # MyInteraction

    The arguments that are left out use the default classes: :class:`Interaction`,
    :class:`Context` and :class:`CommandTree`. ``rcrd.Client[MyInteraction](intents=...)`` also
    works without a subclass.

    The fourth type argument is only used for type checking. It is the type of :attr:`cache`, such
    as :class:`MemoryCache`.

    Parameters
    -----------
    intents: :class:`Intents` | :class:`int`
        The gateway intents to subscribe to. :func:`default_intents` returns the ones that are
        not privileged.
    cache: :class:`Cache` | :data:`None`
        The cache to use. Defaults to the built-in :class:`MemoryCache`.
    rate_limiter: :class:`RateLimiter` | :data:`None`
        The rate limiter to use. Defaults to a :class:`MemoryRateLimiter`.
    shard_count: :class:`int` | :data:`None`
        The number of shards to use. Defaults to the number recommended by Discord.
    compress: :class:`bool` | :data:`None`
        Whether to receive compressed gateway messages.
    large_threshold: :class:`int` | :data:`None`
        The number of members above which a guild no longer sends its offline members,
        between 50 and 250.
    prefix: :class:`str` | Sequence[:class:`str`] | Callable[[:class:`Message`], Any] | :data:`None`
        The prefix of :class:`Duet` and :class:`PrefixCommand`, such as ``"!"``. It can also be a
        function or coroutine function that returns the prefix for a message. Commands cannot be
        used by sending a message if this is :data:`None`.
    timeout: :class:`float` | :data:`None`
        The number of seconds to wait for the response of a request. Defaults to 30.
    max_retries: :class:`int` | :data:`None`
        How many times a request is sent again after it fails. Defaults to 3. See :class:`Http`.
    base_url: :class:`str` | :data:`None`
        The base URL of requests, for example to use a proxy or to test the client. The token is
        sent to it.
    """

    def __init__(
        self,
        *,
        intents: Intents | int,
        cache: CacheT | None = None,
        rate_limiter: RateLimiter | None = None,
        shard_count: int | None = None,
        compress: bool | None = None,
        large_threshold: int | None = None,
        prefix: Prefix = None,
        timeout: float | None = None,
        max_retries: int | None = None,
        base_url: str | None = None,
    ) -> None:
        """Creates a client. No connection is made until the client is started.

        Parameters
        -----------
        intents: :class:`Intents` | :class:`int`
            The gateway intents to subscribe to. :func:`default_intents` returns the ones that are
            not privileged.
        cache: :class:`Cache` | :data:`None`
            The cache to use. Defaults to the built-in :class:`MemoryCache`.
        rate_limiter: :class:`RateLimiter` | :data:`None`
            The rate limiter to use. Defaults to a :class:`MemoryRateLimiter`.
        shard_count: :class:`int` | :data:`None`
            The number of shards to use. Defaults to the number recommended by Discord.
        compress: :class:`bool` | :data:`None`
            Whether to receive compressed gateway messages.
        large_threshold: :class:`int` | :data:`None`
            The number of members above which a guild no longer sends its offline members,
            between 50 and 250.
        prefix: :class:`str` | Sequence[:class:`str`] | Callable[[:class:`Message`], Any] | :data:`None`
            The prefix of :class:`Duet` and :class:`PrefixCommand`, such as ``"!"``. It can also be a
            function or coroutine function that returns the prefix for a message. Commands cannot be
            used by sending a message if this is :data:`None`.
        timeout: :class:`float` | :data:`None`
            The number of seconds to wait for the response of a request. Defaults to 30.
        max_retries: :class:`int` | :data:`None`
            How many times a request is sent again after it fails. Defaults to 3. See :class:`Http`.
        base_url: :class:`str` | :data:`None`
            The base URL of requests, for example to use a proxy or to test the client. The token is
            sent to it.
        """
        self.prefix = prefix
        """The prefix of commands that are used by sending a message. See :class:`PrefixCommand`."""
        self.intents = Intents(intents) if not isinstance(intents, Intents) else intents
        self._cache = cache
        self._rate_limiter: RateLimiter = (
            MemoryRateLimiter() if rate_limiter is None else rate_limiter
        )
        self._options: dict[str, Any] = {
            "shard_count": shard_count,
            "compress": compress,
            "large_threshold": large_threshold,
        }
        self._http_options: dict[str, Any] = {
            "timeout": timeout,
            "max_retries": max_retries,
            "base_url": base_url,
        }
        self._owner_ids: frozenset[int] | None = None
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
        self._modal_listeners: list[ModalListener] = []
        self._setup_handlers: list[CoroutineFunction] = []
        self._is_set_up = False
        self._modules: dict[str, LoadedModule] = {}
        self._classes = type(self)._class_arguments()
        self._classes_source: Any = None
        self._commands: CommandTree[Any] | None = None

    _resolved_classes: ClassVar[_Classes]

    @classmethod
    def _class_arguments(cls) -> _Classes:
        if "_resolved_classes" not in vars(cls):
            inherited = next(
                (
                    base._class_arguments()
                    for base in cls.__mro__[1:]
                    if issubclass(base, Client)
                ),
                _DEFAULT_CLASSES,
            )
            arguments = generic_arguments(cls, Client) or ()
            cls._resolved_classes = _resolve_classes(
                arguments, cls.__module__, inherited
            )
        return cls._resolved_classes

    def _types(self) -> _Classes:
        # rcrd.Client[...](...) sets __orig_class__ after __init__.
        alias = vars(self).get("__orig_class__")
        if alias is not self._classes_source:
            self._classes_source = alias
            self._classes = _resolve_classes(
                typing.get_args(alias),
                type(self).__module__,
                type(self)._class_arguments(),
            )
        return self._classes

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
    def cache(self) -> CacheT:
        """:class:`Cache`: The cache used by the client. Its type is the fourth type argument of the client."""
        return cast("CacheT", self.gateway.cache)

    @property
    def rate_limiter(self) -> RateLimiter:
        """:class:`RateLimiter`: The rate limiter used by the client."""
        return self._rate_limiter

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

    async def fetch_owner_ids(self) -> frozenset[int]:
        """|coro|

        Fetches the IDs of the users who own the application. They are only fetched once after
        each :meth:`login`.

        If the application belongs to a team, these are its owner and the members who can manage
        it. Members who have not accepted the invitation or can only view the application are not
        included.

        Raises
        -------
        HTTPException
            Fetching the application failed.
        RuntimeError
            The client is not logged in.

        Returns
        --------
        frozenset[:class:`int`]
            The IDs of the owners.
        """
        if self._owner_ids is None:
            application = await self.http.fetch_application()
            team, owner = application.team, application.owner
            if team is not None:
                self._owner_ids = frozenset(
                    {
                        team.owner_user_id,
                        *(
                            member.user.id
                            for member in team.members
                            if member.membership_state == TeamMembershipState.ACCEPTED
                            and member.role in ("admin", "developer")
                        ),
                    }
                )
            else:
                self._owner_ids = frozenset(() if owner is None else (owner.id,))
        return self._owner_ids

    async def is_owner(self, user: SnowflakeLike) -> bool:
        """|coro|

        Checks whether a user owns the application. See :meth:`fetch_owner_ids`.

        .. code-block:: python3

            @client.check
            async def only_owners(ctx: rcrd.Context) -> bool:
                return await client.is_owner(ctx.author)

        Parameters
        -----------
        user: :class:`SnowflakeLike`
            The user or their ID.

        Raises
        -------
        HTTPException
            Fetching the application failed.
        RuntimeError
            The client is not logged in.

        Returns
        --------
        :class:`bool`
            Whether the user is an owner.
        """
        return _snowflake(user) in await self.fetch_owner_ids()

    @property
    def is_ready(self) -> bool:
        """:class:`bool`: Whether the connection is ready."""
        return self._gateway is not None and self._gateway.is_ready

    @property
    def voice_connections(self) -> list[VoiceConnection | VoiceProtocol]:
        """list[:class:`VoiceConnection` | :class:`VoiceProtocol`]: The client's voice connections, which are kept until the client leaves the channel.

        Use :meth:`GuildRef.voice_connection` to get the one of a guild.
        """
        # The extension can be built without support for voice.
        return getattr(self._gateway, "voice_connections", [])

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
        listener raises one. A coroutine called ``on_setup`` receives the client after it has
        logged in and before it connects, which is the right time to load modules.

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
        self.add(event(func))
        return func

    def _listen(self, event: str) -> Callable[[Any], Any]:
        create = listen(event)

        def decorator(func: Any) -> Any:
            self.add(create(func))
            return func

        return decorator

    def add(self, *items: Addable) -> None:
        """Adds commands and listeners that were created without a client.

        This makes it possible to define them in modules that do not have access to the client:

        .. code-block:: python3

            # moderation.py
            @rcrd.command()
            async def kick(interaction: rcrd.Interaction, member: rcrd.Member) -> None:
                ...

            @rcrd.component_listener("appeal:{case_id}")
            async def on_appeal(interaction: rcrd.Interaction, case_id: int) -> None:
                ...

            # main.py
            client.add(moderation.kick, moderation.on_appeal)

        Parameters
        -----------
        *items: :class:`Command` | :class:`ContextMenu` | :class:`Group` | :class:`PrefixCommand` | :class:`ComponentListener` | :class:`ModalListener` | :class:`EventListener` | :class:`Hook` | :class:`Bundle`
            The objects to add.

        Raises
        -------
        TypeError
            An object cannot be added to a client.
        ValueError
            The name of a command is already used.
        """
        loading = _loading.get()
        for item in items:
            self._add(item)
            if loading is not None and loading[0] is self:
                loading[1].append(item)

    def _add(self, item: Addable) -> None:
        if isinstance(item, Bundle):
            added_items: list[Addable] = []
            try:
                for child in item:
                    self._add(child)
                    added_items.append(child)
            except Exception:
                # A bundle is either added completely or not at all.
                self.remove(*added_items)
                raise
            return
        if is_template(item):
            raise TypeError(
                f"{item!r} was defined in a class; add an instance of the bundle instead"
            )
        if isinstance(item, (Command, ContextMenu, Group, PrefixCommand)):
            self.commands.add(item)
        elif isinstance(item, Hook):
            self.commands._hooks.append(item)
        elif isinstance(item, ComponentListener):
            _warn_if_shadowed(item, self._component_listeners)
            self._component_listeners.append(item)
        elif isinstance(item, ModalListener):
            _warn_if_shadowed(item, self._modal_listeners)
            self._modal_listeners.append(item)
        elif not isinstance(item, EventListener):
            raise TypeError(f"{item!r} cannot be added to a client")
        elif item.event == "ERROR":
            self._error_handler = item.callback
        elif item.event == "SETUP":
            self._setup_handlers.append(item.callback)
        else:
            self._handlers.setdefault(item.event, []).append(item.callback)

    def remove(self, *items: Addable) -> None:
        """Removes commands and listeners. Listeners that were not added are ignored.

        Parameters
        -----------
        *items: :class:`Command` | :class:`ContextMenu` | :class:`Group` | :class:`PrefixCommand` | :class:`ComponentListener` | :class:`ModalListener` | :class:`EventListener` | :class:`Hook` | :class:`Bundle`
            The objects to remove.

        Raises
        -------
        TypeError
            An object cannot be removed from a client.
        ValueError
            A command was not added to the client.
        """
        for item in items:
            if isinstance(item, Bundle):
                self.remove(*item)
            elif isinstance(item, (Command, ContextMenu, Group, PrefixCommand)):
                self.commands.remove(item)
            elif isinstance(item, Hook):
                if item in self.commands._hooks:
                    self.commands._hooks.remove(item)
            elif isinstance(item, ComponentListener):
                self.remove_component_listener(item)
            elif isinstance(item, ModalListener):
                if item in self._modal_listeners:
                    self._modal_listeners.remove(item)
            elif not isinstance(item, EventListener):
                raise TypeError(f"{item!r} cannot be removed from a client")
            elif item.event == "ERROR":
                if self._error_handler is item.callback:
                    self._error_handler = None
            elif item.event == "SETUP":
                if item.callback in self._setup_handlers:
                    self._setup_handlers.remove(item.callback)
            else:
                self.remove_listener(item.event, item.callback)

    def check[F: HookCallback](self, func: F) -> F:
        """A decorator that adds a check for every command of the client. The function receives the
        :class:`Context`, and the command is only called if it returns a true value. This is a
        shortcut for :func:`check` and :meth:`add`.

        Parameters
        -----------
        func: F
            The function or coroutine function to add.

        Returns
        --------
        F
            The function that was added.
        """
        self.add(check(func))
        return func

    def before_invoke[F: HookCallback](self, func: F) -> F:
        """A decorator that adds a hook that is called before every command of the client. This is
        a shortcut for :func:`before_invoke` and :meth:`add`.

        Parameters
        -----------
        func: F
            The function or coroutine function to add. It receives the :class:`Context`.

        Returns
        --------
        F
            The function that was added.
        """
        self.add(before_invoke(func))
        return func

    def after_invoke[F: HookCallback](self, func: F) -> F:
        """A decorator that adds a hook that is called after every command of the client, also if
        it failed. This is a shortcut for :func:`after_invoke` and :meth:`add`.

        Parameters
        -----------
        func: F
            The function or coroutine function to add. It receives the :class:`Context`.

        Returns
        --------
        F
            The function that was added.
        """
        self.add(after_invoke(func))
        return func

    @property
    def modules(self) -> Mapping[str, ModuleType]:
        """Mapping[:class:`str`, :class:`types.ModuleType`]: The modules that were loaded with
        :meth:`load_module`, mapped by name.
        """
        return {name: loaded.module for name, loaded in self._modules.items()}

    def _find_module(self, source: ModuleSource) -> str | None:
        path = module_path(source)
        if path is None:
            return str(source) if source in self._modules else None
        for name, loaded in self._modules.items():
            file = loaded.module.__file__
            if file is not None and Path(file).resolve() == path:
                return name
        return None

    async def load_module(self, source: ModuleSource) -> ModuleType:
        """|coro|

        Imports a module and calls its ``load`` function, which receives the client and can be a
        coroutine function:

        .. code-block:: python3

            # moderation.py, or moderation/__init__.py
            async def load(client: rcrd.Client) -> None:
                client.add(kick, Moderation())

            # main.py
            @client.event
            async def on_setup(client: rcrd.Client) -> None:
                await client.load_module("moderation")

        Parameters
        -----------
        source: :class:`str` | :class:`os.PathLike`
            The import name of the module, such as ``"bot.moderation"``, or the path of a file or
            of a folder that has an ``__init__.py``.

        Raises
        -------
        AttributeError
            The module does not have a ``load`` function.
        ImportError
            The module does not exist.
        ValueError
            The module is already loaded.

        Returns
        --------
        :class:`types.ModuleType`
            The loaded module.
        """
        if self._find_module(source) is not None:
            raise ValueError(f"the module {str(source)!r} is already loaded")
        path = module_path(source)
        module = import_source(source)
        name = module.__name__
        loaded = LoadedModule(module, source if path is None else path)
        # It is registered first, so that it cannot be loaded twice at the same time.
        self._modules[name] = loaded
        token = _loading.set((self, loaded.items))
        try:
            load = getattr(module, "load", None)
            if load is None:
                raise AttributeError(
                    f"the module {name!r} does not have a load function"
                )
            await maybe_await(load(self))
        except BaseException:
            del self._modules[name]
            self._clean_up(loaded)
            raise
        finally:
            _loading.reset(token)
        return module

    async def unload_module(self, source: ModuleSource) -> None:
        """|coro|

        Calls the ``unload`` function of a module, if it has one, and removes everything that was
        added to the client by its ``load`` function. The function receives the client and can be a
        coroutine function.

        Commands stay registered on Discord until the next :meth:`sync_commands`.

        Parameters
        -----------
        source: :class:`str` | :class:`os.PathLike`
            The name or path of the module.

        Raises
        -------
        ValueError
            The module is not loaded.
        """
        name = self._find_module(source)
        if name is None:
            raise ValueError(f"the module {str(source)!r} is not loaded")
        loaded = self._modules.pop(name)
        try:
            unload = getattr(loaded.module, "unload", None)
            if unload is not None:
                await maybe_await(unload(self))
        finally:
            self._clean_up(loaded)

    async def reload_module(self, source: ModuleSource) -> ModuleType:
        """|coro|

        Unloads a module and loads it again with the current content of its files. It stays
        unloaded if this fails.

        Parameters
        -----------
        source: :class:`str` | :class:`os.PathLike`
            The name or path of the module.

        Raises
        -------
        ValueError
            The module is not loaded.

        Returns
        --------
        :class:`types.ModuleType`
            The new module.
        """
        name = self._find_module(source)
        if name is None:
            raise ValueError(f"the module {str(source)!r} is not loaded")
        original = self._modules[name].source
        await self.unload_module(name)
        return await self.load_module(original)

    def _clean_up(self, loaded: LoadedModule) -> None:
        for item in reversed(loaded.items):
            for child in item if isinstance(item, Bundle) else (item,):
                try:
                    self.remove(child)
                except ValueError:
                    # The module removed the command itself.
                    continue
        forget(loaded.module.__name__)

    @property
    def commands(self) -> TreeT:
        """:class:`CommandTree`: The commands of the client. Its class is the third type argument of the client."""
        if self._commands is None:
            self._commands = self._types()[2](self)
        return cast("TreeT", self._commands)

    def get_context(
        self,
        source: Interaction | Message,
        command: Command | ContextMenu | PrefixCommand | None = None,
    ) -> ContextT:
        """Creates the context of a command that was used, as an instance of the second type
        argument of the client.

        This can be overridden to create contexts differently, such as with more arguments.

        Parameters
        -----------
        source: :class:`Interaction` | :class:`Message`
            The interaction or message that used the command.
        command: :class:`Command` | :class:`ContextMenu` | :class:`PrefixCommand` | :data:`None`
            The command that was used, or :data:`None` if it does not exist.

        Returns
        --------
        :class:`Context`
            The created context.
        """
        context_cls = self._types()[1]
        if isinstance(source, Message):
            context = context_cls(command, message=source, client=self)
        else:
            context = context_cls(command, interaction=source, client=self)
        return cast("ContextT", context)

    @overload
    def command(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], Command]: ...
    @overload
    def command[C: Command](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., C],
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], C]: ...
    def command(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., Command] | None = None,
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], Command]:
        """A decorator that adds a slash command. This is a shortcut for :func:`command` and
        :meth:`add`.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`Command`] | :data:`None`
            The class of the command. Defaults to :attr:`CommandTree.command_cls` of the tree.
            See :func:`command`.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CommandCallback], :class:`Command`]
            The decorator that creates the command.
        """
        create = command(
            name,
            cls=cls or self.commands.command_cls,
            description=description,
            **options,
        )
        return added(create, self.add)

    @overload
    def duet(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], Duet]: ...
    @overload
    def duet[D: Duet](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., D],
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], D]: ...
    def duet(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., Duet] | None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], Duet]:
        """A decorator that adds a command that can be used as a slash command and with the prefix
        of the client. This is a shortcut for :func:`duet` and :meth:`add`.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`Duet`] | :data:`None`
            The class of the duet. Defaults to :attr:`CommandTree.duet_cls` of the tree. See
            :func:`command`.
        aliases: Iterable[:class:`str`]
            The other names that can be used with a prefix.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CommandCallback], :class:`Duet`]
            The decorator that creates the duet.
        """
        create = duet(
            name,
            cls=cls or self.commands.duet_cls,
            aliases=aliases,
            description=description,
            **options,
        )
        return added(create, self.add)

    @overload
    def prefix_command(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[SharedOptions],
    ) -> Callable[[CommandCallback], PrefixCommand]: ...
    @overload
    def prefix_command[P: PrefixCommand](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., P],
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[SharedOptions],
    ) -> Callable[[CommandCallback], P]: ...
    def prefix_command(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., PrefixCommand] | None = None,
        aliases: Iterable[str] = (),
        description: str | None = None,
        **options: Unpack[SharedOptions],
    ) -> Callable[[CommandCallback], PrefixCommand]:
        """A decorator that adds a command that is only used with the prefix of the client. This is
        a shortcut for :func:`prefix_command` and :meth:`add`.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`PrefixCommand`] | :data:`None`
            The class of the command. Defaults to :attr:`CommandTree.prefix_command_cls` of the
            tree. See :func:`command`.
        aliases: Iterable[:class:`str`]
            The other names of the command.
        description: :class:`str` | :data:`None`
            The command's description. Defaults to the first paragraph of the callback's
            docstring.
        **options: Unpack[SharedOptions]
            The other parameters of :class:`CommandNode`, such as ``default_member_permissions``.

        Returns
        --------
        Callable[[CommandCallback], :class:`PrefixCommand`]
            The decorator that creates the command.
        """
        create = prefix_command(
            name,
            cls=cls or self.commands.prefix_command_cls,
            aliases=aliases,
            description=description,
            **options,
        )
        return added(create, self.add)

    @overload
    def create_group(
        self,
        name: str,
        description: str = "...",
        *,
        cls: None = None,
        **options: Unpack[GroupOptions],
    ) -> Group: ...
    @overload
    def create_group[G: Group](
        self,
        name: str,
        description: str = "...",
        *,
        cls: Callable[..., G],
        **options: Unpack[GroupOptions],
    ) -> G: ...
    def create_group(
        self,
        name: str,
        description: str = "...",
        *,
        cls: Callable[..., Group] | None = None,
        **options: Unpack[GroupOptions],
    ) -> Group:
        """Creates a group of slash commands and adds it to the client. This is a shortcut for
        :class:`Group` and :meth:`add`.

        Parameters
        -----------
        name: :class:`str`
            The group's name.
        description: :class:`str`
            The group's description.
        cls: Callable[..., :class:`Group`] | :data:`None`
            The class of the group. Defaults to :attr:`CommandTree.group_cls` of the tree.
        **options: Unpack[GroupOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``, and ``aliases``.

        Raises
        -------
        ValueError
            Discord does not accept the name or description, or the name is already used.

        Returns
        --------
        :class:`Group`
            The created group. Commands can be added to it with :meth:`Group.command`.
        """
        group = _created(
            cls or self.commands.group_cls, Group, name, description, **options
        )
        self.add(group)
        return group

    @overload
    def context_menu(
        self,
        name: str | None = None,
        *,
        cls: None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], ContextMenu]: ...
    @overload
    def context_menu[M: ContextMenu](
        self,
        name: str | None = None,
        *,
        cls: Callable[..., M],
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], M]: ...
    def context_menu(
        self,
        name: str | None = None,
        *,
        cls: Callable[..., ContextMenu] | None = None,
        **options: Unpack[CommandOptions],
    ) -> Callable[[CommandCallback], ContextMenu]:
        """A decorator that adds a context menu command. This is a shortcut for
        :func:`context_menu` and :meth:`add`.

        Parameters
        -----------
        name: :class:`str` | :data:`None`
            The command's name. Defaults to the name of the callback.
        cls: Callable[..., :class:`ContextMenu`] | :data:`None`
            The class of the command. Defaults to :attr:`CommandTree.context_menu_cls` of the
            tree.
        **options: Unpack[CommandOptions]
            The other parameters of :class:`BaseCommand`, such as ``guilds``.

        Returns
        --------
        Callable[[CommandCallback], :class:`ContextMenu`]
            The decorator that creates the command.
        """
        create = context_menu(
            name, cls=cls or self.commands.context_menu_cls, **options
        )
        return added(create, self.add)

    async def sync_commands(
        self, *, guild: SnowflakeLike | None = None
    ) -> list[ApplicationCommand]:
        """|coro|

        Registers the application commands on Discord.

        This is never done automatically. It is only needed after adding or removing a command, or
        changing its name, description, options or settings. The client must be logged in, but it
        does not have to be connected.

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
        return await self.commands.sync(self.http, guild=guild)

    def component_listener(
        self, custom_id: str | re.Pattern[str]
    ) -> Callable[[CoroutineFunction], ComponentListener]:
        """A decorator that registers a listener for component interactions.
        The coroutine receives the interaction and the component that was used. The component
        parameter must be annotated with a component class, which determines the type of component
        the listener handles. It can be left out to handle every type.
        Placeholders in the template, such as ``ticket_id`` in ``"ticket:close:{ticket_id}"``, are
        passed to the parameters with the same name and converted to their annotated type.
        Only the first listener that matches an interaction is called. A warning is logged if
        another one that was added before matches the same custom IDs.

        Parameters
        -----------
        custom_id: :class:`str` | re.Pattern[:class:`str`]
            The template or regular expression the custom ID must match.

        Returns
        --------
        Callable[[CoroutineFunction], :class:`ComponentListener`]
            The decorator that registers the listener.
        """
        return added(component_listener(custom_id), self.add)

    def remove_component_listener(
        self, func: ComponentListener | Callable[..., Awaitable[Any]]
    ) -> None:
        """Removes a component listener. Nothing happens if it is not registered.

        Parameters
        -----------
        func: :class:`ComponentListener` | Callable[..., Awaitable[Any]]
            The listener or its coroutine.
        """
        self._component_listeners = [
            listener
            for listener in self._component_listeners
            if listener is not func and listener.callback is not func
        ]

    def modal_listener(
        self, custom_id: str | re.Pattern[str]
    ) -> Callable[[CoroutineFunction], ModalListener]:
        """A decorator that registers a listener for submitted modals.
        The coroutine receives the interaction. Its other parameters receive the placeholders of
        the template and the values of the fields with the same custom ID, which are converted to
        the annotated type. See :func:`modal_listener` for the supported annotations.
        Only the first listener that matches an interaction is called. A warning is logged if
        another one that was added before matches the same custom IDs.

        Parameters
        -----------
        custom_id: :class:`str` | re.Pattern[:class:`str`]
            The template or regular expression the custom ID must match.

        Returns
        --------
        Callable[[CoroutineFunction], :class:`ModalListener`]
            The decorator that registers the listener.
        """
        return added(modal_listener(custom_id), self.add)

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

        Logs in with the given token, without connecting to the gateway. The ``on_setup`` listeners
        are called afterwards, unless this was already done since the client was last closed.

        Parameters
        -----------
        token: :class:`str`
            The bot token.

        Raises
        -------
        HTTPException
            Logging in failed.
        ValueError
            The token has characters that cannot be sent.
        """
        options = {
            key: value for key, value in self._options.items() if value is not None
        }
        http_options = {
            key: value for key, value in self._http_options.items() if value is not None
        }
        gateway = GatewayClient(
            token,
            self.intents,
            cache=self._cache,
            http=Http(token, rate_limiter=self._rate_limiter, **http_options),
            **options,
        )
        await gateway.login()
        self._gateway = gateway
        self._owner_ids = None
        if not self._is_set_up:
            for handler in tuple(self._setup_handlers):
                await handler(self)
            self._is_set_up = True

    async def connect(self) -> None:
        """|coro|

        Connects to the gateway and dispatches events until the connection is closed.

        Raises
        -------
        RuntimeError
            The client is not logged in.
        """
        gateway = self.gateway
        self._check_prefix()
        await gateway.start()
        while True:
            item = await gateway.next_event()
            if item is None:
                break
            name, payload, _shard = item
            self.dispatch(name, payload)

    def _check_prefix(self) -> None:
        if self.prefix is None:
            if any(isinstance(item, PrefixCommand) for item in self.commands.walk()):
                log.warning(
                    "prefix commands were added, but the client does not have a prefix"
                )
        elif not self.intents & Intents.MESSAGE_CONTENT:
            log.warning(
                "commands will not work with a prefix, except in direct messages and messages that mention the bot: add Intents.MESSAGE_CONTENT to the intents of the client and enable it in the developer portal"
            )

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
        try:
            await self.login(token)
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

        Unloads every module, closes the connection to Discord and cancels the running listeners.
        Exceptions raised while a module is unloaded are logged.
        """
        # The connection is closed afterwards, because that can also end the event loop.
        for name in reversed(tuple(self._modules)):
            if name not in self._modules:
                continue
            try:
                await self.unload_module(name)
            except Exception:
                log.exception("the module %r could not be unloaded", name)
        self._is_set_up = False
        for connection in self.voice_connections:
            try:
                await connection.leave()
            except Exception:
                log.exception("a voice connection could not be closed")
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
        if event == "INTERACTION_CREATE" and isinstance(payload, Interaction):
            interaction_cls = self._types()[0]
            if not isinstance(payload, interaction_cls):
                payload = interaction_cls(payload)
        for future, matches in list(self._waiters.get(event, ())):
            if future.done():
                continue
            try:
                if matches is None or matches(payload):
                    future.set_result(payload)
            except Exception as error:
                future.set_exception(error)
        for handler in self._handlers.get(event, ()):
            self._spawn(self._run_handler(event, handler, payload), f"rcrd:{event}")
        if event == "INTERACTION_CREATE" and isinstance(payload, Interaction):
            self._dispatch_interaction(payload)
        elif event == "MESSAGE_CREATE" and isinstance(payload, Message):
            self._dispatch_message(payload)

    def _dispatch_interaction(self, interaction: Interaction) -> None:
        handler: Callable[[Interaction], Awaitable[Any]]
        if interaction.command_path:
            if not len(self.commands):
                return
            name = f"command:{' '.join(interaction.command_path)}"
            handler = self.commands.dispatch
        elif interaction.kind == InteractionType.MESSAGE_COMPONENT:
            if not self._component_listeners:
                return
            name, handler = f"component:{interaction.custom_id}", self._run_component
        elif interaction.kind == InteractionType.MODAL_SUBMIT:
            if not self._modal_listeners:
                return
            name, handler = f"modal:{interaction.custom_id}", self._run_modal
        else:
            return
        self._spawn(self._run_handler(name, handler, interaction), f"rcrd:{name}")

    async def _run_component(self, interaction: Interaction) -> None:
        data, custom_id = interaction.data, interaction.custom_id
        if data is None or custom_id is None:
            return
        for listener in tuple(self._component_listeners):
            values = listener.match(custom_id, data.component_type)
            if values is not None:
                return await listener.invoke(interaction, values)

    async def _run_modal(self, interaction: Interaction) -> None:
        custom_id = interaction.custom_id
        if custom_id is None:
            return
        for listener in tuple(self._modal_listeners):
            values = listener.match(custom_id)
            if values is not None:
                return await listener.invoke(interaction, values)

    def _dispatch_message(self, message: Message) -> None:
        prefix = self.prefix
        if prefix is None or message.author.bot or message.webhook_id is not None:
            return
        # Most messages are not commands, so a task is only created if it is needed.
        if callable(prefix) or _without_prefix(message.content, prefix) is not None:
            self._spawn(
                self._run_handler("prefix", self._run_text, message), "rcrd:prefix"
            )

    async def _run_text(self, message: Message) -> None:
        prefix = self.prefix
        if callable(prefix):
            result = prefix(message)
            if isinstance(result, Awaitable):
                result = await result
            prefix = cast("PrefixValue", result)
        if prefix is None:
            return
        text = _without_prefix(message.content, prefix)
        if text is None:
            return
        command, rest, group = self.commands._search_text(text, message.guild_id)
        if command is None:
            # Texts such as "!!!" are not an attempt to use a command. Without text commands, the
            # prefix is only used by the listeners of the bot.
            if re.match(r"\w", rest) and any(
                isinstance(item, (PrefixCommand, Duet)) for item in self.commands.walk()
            ):
                await handle_error(
                    self.get_context(message),
                    UnknownCommand(rest, group),
                    group,
                    self.commands,
                )
            return

        async def run(payload: Message) -> None:
            await command.invoke_text(self, payload, rest)

        await self._run_handler(f"prefix:{command.qualified_name}", run, message)

    def _spawn(self, coro: Coroutine[Any, Any, None], name: str) -> None:
        task = asyncio.create_task(coro, name=name)
        self._tasks.add(task)
        task.add_done_callback(self._tasks.discard)

    async def _run_handler(
        self, event: str, handler: Callable[[Any], Awaitable[Any]], payload: Any
    ) -> None:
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
