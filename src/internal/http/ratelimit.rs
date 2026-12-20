//! HTTP rate limiting (Topics > Rate Limits).
//!
//! [`RateLimiter`] is the protocol the HTTP client talks to: every request waits for
//! [`acquire`](RateLimiter::acquire) and reports its response to [`update`](RateLimiter::update).
//! [`InMemoryRateLimiter`] is the default implementation. It keeps its own copy of Discord's
//! counters, so that requests wait before they would be rejected:
//!
//! - The size of each bucket is learned from the `X-RateLimit-*` headers and shared by every
//!   channel, guild and webhook that uses the same route. Requests that are still being sent are
//!   counted as used, so a bucket never sends more than what is left of it.
//! - The global limit and the limit of invalid requests do not have any headers, so they are
//!   counted from the first request.

use std::collections::{HashMap, VecDeque};
use std::future::{Future, ready};
use std::hash::{BuildHasher, RandomState};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use reqwest::header::HeaderMap;
use tokio::sync::Notify;
use tokio::time::{Instant, sleep_until, timeout_at};

use super::route::{Method, bucket_key};
use crate::internal::error::{Error, Result};

/// The future returned by the methods of a [`RateLimiter`].
pub type RateLimitFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Describes a request to a [`RateLimiter`].
#[derive(Debug, Clone)]
pub struct RateLimitRequest {
    /// The number that identifies the request. Every retry has a new one.
    pub id: u64,
    /// The HTTP method.
    pub method: Method,
    /// The method and path with placeholders instead of IDs, such as
    /// ``POST /channels/{major}/messages``.
    pub route: String,
    /// The channel, guild, webhook or interaction in the path, such as ``channels:123``. Discord
    /// counts requests separately for each of them.
    pub major: String,
    /// Whether the request counts towards the global rate limit. Responses to interactions do not.
    pub is_global: bool,
}

impl RateLimitRequest {
    /// Describes a request to the given path.
    pub fn new(method: Method, path: &str, is_global: bool) -> Self {
        let (route, major) = bucket_key(&method, path);
        Self {
            id: next_id(),
            method,
            route,
            major,
            is_global,
        }
    }

    pub(crate) fn renew(&mut self) {
        self.id = next_id();
    }
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The rate limit information of a response.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RateLimitResponse {
    /// The HTTP status code.
    pub status: u16,
    /// The number of requests that can be made until the bucket resets.
    pub limit: Option<u32>,
    /// The number of requests that are left until the bucket resets.
    pub remaining: Option<u32>,
    /// The time until the bucket resets.
    pub reset_after: Option<Duration>,
    /// The identifier of the bucket. Routes with the same one share their limit.
    pub bucket: Option<String>,
    /// The time to wait before trying again, if the request was rate limited.
    pub retry_after: Option<Duration>,
    /// What was rate limited: ``user``, ``global`` or ``shared``.
    pub scope: Option<String>,
    /// Whether the global rate limit was exceeded.
    pub is_global: bool,
}

impl RateLimitResponse {
    /// Reads the headers of a response.
    pub fn from_headers(status: u16, headers: &HeaderMap) -> Self {
        let get = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
        let seconds = |name: &str| get(name).and_then(|v| v.parse().ok()).and_then(seconds);
        Self {
            status,
            limit: get("x-ratelimit-limit").and_then(|v| v.parse().ok()),
            remaining: get("x-ratelimit-remaining").and_then(|v| v.parse().ok()),
            reset_after: seconds("x-ratelimit-reset-after"),
            bucket: get("x-ratelimit-bucket").map(str::to_owned),
            retry_after: seconds("retry-after"),
            scope: get("x-ratelimit-scope").map(str::to_owned),
            is_global: get("x-ratelimit-global").is_some_and(|v| v.eq_ignore_ascii_case("true")),
        }
    }

    /// Whether the request was rejected because of a rate limit.
    pub fn is_rate_limited(&self) -> bool {
        self.status == 429
    }

    /// Whether Discord counts the request as invalid. IP addresses that make too many invalid
    /// requests are temporarily blocked.
    pub fn is_invalid(&self) -> bool {
        matches!(self.status, 401 | 403)
            || (self.status == 429 && self.scope.as_deref() != Some("shared"))
    }
}

pub(crate) fn seconds(value: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(value).ok()
}

/// The rate limiter protocol. Every method has a default that does nothing.
///
/// The HTTP client always waits for the time sent by Discord before it retries a request that was
/// rate limited, even if the rate limiter does not.
///
/// ```
/// use rcrd::internal::http::{Http, RateLimitFuture, RateLimitRequest, RateLimiter};
///
/// struct Delay;
///
/// impl RateLimiter for Delay {
///     fn acquire<'a>(
///         &'a self,
///         _request: &'a RateLimitRequest,
///     ) -> RateLimitFuture<'a, rcrd::internal::Result<()>> {
///         Box::pin(async {
///             tokio::time::sleep(std::time::Duration::from_millis(20)).await;
///             Ok(())
///         })
///     }
/// }
///
/// let http = Http::builder().rate_limiter(std::sync::Arc::new(Delay)).build();
/// ```
pub trait RateLimiter: std::any::Any + Send + Sync + 'static {
    /// Waits until a request can be sent. The request fails if this returns an error.
    fn acquire<'a>(&'a self, _request: &'a RateLimitRequest) -> RateLimitFuture<'a, Result<()>> {
        Box::pin(ready(Ok(())))
    }

    /// Called with the response of a request.
    fn update<'a>(
        &'a self,
        _request: &'a RateLimitRequest,
        _response: &'a RateLimitResponse,
    ) -> RateLimitFuture<'a, ()> {
        Box::pin(ready(()))
    }

    /// Called instead of [`update`](Self::update) if a request ends without a response, because
    /// the connection failed or the request was cancelled. This includes requests that are still
    /// waiting in [`acquire`](Self::acquire).
    fn release(&self, _request: &RateLimitRequest) {}
}

/// A rate limiter that never waits.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoRateLimiter;

impl RateLimiter for NoRateLimiter {}

/// The settings of [`InMemoryRateLimiter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimitConfig {
    /// The number of requests that can be sent per second, or [`None`] to not limit them. Discord
    /// allows 50 unless the bot has a higher limit.
    pub global_limit: Option<u32>,
    /// The number of invalid requests allowed in 10 minutes, or [`None`] to not limit them.
    /// Requests fail after it is reached. Discord blocks the IP address after 10,000.
    pub invalid_limit: Option<u32>,
    /// The longest time a request can wait before it is sent, or [`None`] to wait as long as
    /// needed. Requests that would have to wait longer fail.
    pub max_wait: Option<Duration>,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            global_limit: Some(50),
            invalid_limit: Some(9_500),
            max_wait: None,
        }
    }
}

// Slightly more than a second, as requests do not take exactly the same time to reach Discord.
const GLOBAL_WINDOW: Duration = Duration::from_millis(1_050);
const INVALID_WINDOW: Duration = Duration::from_secs(600);
const MIN_PRUNE: usize = 256;

#[derive(Debug, PartialEq)]
enum Next {
    Ready,
    Until(Instant),
    // The size of the bucket is not known until a request that was already sent is answered.
    Response,
}

#[derive(Debug, Default)]
struct Counters {
    limit: Option<u32>,
    remaining: u32,
    in_flight: u32,
    window: Duration,
    reset_at: Option<Instant>,
}

impl Counters {
    // The reset times calculated from the responses of one window are never exactly the same.
    const JITTER: Duration = Duration::from_millis(100);

    fn take(&mut self, now: Instant) -> Next {
        if self.reset_at.is_some_and(|reset| reset <= now) {
            self.reset_at = None;
            // Discord may count the requests that are not answered yet in the new window.
            self.remaining = self.limit.unwrap_or(0).saturating_sub(self.in_flight);
        }
        let ready = match (self.limit, self.reset_at) {
            (None, None) => self.in_flight == 0,
            _ => self.remaining > 0,
        };
        if ready {
            self.remaining = self.remaining.saturating_sub(1);
            self.in_flight += 1;
            return Next::Ready;
        }
        self.reset_at.map_or(Next::Response, Next::Until)
    }

    // Must be called after a request ends. Discord may have counted a request without a response,
    // and nothing else would reset the bucket.
    fn settle(&mut self, now: Instant) {
        if self.in_flight == 0 && self.reset_at.is_none() && self.limit.is_some() {
            self.reset_at = Some(now + self.window);
        }
    }

    fn update(&mut self, response: &RateLimitResponse, now: Instant) {
        if let (Some(remaining), Some(reset_after)) = (response.remaining, response.reset_after) {
            self.limit = Some(response.limit.unwrap_or(remaining + 1).max(1));
            if !response.is_rate_limited() {
                self.window = self.window.max(reset_after);
            }
            let reset = now + reset_after;
            let left = remaining.saturating_sub(self.in_flight);
            match self.reset_at {
                // Responses can arrive in a different order.
                Some(current) if current > now && reset <= current + Self::JITTER => {
                    self.remaining = self.remaining.min(left);
                    self.reset_at = Some(current.max(reset));
                }
                _ => {
                    self.remaining = left;
                    self.reset_at = Some(reset);
                }
            }
        }
        if let Some(retry_after) = response.retry_after
            && response.is_rate_limited()
            && !response.is_global
        {
            let until = now + retry_after;
            self.remaining = 0;
            self.reset_at = Some(self.reset_at.map_or(until, |reset| reset.max(until)));
        }
    }
}

#[derive(Debug, Default)]
struct Bucket {
    // Held by the request that is sent next, so that requests are sent in order and only one has
    // to be woken up.
    turn: tokio::sync::Mutex<()>,
    changed: Notify,
    counters: Mutex<Counters>,
}

impl Bucket {
    fn counters(&self) -> MutexGuard<'_, Counters> {
        self.counters.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Debug, Clone, Copy)]
enum Route {
    Unlimited,
    Limited {
        bucket: u64,
        limit: u32,
        window: Duration,
    },
}

#[derive(Debug, Default)]
struct State {
    hasher: RandomState,
    routes: HashMap<u64, Route>,
    buckets: HashMap<u64, Arc<Bucket>>,
    in_flight: HashMap<u64, Arc<Bucket>>,
    prune_at: usize,
    global: VecDeque<Instant>,
    blocked_until: Option<Instant>,
    invalid: u32,
    invalid_reset: Option<Instant>,
}

impl State {
    // Returns nothing if the route does not have a limit.
    fn bucket(&mut self, request: &RateLimitRequest) -> Option<Arc<Bucket>> {
        let route = self.hasher.hash_one(&request.route);
        let (key, limit, window) = match self.routes.get(&route) {
            Some(Route::Unlimited) => return None,
            Some(&Route::Limited {
                bucket,
                limit,
                window,
            }) => (bucket, Some(limit), window),
            None => (route, None, Duration::ZERO),
        };
        let key = self.hasher.hash_one((key, &request.major));
        if let Some(bucket) = self.buckets.get(&key) {
            return Some(bucket.clone());
        }
        self.prune();
        let bucket = Arc::new(Bucket {
            counters: Mutex::new(Counters {
                limit,
                remaining: limit.unwrap_or(0),
                window,
                ..Default::default()
            }),
            ..Default::default()
        });
        self.buckets.insert(key, bucket.clone());
        Some(bucket)
    }

    // Removes the buckets that would be created again in the same state.
    fn prune(&mut self) {
        if self.buckets.len() < self.prune_at.max(MIN_PRUNE) {
            return;
        }
        let now = Instant::now();
        self.buckets.retain(|_, bucket| {
            Arc::strong_count(bucket) > 1
                || bucket.counters().reset_at.is_some_and(|reset| reset > now)
        });
        self.prune_at = self.buckets.len() * 2;
    }

    fn learn(&mut self, request: &RateLimitRequest, response: &RateLimitResponse) {
        // Some routes have additional limits that only apply to certain requests.
        if response.is_rate_limited() {
            return;
        }
        let route = self.hasher.hash_one(&request.route);
        if let (Some(remaining), Some(reset_after)) = (response.remaining, response.reset_after) {
            let window = match self.routes.get(&route) {
                Some(Route::Limited { window, .. }) => reset_after.max(*window),
                _ => reset_after,
            };
            let bucket = match &response.bucket {
                Some(bucket) => self.hasher.hash_one(bucket),
                None => route,
            };
            let limit = response.limit.unwrap_or(remaining + 1).max(1);
            self.routes.insert(
                route,
                Route::Limited {
                    bucket,
                    limit,
                    window,
                },
            );
        } else if (200..300).contains(&response.status) {
            self.routes.entry(route).or_insert(Route::Unlimited);
        }
    }
}

/// The default rate limiter, which stores its counters in memory.
///
/// The limits belong to a bot, so it must not be shared by clients with different tokens.
#[derive(Debug, Default)]
pub struct InMemoryRateLimiter {
    config: RateLimitConfig,
    state: Mutex<State>,
    global_turn: tokio::sync::Mutex<()>,
}

impl InMemoryRateLimiter {
    /// Creates a rate limiter with the given settings.
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            config,
            ..Default::default()
        }
    }

    /// Returns the settings of the rate limiter.
    pub fn config(&self) -> RateLimitConfig {
        self.config
    }

    /// Returns the number of buckets that are stored.
    pub fn bucket_count(&self) -> usize {
        self.state().buckets.len()
    }

    /// Forgets every limit.
    pub fn clear(&self) {
        let mut state = self.state();
        let old = std::mem::take(&mut *state);
        for bucket in old.buckets.values() {
            bucket.changed.notify_one();
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn check_invalid(&self) -> Result<()> {
        let state = self.state();
        let now = Instant::now();
        match (self.config.invalid_limit, state.invalid_reset) {
            (Some(limit), Some(reset)) if state.invalid >= limit && reset > now => {
                Err(Error::TooManyInvalidRequests {
                    retry_after: (reset - now).as_secs_f64(),
                })
            }
            _ => Ok(()),
        }
    }

    async fn acquire_bucket(
        &self,
        request: &RateLimitRequest,
        deadline: Option<Instant>,
    ) -> Result<()> {
        loop {
            let Some(bucket) = self.state().bucket(request) else {
                return Ok(());
            };
            let _turn = bucket.turn.lock().await;
            loop {
                let next = {
                    let mut state = self.state();
                    // The route can have moved to another bucket while the request was waiting.
                    if !state
                        .bucket(request)
                        .is_some_and(|current| Arc::ptr_eq(&current, &bucket))
                    {
                        break;
                    }
                    let next = bucket.counters().take(Instant::now());
                    if next == Next::Ready {
                        state.in_flight.insert(request.id, bucket.clone());
                        return Ok(());
                    }
                    next
                };
                match next {
                    Next::Until(reset) => {
                        check_deadline(reset, deadline, false)?;
                        let _ = timeout_at(reset, bucket.changed.notified()).await;
                    }
                    _ => bucket.changed.notified().await,
                }
            }
        }
    }

    async fn acquire_global(&self, deadline: Option<Instant>) -> Result<()> {
        let _turn = self.global_turn.lock().await;
        loop {
            let at = {
                let mut state = self.state();
                let now = Instant::now();
                let mut at = state.blocked_until.unwrap_or(now);
                if let Some(limit) = self.config.global_limit {
                    let limit = limit.max(1) as usize;
                    if state.global.len() >= limit {
                        at = at.max(state.global[0] + GLOBAL_WINDOW);
                    }
                    if at <= now {
                        if state.global.len() >= limit {
                            state.global.pop_front();
                        }
                        state.global.push_back(now);
                    }
                }
                if at <= now {
                    return Ok(());
                }
                at
            };
            check_deadline(at, deadline, true)?;
            sleep_until(at).await;
        }
    }
}

fn check_deadline(at: Instant, deadline: Option<Instant>, global: bool) -> Result<()> {
    if deadline.is_some_and(|deadline| at > deadline) {
        return Err(Error::RateLimited {
            retry_after: (at - Instant::now()).as_secs_f64(),
            global,
        });
    }
    Ok(())
}

impl RateLimiter for InMemoryRateLimiter {
    fn acquire<'a>(&'a self, request: &'a RateLimitRequest) -> RateLimitFuture<'a, Result<()>> {
        Box::pin(async move {
            self.check_invalid()?;
            let deadline = self.config.max_wait.map(|wait| Instant::now() + wait);
            let acquire = async {
                self.acquire_bucket(request, deadline).await?;
                if request.is_global {
                    self.acquire_global(deadline).await?;
                }
                Ok(())
            };
            let Some(until) = deadline else {
                return acquire.await;
            };
            timeout_at(until, acquire).await.unwrap_or_else(|_| {
                // There are too many requests in front of this one.
                let reset = self
                    .state()
                    .bucket(request)
                    .and_then(|bucket| bucket.counters().reset_at);
                let wait = reset.map(|reset| reset.saturating_duration_since(Instant::now()));
                Err(Error::RateLimited {
                    retry_after: wait.unwrap_or(GLOBAL_WINDOW).as_secs_f64(),
                    global: false,
                })
            })
        })
    }

    fn update<'a>(
        &'a self,
        request: &'a RateLimitRequest,
        response: &'a RateLimitResponse,
    ) -> RateLimitFuture<'a, ()> {
        let now = Instant::now();
        let mut state = self.state();

        if response.is_invalid() {
            if state.invalid_reset.is_none_or(|reset| reset <= now) {
                state.invalid = 0;
                state.invalid_reset = Some(now + INVALID_WINDOW);
            }
            state.invalid = state.invalid.saturating_add(1);
        }
        if let Some(retry_after) = response.retry_after
            && response.is_global
        {
            let until = now + retry_after;
            state.blocked_until = state.blocked_until.max(Some(until));
        }

        let used = state.in_flight.remove(&request.id);
        state.learn(request, response);
        if let Some(used) = &used {
            used.counters().in_flight -= 1;
        }
        if let Some(bucket) = state.bucket(request) {
            bucket.counters().update(response, now);
            bucket.changed.notify_one();
        }
        if let Some(used) = used {
            used.counters().settle(now);
            used.changed.notify_one();
        }
        Box::pin(ready(()))
    }

    fn release(&self, request: &RateLimitRequest) {
        if let Some(bucket) = self.state().in_flight.remove(&request.id) {
            {
                let mut counters = bucket.counters();
                counters.in_flight -= 1;
                counters.settle(Instant::now());
            }
            bucket.changed.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::HeaderValue;

    fn request(path: &str) -> RateLimitRequest {
        RateLimitRequest::new(Method::POST, path, true)
    }

    fn limited(limit: u32, remaining: u32, reset_after: f64) -> RateLimitResponse {
        RateLimitResponse {
            status: 200,
            limit: Some(limit),
            remaining: Some(remaining),
            reset_after: seconds(reset_after),
            bucket: Some("bucket".into()),
            ..Default::default()
        }
    }

    fn rejected(retry_after: u64) -> RateLimitResponse {
        RateLimitResponse {
            status: 429,
            retry_after: Some(Duration::from_secs(retry_after)),
            ..Default::default()
        }
    }

    async fn is_ready(limiter: &InMemoryRateLimiter, request: &RateLimitRequest) -> bool {
        let ready = tokio::time::timeout(Duration::ZERO, limiter.acquire(request)).await;
        ready.is_ok()
    }

    // Counts requests like Discord does, with a fixed window for each bucket.
    struct Discord {
        limit: u32,
        window: Duration,
        buckets: Mutex<HashMap<String, (Instant, u32)>>,
        global: Mutex<VecDeque<Instant>>,
        rejected: AtomicU64,
    }

    impl Discord {
        fn new(limit: u32, window: Duration) -> Arc<Self> {
            Arc::new(Self {
                limit,
                window,
                buckets: Default::default(),
                global: Default::default(),
                rejected: Default::default(),
            })
        }

        async fn send(&self, limiter: &InMemoryRateLimiter, path: &str, latency: u64) {
            let request = request(path);
            limiter.acquire(&request).await.unwrap();
            tokio::time::sleep(Duration::from_millis(latency)).await;
            let now = Instant::now();
            let response = {
                let mut global = self.global.lock().unwrap();
                global.retain(|at| now - *at < Duration::from_secs(1));
                global.push_back(now);
                let mut buckets = self.buckets.lock().unwrap();
                let (reset, used) = buckets
                    .entry(request.major.clone())
                    .or_insert((now + self.window, 0));
                if *reset <= now {
                    (*reset, *used) = (now + self.window, 0);
                }
                *used += 1;
                if *used > self.limit || global.len() > 50 {
                    self.rejected.fetch_add(1, Ordering::Relaxed);
                }
                limited(
                    self.limit,
                    self.limit.saturating_sub(*used),
                    (*reset - now).as_secs_f64(),
                )
            };
            tokio::time::sleep(Duration::from_millis(latency)).await;
            limiter.update(&request, &response).await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn requests_are_never_rejected() {
        let limiter = Arc::new(InMemoryRateLimiter::default());
        let discord = Discord::new(5, Duration::from_secs(5));
        let start = Instant::now();
        let mut tasks = tokio::task::JoinSet::new();
        for index in 0..600u64 {
            let (limiter, discord) = (limiter.clone(), discord.clone());
            tasks.spawn(async move {
                let path = format!("/channels/{}/messages", index % 20);
                let latency = 20 + index * 37 % 60;
                discord.send(&limiter, &path, latency).await;
            });
        }
        while let Some(result) = tasks.join_next().await {
            result.unwrap();
        }
        assert_eq!(discord.rejected.load(Ordering::Relaxed), 0);
        // 30 requests per channel need 6 windows of 5 seconds, of which the last one is not waited.
        let elapsed = start.elapsed();
        assert!(
            (Duration::from_secs(25)..Duration::from_secs(28)).contains(&elapsed),
            "{elapsed:?}"
        );
        assert!(limiter.state().in_flight.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn learns_the_limit_from_the_first_response() {
        let limiter = InMemoryRateLimiter::default();
        let first = request("/channels/1/messages");
        limiter.acquire(&first).await.unwrap();
        assert!(!is_ready(&limiter, &request("/channels/1/messages")).await);
        limiter.update(&first, &limited(3, 2, 5.0)).await;

        for expected in [true, true, false] {
            assert_eq!(
                is_ready(&limiter, &request("/channels/1/messages")).await,
                expected
            );
        }
        // The limit is already known for another channel.
        for expected in [true, true, true, false] {
            assert_eq!(
                is_ready(&limiter, &request("/channels/2/messages")).await,
                expected
            );
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
        assert!(is_ready(&limiter, &request("/channels/1/messages")).await);
    }

    #[tokio::test(start_paused = true)]
    async fn routes_with_the_same_bucket_share_their_limit() {
        let limiter = InMemoryRateLimiter::default();
        for path in ["/channels/1/messages", "/channels/1/pins"] {
            let request = request(path);
            limiter.acquire(&request).await.unwrap();
            limiter.update(&request, &limited(2, 1, 5.0)).await;
        }
        assert!(is_ready(&limiter, &request("/channels/1/messages")).await);
        assert!(!is_ready(&limiter, &request("/channels/1/pins")).await);
    }

    #[tokio::test(start_paused = true)]
    async fn released_requests_do_not_block_others() {
        let limiter = Arc::new(InMemoryRateLimiter::default());
        let first = request("/channels/1/messages");
        limiter.acquire(&first).await.unwrap();
        let waiting = tokio::spawn({
            let limiter = limiter.clone();
            async move {
                let second = request("/channels/1/messages");
                limiter.acquire(&second).await.unwrap();
                limiter.update(&second, &limited(1, 0, 2.0)).await;
            }
        });
        tokio::task::yield_now().await;
        limiter.release(&first);
        limiter.release(&first);
        waiting.await.unwrap();

        // Every request of a window can be lost.
        tokio::time::sleep(Duration::from_secs(2)).await;
        let lost = request("/channels/1/messages");
        limiter.acquire(&lost).await.unwrap();
        limiter.release(&lost);
        let start = Instant::now();
        limiter
            .acquire(&request("/channels/1/messages"))
            .await
            .unwrap();
        assert!(start.elapsed() >= Duration::from_secs(2));
    }

    #[tokio::test(start_paused = true)]
    async fn routes_without_a_limit_do_not_wait() {
        let limiter = InMemoryRateLimiter::default();
        let first = request("/interactions/1/a/callback");
        limiter.acquire(&first).await.unwrap();
        let response = RateLimitResponse {
            status: 204,
            ..Default::default()
        };
        limiter.update(&first, &response).await;
        for id in 0..1000 {
            let mut request = request(&format!("/interactions/{id}/a/callback"));
            request.is_global = false;
            assert!(is_ready(&limiter, &request).await);
        }
        assert_eq!(limiter.bucket_count(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn waits_after_a_rejected_request() {
        let limiter = InMemoryRateLimiter::default();
        let first = request("/channels/1/messages");
        limiter.acquire(&first).await.unwrap();
        limiter.update(&first, &rejected(7)).await;
        let start = Instant::now();
        limiter
            .acquire(&request("/channels/1/messages"))
            .await
            .unwrap();
        assert!(start.elapsed() >= Duration::from_secs(7));

        let mut response = rejected(3);
        response.is_global = true;
        let second = request("/channels/2/messages");
        limiter.acquire(&second).await.unwrap();
        limiter.update(&second, &response).await;
        let start = Instant::now();
        limiter.acquire(&request("/guilds/5/roles")).await.unwrap();
        assert!(start.elapsed() >= Duration::from_secs(3));
    }

    #[tokio::test(start_paused = true)]
    async fn fails_instead_of_waiting_for_too_long() {
        let limiter = InMemoryRateLimiter::new(RateLimitConfig {
            max_wait: Some(Duration::from_secs(5)),
            ..Default::default()
        });
        let first = request("/channels/1/messages");
        limiter.acquire(&first).await.unwrap();
        limiter.update(&first, &rejected(60)).await;
        let start = Instant::now();
        let error = limiter.acquire(&request("/channels/1/messages")).await;
        assert!(matches!(
            error,
            Err(Error::RateLimited { retry_after, global: false }) if retry_after > 59.0
        ));
        assert_eq!(start.elapsed(), Duration::ZERO);
    }

    #[tokio::test(start_paused = true)]
    async fn stops_after_too_many_invalid_requests() {
        let limiter = InMemoryRateLimiter::new(RateLimitConfig {
            invalid_limit: Some(2),
            ..Default::default()
        });
        for status in [404, 403, 401] {
            let request = request("/guilds/1/roles");
            limiter.acquire(&request).await.unwrap();
            let response = RateLimitResponse {
                status,
                ..Default::default()
            };
            limiter.update(&request, &response).await;
        }
        let error = limiter.acquire(&request("/guilds/1/roles")).await;
        assert!(matches!(error, Err(Error::TooManyInvalidRequests { .. })));
        tokio::time::sleep(INVALID_WINDOW).await;
        limiter.acquire(&request("/guilds/1/roles")).await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn unused_buckets_are_removed() {
        let limiter = InMemoryRateLimiter::new(RateLimitConfig {
            global_limit: None,
            ..Default::default()
        });
        for channel in 0..20_000 {
            let request = request(&format!("/channels/{channel}/messages"));
            limiter.acquire(&request).await.unwrap();
            limiter.update(&request, &limited(5, 4, 1.0)).await;
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let count = limiter.bucket_count();
        assert!(count <= MIN_PRUNE, "{count}");
    }

    #[test]
    fn parses_headers() {
        let mut headers = HeaderMap::new();
        for (name, value) in [
            ("X-RateLimit-Limit", "5"),
            ("X-RateLimit-Remaining", "0"),
            ("X-RateLimit-Reset-After", "64.57"),
            ("X-RateLimit-Bucket", "abcd1234"),
            ("X-RateLimit-Scope", "shared"),
            ("X-RateLimit-Global", "true"),
            ("Retry-After", "65"),
        ] {
            headers.insert(name, HeaderValue::from_static(value));
        }
        let response = RateLimitResponse::from_headers(429, &headers);
        assert_eq!(
            response,
            RateLimitResponse {
                status: 429,
                limit: Some(5),
                remaining: Some(0),
                reset_after: Some(Duration::from_secs_f64(64.57)),
                bucket: Some("abcd1234".into()),
                retry_after: Some(Duration::from_secs(65)),
                scope: Some("shared".into()),
                is_global: true,
            }
        );
        assert!(!response.is_invalid());
    }
}
