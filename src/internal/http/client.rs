//! The REST client.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bon::bon;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use serde::de::DeserializeOwned;

use super::ratelimit::{RateLimitHeaders, Ratelimiter};
use super::route::{Body, FileField, Request};
use crate::internal::error::{ApiError, Error, Result};
use crate::internal::models::emoji::percent_encode;
use crate::internal::models::{Attach, Snowflake};
use crate::internal::{API_VERSION, LIBRARY_NAME, LIBRARY_VERSION};

/// The HTTP client used to make requests to Discord. Rate limits are handled automatically.
///
/// Clones share the same connections and rate limits. Objects fetched with the client keep a
/// clone, so that their methods can make requests.
#[derive(Debug, Clone)]
pub struct Http(
    Arc<HttpInner>,
    #[cfg(feature = "gateway")] Option<std::sync::Weak<crate::internal::client::ClientInner>>,
);

impl std::ops::Deref for Http {
    /// The type of the inner value.
    type Target = HttpInner;

    /// Returns a reference to the inner value.
    fn deref(&self) -> &HttpInner {
        &self.0
    }
}

/// The state shared by every clone of an HTTP client.
#[doc(hidden)]
#[derive(Debug)]
pub struct HttpInner {
    /// The client that performs the requests.
    client: reqwest::Client,
    /// The authorization header, if the client has a token.
    token: Option<HeaderValue>,
    /// The base URL of requests.
    base_url: String,
    /// The rate limiter.
    ratelimiter: Ratelimiter,
    /// The number of times a request is tried again after a rate limit or server error.
    max_retries: u32,
    /// The timeout of a request.
    timeout: Duration,
    /// The ID of the application, once it is known.
    application_id: OnceLock<Snowflake>,
    /// The cache that stores component data.
    #[cfg(feature = "gateway")]
    cache: std::sync::RwLock<Option<std::sync::Weak<dyn crate::internal::cache::Cache>>>,
}

#[bon]
impl Http {
    /// ```no_run
    /// # use rcrd::internal::http::Http;
    /// let http = Http::builder().token("MTk4...".into()).build();
    /// ```
    #[builder]
    pub fn new(
        /// The bot token. The ``Bot`` prefix is added if it is missing.
        token: Option<String>,
        /// The version of the API.
        #[builder(default = API_VERSION)]
        api_version: u8,
        /// Per-request timeout.
        #[builder(default = Duration::from_secs(30))]
        timeout: Duration,
        /// How many times a request is retried after a 429 or a 5xx.
        #[builder(default = 3)]
        max_retries: u32,
        /// The ID of the application. It is fetched when needed if it is not set.
        application_id: Option<Snowflake>,
        /// The base URL of requests, for example to use a proxy.
        base_url: Option<String>,
    ) -> Self {
        let application = OnceLock::new();
        if let Some(id) = application_id {
            let _ = application.set(id);
        }
        let inner = Arc::new(HttpInner {
            client: reqwest::Client::new(),
            token: token.as_deref().map(normalize_token),
            base_url: base_url
                .unwrap_or_else(|| format!("https://discord.com/api/v{api_version}"))
                .trim_end_matches('/')
                .to_owned(),
            ratelimiter: Ratelimiter::default(),
            max_retries,
            timeout,
            application_id: application,
            #[cfg(feature = "gateway")]
            cache: Default::default(),
        });
        Self(
            inner,
            #[cfg(feature = "gateway")]
            None,
        )
    }
}

impl Http {
    /// Creates a client without a token. Only requests that do not require authentication will
    /// work.
    pub fn without_token() -> Self {
        Self::builder().build()
    }

    /// Whether the client has a token.
    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    /// Returns the rate limiter.
    pub fn ratelimiter(&self) -> &Ratelimiter {
        &self.ratelimiter
    }

    /// Returns the base URL of requests.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Returns the ID of the application. It is fetched the first time it is needed.
    pub async fn application_id(&self) -> Result<Snowflake> {
        if let Some(id) = self.application_id.get() {
            return Ok(*id);
        }
        /// The part of the application object that is needed.
        #[derive(serde::Deserialize)]
        struct App {
            /// The object's ID.
            id: Snowflake,
        }
        impl crate::internal::models::Attach for App {
            /// Attaches the HTTP client to the value and everything inside it.
            fn attach(&mut self, _http: &Http) {}
        }
        let app: App = self.request(Request::get("/applications/@me")).await?;
        Ok(*self.application_id.get_or_init(|| app.id))
    }

    /// Sets the ID of the application, if it is not known yet.
    pub fn set_application_id(&self, id: Snowflake) {
        let _ = self.application_id.set(id);
    }

    /// Links the HTTP client to the gateway client that owns it.
    #[cfg(feature = "gateway")]
    pub(crate) fn with_gateway(
        mut self,
        client: std::sync::Weak<crate::internal::client::ClientInner>,
    ) -> Self {
        self.1 = Some(client);
        self
    }

    /// Returns the gateway client that owns the HTTP client.
    #[cfg(feature = "gateway")]
    pub(crate) fn gateway(&self) -> Result<crate::internal::DiscordClient> {
        let inner = self
            .1
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(|| {
                Error::Other(
                    "this object needs an attached Discord client to use the gateway".into(),
                )
            })?;
        Ok(crate::internal::DiscordClient { inner })
    }

    /// Returns the cache that stores component data, if there is one.
    #[cfg(feature = "gateway")]
    pub fn cache(&self) -> Option<Arc<dyn crate::internal::cache::Cache>> {
        if self.1.is_some() {
            return self.gateway().ok().map(|client| client.cache_arc());
        }
        self.cache
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()?
            .upgrade()
    }

    /// Sets the cache that stores component data.
    #[cfg(feature = "gateway")]
    pub fn set_cache(&self, cache: &Arc<dyn crate::internal::cache::Cache>) {
        *self.cache.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::downgrade(cache));
    }

    /// Builds the cached data of components that are about to be sent. Nothing is built if there is
    /// no cache.
    pub(crate) async fn build_component_data(
        &self,
        components: &[crate::internal::models::Component],
    ) -> Result<Vec<(String, serde_json::Value)>> {
        #[cfg(feature = "gateway")]
        if self.cache().is_some() {
            return crate::internal::models::component::build_cache_data(components).await;
        }
        let _ = components;
        Ok(Vec::new())
    }

    /// Stores the component data of a message that was sent.
    pub(crate) async fn store_component_data(
        &self,
        data: Vec<(String, serde_json::Value)>,
        message_id: Snowflake,
    ) {
        #[cfg(feature = "gateway")]
        if let Some(cache) = self.cache() {
            for (custom_id, value) in data {
                cache
                    .store_component_data(&custom_id, message_id, value)
                    .await;
            }
        }
        #[cfg(not(feature = "gateway"))]
        let _ = (data, message_id);
    }

    /// Performs a request and deserializes the JSON response. Empty responses
    /// (`204 No Content`) deserialize from `null`, so use `()` or `Option<T>`
    /// for routes that return nothing.
    ///
    /// The client is attached to the result (see `Attach`), so returned models
    /// can make requests themselves.
    pub async fn request<T: DeserializeOwned + Attach>(&self, request: Request) -> Result<T> {
        let body = self.request_bytes(request).await?;
        let mut value: T = serde_json::from_slice(if body.is_empty() { b"null" } else { &body })?;
        value.attach(self);
        Ok(value)
    }

    /// Makes a request and returns the raw body of the response.
    pub async fn request_bytes(&self, request: Request) -> Result<Vec<u8>> {
        if request.authenticated && self.token.is_none() {
            return Err(Error::MissingToken);
        }

        let (route, major) = request.bucket_key();
        let mut attempt = 0u32;

        loop {
            let bucket = self.ratelimiter.bucket(&route, &major);
            let mut state = bucket.state.lock().await;
            state.wait().await;
            self.ratelimiter.wait_global().await;

            let response = self.build(&request)?.send().await;
            let response = match response {
                Ok(response) => response,
                Err(err)
                    if (err.is_timeout() || err.is_connect()) && attempt < self.max_retries =>
                {
                    drop(state);
                    attempt += 1;
                    tokio::time::sleep(backoff(attempt)).await;
                    continue;
                }
                Err(err) => return Err(err.into()),
            };

            let status = response.status();
            let headers = RateLimitHeaders::parse(response.headers());
            if let Some(hash) = &headers.bucket {
                self.ratelimiter.record_hash(&route, hash);
            }
            state.update(&headers);

            if status == StatusCode::TOO_MANY_REQUESTS {
                let body: RateLimitBody = response.json().await.unwrap_or_default();
                let retry_after = body
                    .retry_after
                    .filter(|s| s.is_finite() && *s >= 0.0)
                    .map(Duration::from_secs_f64)
                    .or(headers.retry_after)
                    .unwrap_or(Duration::from_secs(1));
                let global = body.global || headers.global;
                if global {
                    self.ratelimiter.block_global(retry_after);
                } else {
                    state.block_for(retry_after);
                }
                drop(state);

                if attempt >= self.max_retries {
                    return Err(Error::RateLimited {
                        retry_after: retry_after.as_secs_f64(),
                        global,
                    });
                }
                attempt += 1;
                if !global {
                    tokio::time::sleep(retry_after).await;
                }
                continue;
            }
            drop(state);

            if status.is_server_error() && attempt < self.max_retries {
                attempt += 1;
                tokio::time::sleep(backoff(attempt)).await;
                continue;
            }

            let bytes = response.bytes().await?.to_vec();
            if status.is_success() {
                return Ok(bytes);
            }

            let mut error: ApiError = serde_json::from_slice(&bytes).unwrap_or_else(|_| ApiError {
                status: 0,
                code: 0,
                message: String::from_utf8_lossy(&bytes).into_owned(),
                errors: None,
            });
            error.status = status.as_u16();
            return Err(Error::Api(error));
        }
    }

    /// Creates the HTTP request with its headers and body.
    fn build(&self, request: &Request) -> Result<reqwest::RequestBuilder> {
        let url = format!("{}/{}", self.base_url, request.path.trim_start_matches('/'));
        let mut builder = self
            .client
            .request(request.method.clone(), url)
            .timeout(self.timeout);

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, user_agent());
        if request.authenticated
            && let Some(token) = &self.token
        {
            headers.insert(AUTHORIZATION, token.clone());
        }
        if let Some(reason) = &request.reason
            && let Ok(value) = HeaderValue::from_str(&percent_encode(reason))
        {
            headers.insert("X-Audit-Log-Reason", value);
        }
        builder = builder.headers(headers);

        if !request.query.is_empty() {
            builder = builder.query(&request.query);
        }

        builder = match &request.body {
            Body::Empty => builder,
            Body::Json(json) => builder
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(json.clone()),
            Body::Multipart {
                payload_json,
                fields,
                files,
                file_field,
            } => {
                let mut form = reqwest::multipart::Form::new();
                if let Some(payload) = payload_json {
                    let part = reqwest::multipart::Part::bytes(payload.clone())
                        .mime_str("application/json")?;
                    form = form.part("payload_json", part);
                }
                for (name, value) in fields {
                    form = form.text(name.clone(), value.clone());
                }
                for (index, file) in files.iter().enumerate() {
                    let mut part = reqwest::multipart::Part::bytes(file.data.clone())
                        .file_name(file.filename.clone());
                    if let Some(mime) = &file.content_type {
                        part = part.mime_str(mime)?;
                    }
                    let name = match file_field {
                        FileField::Indexed => format!("files[{index}]"),
                        FileField::Named(name) => (*name).to_owned(),
                    };
                    form = form.part(name, part);
                }
                builder.multipart(form)
            }
        };

        Ok(builder)
    }
}

/// The data of a response to a rate limited request.
#[derive(Debug, Default, serde::Deserialize)]
struct RateLimitBody {
    /// The number of seconds to wait before trying again.
    retry_after: Option<f64>,
    /// Whether every request is rate limited.
    #[serde(default)]
    global: bool,
}

/// Returns the authorization header for a token.
fn normalize_token(token: &str) -> HeaderValue {
    let token = token.trim();
    let value = if token.starts_with("Bot ") || token.starts_with("Bearer ") {
        token.to_owned()
    } else {
        format!("Bot {token}")
    };
    let mut header = HeaderValue::from_str(&value).unwrap_or_else(|_| HeaderValue::from_static(""));
    header.set_sensitive(true);
    header
}

/// Returns the user agent header, in the format required by Discord.
fn user_agent() -> HeaderValue {
    let url = option_env!("CARGO_PKG_HOMEPAGE")
        .filter(|s| !s.is_empty())
        .unwrap_or(LIBRARY_NAME);
    HeaderValue::from_str(&format!("DiscordBot ({url}, {LIBRARY_VERSION})"))
        .unwrap_or_else(|_| HeaderValue::from_static("DiscordBot (rcrd, 0)"))
}

/// Returns the delay before a request is tried again.
fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(500u64.saturating_mul(1 << attempt.min(5)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks token prefix.
    #[test]
    fn token_prefix() {
        assert_eq!(normalize_token("abc").to_str().unwrap(), "Bot abc");
        assert_eq!(
            normalize_token("Bearer xyz").to_str().unwrap(),
            "Bearer xyz"
        );
        assert!(normalize_token("abc").is_sensitive());
    }

    /// Checks user agent format.
    #[test]
    fn user_agent_format() {
        let ua = user_agent();
        let ua = ua.to_str().unwrap();
        assert!(ua.starts_with("DiscordBot (") && ua.ends_with(')'), "{ua}");
    }

    /// Checks missing token is reported before sending.
    #[tokio::test]
    async fn missing_token_is_reported_before_sending() {
        let http = Http::without_token();
        let err = http
            .request::<serde_json::Value>(Request::get("/users/@me"))
            .await
            .unwrap_err();
        assert!(matches!(err, Error::MissingToken));
    }
}
