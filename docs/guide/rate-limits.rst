Rate limits
===========

.. currentmodule:: rcrd

Discord limits how many requests a bot can make. The client counts its requests and makes them wait
*before* Discord would reject them, so you do not have to handle rate limits yourself.

The default :class:`MemoryRateLimiter` prevents three limits:

- **Routes**: each type of request has its own limit, often for each channel or guild. The client
  learns it from the first response. Until then, similar requests are sent one by one.
- **Global**: 50 requests per second. Responses to interactions do not count.
- **Invalid requests**: Discord blocks the IP address after 10,000 requests that fail with the status
  401, 403 or 429 in 10 minutes. The client raises :exc:`RateLimitExceeded` shortly before that.

Requests can still be rate limited sometimes, for example if another program uses the same token. They
are sent again after the time requested by Discord. :doc:`requests` explains what happens after other
errors.

Settings
--------

.. code-block:: python3

    client = rcrd.Client(
        intents=...,
        rate_limiter=rcrd.MemoryRateLimiter(global_limit=100, max_wait=10),
    )

``max_wait`` is the longest time a request can wait, in seconds. :exc:`RateLimitExceeded` is raised if it
would have to wait for longer.

Using your own
--------------

Pass an object that implements :class:`RateLimiter` to the client, for example to share the limits
between several processes. Its methods can be coroutine functions. :class:`BaseRateLimiter` has every
method, so you only have to override the ones you need.

A rate limiter can also add something to the built-in one. All three methods must be forwarded to it,
as it counts the requests that were not answered yet:

.. code-block:: python3

    class LoggedRateLimiter:
        def __init__(self) -> None:
            self.limiter = rcrd.MemoryRateLimiter()

        async def acquire(self, request: rcrd.RateLimitRequest) -> None:
            start = time.monotonic()
            await self.limiter.acquire(request)
            if (waited := time.monotonic() - start) > 1:
                log.info("%s waited for %.1f seconds", request.route, waited)

        def update(
            self, request: rcrd.RateLimitRequest, response: rcrd.RateLimitResponse
        ) -> None:
            self.limiter.update(request, response)

        def release(self, request: rcrd.RateLimitRequest) -> None:
            self.limiter.release(request)

Exceptions raised by ``acquire`` are raised by the method that makes the request, which is not sent.
