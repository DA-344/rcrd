import asyncio
import unittest

import rcrd


def response(remaining: int, reset_after: float) -> rcrd.RateLimitResponse:
    return rcrd.RateLimitResponse(
        200, limit=2, remaining=remaining, reset_after=reset_after, bucket="b"
    )


class RateLimiterTests(unittest.IsolatedAsyncioTestCase):
    def request(self, channel: int = 1) -> rcrd.RateLimitRequest:
        return rcrd.RateLimitRequest("post", f"/channels/{channel}/messages")

    async def test_waits_for_the_bucket(self) -> None:
        limiter = rcrd.MemoryRateLimiter()
        first = self.request()
        await limiter.acquire(first)
        limiter.update(first, response(1, 0.3))
        await limiter.acquire(self.request())
        with self.assertRaises(TimeoutError):
            await asyncio.wait_for(limiter.acquire(self.request()), 0.1)
        await asyncio.wait_for(limiter.acquire(self.request(2)), 0.1)

    async def test_max_wait(self) -> None:
        limiter = rcrd.MemoryRateLimiter(max_wait=1)
        first = self.request()
        await limiter.acquire(first)
        limiter.update(first, response(0, 30))
        with self.assertRaises(rcrd.RateLimitExceeded) as caught:
            await limiter.acquire(self.request())
        self.assertGreater(caught.exception.retry_after, 29)
        limiter.clear()
        await limiter.acquire(self.request())

    async def test_invalid_requests(self) -> None:
        limiter = rcrd.MemoryRateLimiter(invalid_limit=1)
        first = self.request()
        await limiter.acquire(first)
        limiter.update(first, rcrd.RateLimitResponse(403))
        with self.assertRaisesRegex(rcrd.RateLimitExceeded, "401, 403 or 429"):
            await limiter.acquire(self.request(2))

    def test_request(self) -> None:
        first, second = self.request(), self.request()
        self.assertNotEqual(first.id, second.id)
        self.assertEqual(first.method, "POST")
        self.assertEqual(first.route, "POST /channels/{major}/messages")
        self.assertEqual(first.major, "channels:1")

    def test_settings(self) -> None:
        limiter = rcrd.MemoryRateLimiter()
        self.assertEqual((limiter.global_limit, limiter.max_wait), (50, None))
        for settings in ({"global_limit": 0}, {"invalid_limit": 0}, {"max_wait": -1}):
            with self.subTest(settings), self.assertRaises(ValueError):
                rcrd.MemoryRateLimiter(**settings)

    def test_client(self) -> None:
        client = rcrd.Client(intents=0)
        self.assertIsInstance(client.rate_limiter, rcrd.MemoryRateLimiter)
        custom = rcrd.BaseRateLimiter()
        client = rcrd.Client(intents=0, rate_limiter=custom)
        self.assertIs(client.rate_limiter, custom)
        for limiter in (custom, rcrd.MemoryRateLimiter()):
            self.assertIsInstance(limiter, rcrd.RateLimiter)


if __name__ == "__main__":
    unittest.main()
