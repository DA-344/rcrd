"""Helpers used to read the annotations of callbacks."""

from __future__ import annotations

import copy
import inspect
import sys
import types
import typing
from collections.abc import Awaitable, Callable
from typing import TYPE_CHECKING, Any, ClassVar, Self

from typing_extensions import TypeVar

if TYPE_CHECKING:
    from ._rcrd import Interaction
    from .cache import Cache
    from .client import Client
    from .commands.context import Context
    from .commands.tree import CommandTree


type CoroutineFunction = Callable[..., Awaitable[Any]]

# The classes that use these have to subclass Generic, since type parameters only have defaults
# since 3.13.
InteractionT = TypeVar(
    "InteractionT", bound="Interaction", default="Interaction", covariant=True
)
ContextT = TypeVar("ContextT", bound="Context[Any]", default="Context", covariant=True)
TreeT = TypeVar(
    "TreeT", bound="CommandTree[Any]", default="CommandTree", covariant=True
)
# The default is not Cache, whose methods can return an awaitable that has to be awaited.
CacheT = TypeVar("CacheT", bound="Cache", default=Any, covariant=True)
ClientT = TypeVar(
    "ClientT",
    bound="Client[Any, Any, Any, Any]",
    default="Client[Any, Any, Any, Any]",
    covariant=True,
)


def resolve_alias(annotation: Any) -> Any:
    while True:
        origin = typing.get_origin(annotation)
        if isinstance(annotation, typing.TypeAliasType):
            annotation = annotation.__value__
        elif isinstance(origin, typing.TypeAliasType):
            annotation = origin.__value__[typing.get_args(annotation)]
        else:
            return annotation


def union_members(annotation: Any) -> tuple[Any, ...]:
    annotation = resolve_alias(annotation)
    if typing.get_origin(annotation) not in (typing.Union, types.UnionType):
        return (annotation,)
    return tuple(
        member for arg in typing.get_args(annotation) for member in union_members(arg)
    )


def check_callback(callback: Any) -> str:
    name = getattr(callback, "__name__", repr(callback))
    if not inspect.iscoroutinefunction(callback):
        raise TypeError(f"{name} must be an async function")
    return name


def needs_self(callback: Any) -> bool:
    if not inspect.isfunction(callback):
        return False
    scope = callback.__qualname__.rpartition(".")[0]
    if not scope or scope.endswith("<locals>"):
        return False
    return next(iter(inspect.signature(callback).parameters), None) == "self"


def callback_signature(callback: Any) -> inspect.Signature:
    signature = inspect.signature(callback)
    if not needs_self(callback):
        return signature
    return signature.replace(parameters=tuple(signature.parameters.values())[1:])


async def maybe_await(value: Any) -> Any:
    return await value if isinstance(value, Awaitable) else value


def bind_callback(callback: Any, instance: Any) -> Any:
    return callback.__get__(instance) if needs_self(callback) else callback


class Bindable:
    _callbacks: ClassVar[tuple[str, ...]] = ("callback", "_error_handler")

    def _bind(self, instance: Any, bound: dict[int, Any]) -> Self:
        result = copy.copy(self)
        for name in self._callbacks:
            if name in vars(result):
                setattr(result, name, bind_callback(getattr(result, name), instance))
        bound[id(self)] = result
        return result


def class_templates(cls: type) -> dict[str, Bindable]:
    templates: dict[str, Bindable] = {}
    for base in reversed(cls.__mro__):
        for name, value in vars(base).items():
            # An attribute replaces the object with the same name in a base class.
            templates.pop(name, None)
            if isinstance(value, Bindable):
                templates[name] = value
    return templates


def callback_parameters(callback: Any) -> list[tuple[inspect.Parameter, Any]]:
    parameters = list(callback_signature(callback).parameters.values())
    if not parameters or parameters[0].kind not in (
        inspect.Parameter.POSITIONAL_ONLY,
        inspect.Parameter.POSITIONAL_OR_KEYWORD,
    ):
        raise TypeError(
            f"{callback.__name__} must accept the interaction as its first parameter"
        )
    # Only the options are evaluated, so the interaction can be imported for type checking only.
    function = inspect.unwrap(getattr(callback, "__func__", callback))
    annotations = {
        name: value
        for name, value in function.__annotations__.items()
        if name in {p.name for p in parameters[1:]}
    }
    holder = type("Options", (), {"__annotations__": annotations})
    hints = typing.get_type_hints(
        holder, globalns=function.__globals__, localns={}, include_extras=True
    )
    return [
        (parameter, hints.get(parameter.name, inspect.Parameter.empty))
        for parameter in parameters[1:]
    ]


def generic_arguments(cls: type, origin: type) -> tuple[Any, ...] | None:
    for base in getattr(cls, "__orig_bases__", ()):
        base_origin = typing.get_origin(base)
        if isinstance(base_origin, type) and issubclass(base_origin, origin):
            return typing.get_args(base)
    return None


def resolve_class(value: Any, module: str, expected: type) -> type | None:
    # Type variables are left to the subclasses of generic subclasses.
    if isinstance(value, typing.TypeVar):
        return None
    if isinstance(value, typing.ForwardRef):
        value = value.__forward_arg__
    if isinstance(value, str):
        namespace = vars(sys.modules[module]) if module in sys.modules else {}
        value = eval(value, namespace)
    value = typing.get_origin(value) or value
    if not (isinstance(value, type) and issubclass(value, expected)):
        raise TypeError(f"{value!r} is not a subclass of {expected.__name__}")
    return value


def added[T](
    create: Callable[[CoroutineFunction], T], add: Callable[[T], Any]
) -> Callable[[CoroutineFunction], T]:

    def decorator(callback: CoroutineFunction) -> T:
        created = create(callback)
        add(created)
        return created

    return decorator
