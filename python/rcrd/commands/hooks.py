"""Checks, and hooks that are called before and after commands."""

from __future__ import annotations

from collections.abc import Awaitable, Callable, Mapping
from dataclasses import dataclass
from typing import TYPE_CHECKING, Any, Literal

from .._typing import Bindable, CoroutineFunction, check_callback, maybe_await
from .errors import CheckFailed, UsageError

if TYPE_CHECKING:
    from .._rcrd import Interaction
    from .context import Context
    from .core import CommandNode
    from .tree import CommandTree

__all__ = (
    "Hook",
    "after_invoke",
    "before_invoke",
    "check",
    "error_handler",
)

type HookCallback = Callable[..., Any]


@dataclass(eq=False)
class Hook(Bindable):
    """Represents a function created with :func:`check`, :func:`before_invoke`,
    :func:`after_invoke` or :func:`error_handler`.

    It applies to every command of the client or :class:`Bundle` it is added to.
    """

    kind: Literal["check", "before", "after", "error"]
    """When the function is called."""
    callback: HookCallback
    """The function that is called."""

    def __post_init__(self) -> None:
        if not callable(self.callback):
            raise TypeError(f"{self.callback!r} is not a function")

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        """Calls the callback, so that the decorated function can still be used."""
        return self.callback(*args, **kwargs)


def check(func: HookCallback) -> Hook:
    """A decorator that creates a check, which decides whether a command can be used.

    The function or coroutine function receives the :class:`Context`. The command is only called
    if it returns a true value, otherwise :exc:`CheckFailed` is raised. It can raise
    :exc:`UsageError` to describe the reason.

    Checks are also called before values are suggested for an option, each time the user types. No
    values are suggested if they do not pass. A check that counts how often a command is used can
    look at the ``kind`` of :attr:`Context.interaction`.

    The check applies to every command of a client if it is added with :meth:`Client.add`, and to
    every command of a :class:`Bundle` if it is defined inside one.

    Parameters
    -----------
    func: HookCallback
        The function that receives the context.

    Returns
    --------
    :class:`Hook`
        The created check.
    """
    return Hook("check", func)


def before_invoke(func: HookCallback) -> Hook:
    """A decorator that creates a hook that is called before commands, after their checks.

    The function or coroutine function receives the :class:`Context`. The command is not called
    if it raises an exception. See :func:`check` for which commands it applies to.

    Parameters
    -----------
    func: HookCallback
        The function that receives the context.

    Returns
    --------
    :class:`Hook`
        The created hook.
    """
    return Hook("before", func)


def after_invoke(func: HookCallback) -> Hook:
    """A decorator that creates a hook that is called after commands.

    The function or coroutine function receives the :class:`Context`. It is also called if the
    command or a hook before it failed, in which case :attr:`Context.error` is set, but not if a
    check failed. See :func:`check` for which commands it applies to.

    Parameters
    -----------
    func: HookCallback
        The function that receives the context.

    Returns
    --------
    :class:`Hook`
        The created hook.
    """
    return Hook("after", func)


def error_handler(func: CoroutineFunction) -> Hook:
    """A decorator that creates an error handler for the commands of a :class:`Bundle`.

    The coroutine receives the exception as its second parameter. The first one is the same object
    the callback of the command receives: a :class:`Context` for duets and prefix commands, and an
    :class:`Interaction` for other commands.

    Only the first handler that exists is called: the one of the command, of its closest group
    that has one, of its bundle, or of the client. The exception is raised if there is none. The
    handler can raise the exceptions it does not handle.

    Parameters
    -----------
    func: CoroutineFunction
        The coroutine that handles the exceptions.

    Raises
    -------
    TypeError
        The function is not a coroutine.

    Returns
    --------
    :class:`Hook`
        The created error handler.
    """
    check_callback(func)
    return Hook("error", func)


class HookHolder:
    """The base class of objects that have checks and hooks."""

    _hooks: list[Hook]

    def check[F: HookCallback](self, func: F) -> F:
        """A decorator that registers a check. See :func:`rcrd.check`.

        Parameters
        -----------
        func: F
            The function to register.

        Returns
        --------
        F
            The function that was registered.
        """
        self._hooks.append(Hook("check", func))
        return func

    def before_invoke[F: HookCallback](self, func: F) -> F:
        """A decorator that registers a hook that is called before commands. See
        :func:`rcrd.before_invoke`.

        Parameters
        -----------
        func: F
            The function to register.

        Returns
        --------
        F
            The function that was registered.
        """
        self._hooks.append(Hook("before", func))
        return func

    def after_invoke[F: HookCallback](self, func: F) -> F:
        """A decorator that registers a hook that is called after commands. See
        :func:`rcrd.after_invoke`.

        Parameters
        -----------
        func: F
            The function to register.

        Returns
        --------
        F
            The function that was registered.
        """
        self._hooks.append(Hook("after", func))
        return func


def _command_hooks(command: CommandNode, tree: CommandTree | None) -> list[Hook]:
    return [
        *(tree._hooks if tree is not None else ()),
        *(command.bundle._hooks if command.bundle is not None else ()),
        *(hook for node in reversed(command.parents) for hook in node._hooks),
        *command._hooks,
    ]


async def _run_checks(hooks: list[Hook], context: Context) -> None:
    for hook in hooks:
        if hook.kind == "check" and not await maybe_await(hook.callback(context)):
            raise CheckFailed("You cannot use this command.")


async def passes_checks(context: Context, tree: CommandTree | None) -> bool:
    try:
        await _run_checks(_command_hooks(context.command, tree), context)
    except UsageError:
        return False
    return True


async def run_command(
    context: Context,
    tree: CommandTree | None,
    arguments: Callable[[], Mapping[str, Any] | Awaitable[Mapping[str, Any]]],
    call: Callable[[Mapping[str, Any]], Awaitable[Any]],
) -> None:
    hooks = _command_hooks(context.command, tree)
    await _run_checks(hooks, context)
    context.arguments = await maybe_await(arguments())
    try:
        for hook in hooks:
            if hook.kind == "before":
                await maybe_await(hook.callback(context))
        await call(context.arguments)
    except Exception as error:
        context.error = error
        raise
    finally:
        for hook in reversed(hooks):
            if hook.kind == "after":
                await maybe_await(hook.callback(context))


async def handle_error(
    target: Context | Interaction | None,
    error: Exception,
    command: CommandNode | None,
    tree: CommandTree | None,
) -> None:
    nodes = () if command is None else (command, *command.parents)
    handlers = [node._error_handler for node in nodes]
    bundle = None if command is None else command.bundle
    for hooks in (
        bundle._hooks if bundle is not None else (),
        tree._hooks if tree is not None else (),
    ):
        # The last one replaces the others, like the ones registered with a decorator.
        handlers += [hook.callback for hook in reversed(hooks) if hook.kind == "error"]
    if tree is not None:
        handlers.append(tree._error_handler)
    handler = next((handler for handler in handlers if handler is not None), None)
    if handler is not None:
        await handler(target, error)
    elif tree is not None:
        await tree.on_error(target, error)
    else:
        raise error
