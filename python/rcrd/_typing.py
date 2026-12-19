"""Helpers used to read the annotations of callbacks."""

from __future__ import annotations

import types
import typing
from collections.abc import Awaitable, Callable
from typing import Any

type CoroutineFunction = Callable[..., Awaitable[Any]]
"""Any coroutine function."""


def resolve_alias(annotation: Any) -> Any:
    """Returns the type behind an alias that was created with the ``type`` statement.

    Parameters
    -----------
    annotation: Any
        The annotation to resolve.

    Returns
    --------
    Any
        The aliased type. Other annotations are returned unchanged.
    """
    while True:
        origin = typing.get_origin(annotation)
        if isinstance(annotation, typing.TypeAliasType):
            annotation = annotation.__value__
        elif isinstance(origin, typing.TypeAliasType):
            annotation = origin.__value__[typing.get_args(annotation)]
        else:
            return annotation


def union_members(annotation: Any) -> tuple[Any, ...]:
    """Returns the types in a union, including the ones in aliases.

    Parameters
    -----------
    annotation: Any
        The annotation to split.

    Returns
    --------
    tuple[Any, ...]
        The members of the union, or only the annotation if it is not one.
    """
    annotation = resolve_alias(annotation)
    if typing.get_origin(annotation) not in (typing.Union, types.UnionType):
        return (annotation,)
    return tuple(
        member for arg in typing.get_args(annotation) for member in union_members(arg)
    )
