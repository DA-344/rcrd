"""The rate limiter used by the client.

Every request waits for the rate limiter before it is sent. The default one is
:class:`MemoryRateLimiter`, which prevents requests that Discord would reject. Another one can be
used by passing an object that implements :class:`RateLimiter` to :class:`Client`.

The methods of a rate limiter can either return a value or an awaitable. They are called in the
event loop, so methods that are not coroutines should not block. Methods that are missing do
nothing.

Exceptions raised by ``acquire`` are raised by the method that makes the request, which is not sent.
Exceptions raised by the other methods are reported to :func:`sys.unraisablehook`.
"""

from __future__ import annotations

from collections.abc import Awaitable
from typing import TYPE_CHECKING, Any, Protocol, runtime_checkable

if TYPE_CHECKING:
    from ._rcrd import RateLimitRequest, RateLimitResponse

__all__ = ("BaseRateLimiter", "RateLimiter")


@runtime_checkable
class RateLimiter(Protocol):
    """A protocol for rate limiters.

    Custom rate limiters can subclass :class:`BaseRateLimiter` to only implement some of the
    methods.

    A request that is still rate limited is always sent again after the time requested by Discord,
    even if the rate limiter does not wait for it.
    """

    def acquire(self, request: RateLimitRequest) -> Awaitable[None] | None:
        """Waits until a request can be sent. This is called again for every retry.

        Parameters
        -----------
        request: :class:`RateLimitRequest`
            The request.
        """
        ...

    def update(
        self, request: RateLimitRequest, response: RateLimitResponse
    ) -> Awaitable[None] | None:
        """Called with the response of a request.

        Parameters
        -----------
        request: :class:`RateLimitRequest`
            The request.
        response: :class:`RateLimitResponse`
            The rate limit information of the response.
        """
        ...

    def release(self, request: RateLimitRequest) -> Awaitable[None] | None:
        """Called instead of :meth:`update` if a request ends without a response, because the
        connection failed or the request was cancelled. This includes requests that are still
        waiting in :meth:`acquire`.

        Parameters
        -----------
        request: :class:`RateLimitRequest`
            The request.
        """
        ...


class BaseRateLimiter:
    """A rate limiter that never waits. Subclasses can override the methods they need, which can
    also be coroutine functions. See :class:`RateLimiter` for a description of the methods.
    """

    def acquire(self, request: RateLimitRequest) -> Any:
        """Waits until a request can be sent."""

    def update(self, request: RateLimitRequest, response: RateLimitResponse) -> Any:
        """Called with the response of a request."""

    def release(self, request: RateLimitRequest) -> Any:
        """Called if a request ends without a response."""
