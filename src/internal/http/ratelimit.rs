//! HTTP rate limiting (Topics > Rate Limits).
//!
//! Limits are never hard-coded: every response's `X-RateLimit-*` headers
//! update the bucket the request belonged to. Requests sharing a bucket are
//! serialized; when a bucket is exhausted later requests wait until its reset.
//! A global 429 blocks every request until `retry_after` has passed.
//!
//! Bucket identity: before Discord has told us a route's `X-RateLimit-Bucket`
//! hash, the route template is used. Once known, routes with the same hash and
//! the same top-level resource share one bucket.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reqwest::header::HeaderMap;
use tokio::time::Instant;

/// The state of a rate limit bucket.
#[derive(Debug, Default)]
pub(crate) struct BucketState {
    /// The number of requests left before the rate limit is reached.
    pub remaining: Option<u64>,
    /// When the rate limit resets.
    pub reset_at: Option<Instant>,
}

impl BucketState {
    /// Waits until the bucket allows another request.
    pub async fn wait(&mut self) {
        if let (Some(0), Some(reset_at)) = (self.remaining, self.reset_at) {
            if reset_at > Instant::now() {
                tokio::time::sleep_until(reset_at).await;
            }
            self.remaining = None;
            self.reset_at = None;
        }
    }

    /// Updates the bucket with the headers of a response.
    pub fn update(&mut self, headers: &RateLimitHeaders) {
        if let Some(remaining) = headers.remaining {
            self.remaining = Some(remaining);
        }
        if let Some(reset_after) = headers.reset_after {
            self.reset_at = Some(Instant::now() + reset_after);
        }
    }

    /// Blocks the bucket for the given time after a request was rate limited.
    pub fn block_for(&mut self, retry_after: Duration) {
        self.remaining = Some(0);
        self.reset_at = Some(Instant::now() + retry_after);
    }
}

/// A rate limit bucket, which can be shared by multiple routes.
#[derive(Debug, Default)]
pub(crate) struct Bucket {
    /// The state of the bucket.
    pub state: tokio::sync::Mutex<BucketState>,
}

/// The rate limit headers of a response.
#[derive(Debug, Default, Clone)]
pub(crate) struct RateLimitHeaders {
    /// The number of requests left before the rate limit is reached.
    pub remaining: Option<u64>,
    /// The time until the rate limit resets.
    pub reset_after: Option<Duration>,
    /// The ID of the bucket.
    pub bucket: Option<String>,
    /// Whether every request is rate limited.
    pub global: bool,
    /// The time to wait before trying again.
    pub retry_after: Option<Duration>,
}

impl RateLimitHeaders {
    /// Parses the value from its raw form.
    pub fn parse(headers: &HeaderMap) -> Self {
        let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let seconds = |name: &str| {
            get(name)
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(Duration::from_secs_f64)
        };
        Self {
            remaining: get("x-ratelimit-remaining").and_then(|v| v.parse().ok()),
            reset_after: seconds("x-ratelimit-reset-after"),
            bucket: get("x-ratelimit-bucket").map(str::to_owned),
            global: get("x-ratelimit-global").is_some_and(|v| v.eq_ignore_ascii_case("true")),
            retry_after: seconds("retry-after"),
        }
    }
}

/// The rate limiter of an HTTP client.
#[derive(Debug, Default)]
pub struct Ratelimiter {
    /// The known buckets.
    buckets: Mutex<HashMap<String, Arc<Bucket>>>,
    /// The ID of the bucket each route belongs to.
    hashes: Mutex<HashMap<String, String>>,
    /// When the global rate limit expires.
    global_until: Mutex<Option<Instant>>,
}

impl Ratelimiter {
    /// Returns the bucket of a route.
    pub(crate) fn bucket(&self, route: &str, major: &str) -> Arc<Bucket> {
        let key = match self.hashes.lock().unwrap().get(route) {
            Some(hash) => format!("{hash}:{major}"),
            None => format!("{route}:{major}"),
        };
        self.buckets.lock().unwrap().entry(key).or_default().clone()
    }

    /// Stores the bucket Discord returned for a route.
    pub(crate) fn record_hash(&self, route: &str, hash: &str) {
        let mut hashes = self.hashes.lock().unwrap();
        if hashes.get(route).map(String::as_str) != Some(hash) {
            hashes.insert(route.to_owned(), hash.to_owned());
        }
    }

    /// Waits until the global rate limit has expired.
    pub(crate) async fn wait_global(&self) {
        loop {
            let until = *self.global_until.lock().unwrap();
            match until {
                Some(until) if until > Instant::now() => tokio::time::sleep_until(until).await,
                _ => return,
            }
        }
    }

    /// Blocks every request for the given time.
    pub(crate) fn block_global(&self, retry_after: Duration) {
        let until = Instant::now() + retry_after;
        let mut global = self.global_until.lock().unwrap();
        if global.is_none_or(|current| current < until) {
            *global = Some(until);
        }
    }

    /// Removes every known bucket.
    pub fn clear(&self) {
        self.buckets.lock().unwrap().clear();
        self.hashes.lock().unwrap().clear();
        *self.global_until.lock().unwrap() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    /// Checks parses headers.
    #[test]
    fn parses_headers() {
        let mut headers = HeaderMap::new();
        headers.insert("X-RateLimit-Remaining", HeaderValue::from_static("0"));
        headers.insert("X-RateLimit-Reset-After", HeaderValue::from_static("64.57"));
        headers.insert("X-RateLimit-Bucket", HeaderValue::from_static("abcd1234"));
        headers.insert("X-RateLimit-Global", HeaderValue::from_static("true"));
        let parsed = RateLimitHeaders::parse(&headers);
        assert_eq!(parsed.remaining, Some(0));
        assert_eq!(parsed.reset_after, Some(Duration::from_secs_f64(64.57)));
        assert_eq!(parsed.bucket.as_deref(), Some("abcd1234"));
        assert!(parsed.global);
    }

    /// Checks shared hash shares bucket.
    #[test]
    fn shared_hash_shares_bucket() {
        let limiter = Ratelimiter::default();
        limiter.record_hash("GET /a", "h");
        limiter.record_hash("GET /b", "h");
        let a = limiter.bucket("GET /a", "channels:1");
        let b = limiter.bucket("GET /b", "channels:1");
        let c = limiter.bucket("GET /b", "channels:2");
        assert!(Arc::ptr_eq(&a, &b));
        assert!(!Arc::ptr_eq(&a, &c));
    }

    /// Checks exhausted bucket waits for reset.
    #[tokio::test(start_paused = true)]
    async fn exhausted_bucket_waits_for_reset() {
        let mut state = BucketState::default();
        state.block_for(Duration::from_secs(2));
        let start = Instant::now();
        state.wait().await;
        assert!(start.elapsed() >= Duration::from_secs(2));
        assert_eq!(state.remaining, None);
    }
}
