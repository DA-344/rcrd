//! The REST client.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bon::bon;
use reqwest::StatusCode;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use serde::de::DeserializeOwned;

use super::ratelimit::{
    InMemoryRateLimiter, RateLimitRequest, RateLimitResponse, RateLimiter, seconds,
};
use super::route::{Body, FileField, Request};
use crate::internal::error::{ApiError, Error, Result};
use crate::internal::models::emoji::percent_encode;
use crate::internal::models::{Attach, Snowflake};
use crate::internal::{API_VERSION, LIBRARY_NAME, LIBRARY_VERSION};

const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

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
    type Target = HttpInner;

    fn deref(&self) -> &HttpInner {
        &self.0
    }
}

static DETACHED: OnceLock<Http> = OnceLock::new();

enum Token {
    Missing,
    Invalid,
    Valid(HeaderValue),
}

/// The state shared by every clone of an HTTP client.
#[doc(hidden)]
pub struct HttpInner {
    client: reqwest::Client,
    token: Token,
    base_url: String,
    rate_limiter: Arc<dyn RateLimiter>,
    max_retries: u32,
    timeout: Duration,
    application_id: OnceLock<Snowflake>,
    #[cfg(feature = "gateway")]
    cache: std::sync::RwLock<Option<std::sync::Weak<dyn crate::internal::cache::Cache>>>,
}

impl std::fmt::Debug for HttpInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpInner")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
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
        /// How many times a request is sent again after it fails. See [`Request::retry`].
        #[builder(default = 3)]
        max_retries: u32,
        /// The ID of the application. It is fetched when needed if it is not set.
        application_id: Option<Snowflake>,
        /// The base URL of requests, for example to use a proxy.
        base_url: Option<String>,
        /// The rate limiter. The default is [`InMemoryRateLimiter`].
        rate_limiter: Option<Arc<dyn RateLimiter>>,
    ) -> Self {
        let application = OnceLock::new();
        if let Some(id) = application_id {
            let _ = application.set(id);
        }
        let inner = Arc::new(HttpInner {
            client: reqwest::Client::new(),
            token: token.as_deref().map_or(Token::Missing, normalize_token),
            base_url: base_url
                .unwrap_or_else(|| format!("https://discord.com/api/v{api_version}"))
                .trim_end_matches('/')
                .to_owned(),
            rate_limiter: rate_limiter.unwrap_or_else(|| Arc::new(InMemoryRateLimiter::default())),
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
        !matches!(self.token, Token::Missing)
    }

    /// Checks that the token can be sent. It does not check whether Discord accepts it.
    pub fn check_token(&self) -> Result<()> {
        match self.token {
            Token::Invalid => Err(Error::InvalidToken),
            _ => Ok(()),
        }
    }

    /// A client that is never stored in the objects it is attached to. It is used to fill in the
    /// IDs that Discord leaves out in objects that were not fetched with a client.
    #[cfg(feature = "python")]
    pub(crate) fn detached() -> &'static Self {
        DETACHED.get_or_init(Self::without_token)
    }

    pub(crate) fn attached(&self) -> Option<Self> {
        let detached = DETACHED.get();
        let is_detached = detached.is_some_and(|http| Arc::ptr_eq(&self.0, &http.0));
        (!is_detached).then(|| self.clone())
    }

    /// Returns the rate limiter.
    pub fn rate_limiter(&self) -> &Arc<dyn RateLimiter> {
        &self.rate_limiter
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
        #[derive(serde::Deserialize)]
        struct App {
            id: Snowflake,
        }
        impl crate::internal::models::Attach for App {
            fn attach(&mut self, _http: &Http) {}
        }
        let app: App = self.request(Request::get("/applications/@me")).await?;
        Ok(*self.application_id.get_or_init(|| app.id))
    }

    /// Sets the ID of the application, if it is not known yet.
    pub fn set_application_id(&self, id: Snowflake) {
        let _ = self.application_id.set(id);
    }

    #[cfg(feature = "gateway")]
    pub(crate) fn with_gateway(
        mut self,
        client: std::sync::Weak<crate::internal::client::ClientInner>,
    ) -> Self {
        self.1 = Some(client);
        self
    }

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

    /// Returns the cache of the attached client, if there is one. It is used to find the guild,
    /// channel or user an object belongs to, and it stores component data.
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

    // Discord answers with the status 202 until the messages have been indexed.
    pub(crate) async fn search<T: DeserializeOwned + Attach>(&self, request: Request) -> Result<T> {
        #[derive(serde::Deserialize)]
        struct NotReady {
            code: u64,
            message: String,
            retry_after: f64,
        }

        let mut attempt = 0;
        loop {
            let body = self.request_bytes(request.clone()).await?;
            let Ok(error) = serde_json::from_slice::<NotReady>(&body) else {
                let mut value: T = serde_json::from_slice(&body)?;
                value.attach(self);
                return Ok(value);
            };
            if attempt >= self.max_retries {
                return Err(Error::Api(ApiError {
                    status: StatusCode::ACCEPTED.as_u16(),
                    code: error.code,
                    message: error.message,
                    errors: None,
                }));
            }
            attempt += 1;
            let wait = seconds(error.retry_after).unwrap_or_default();
            tokio::time::sleep(wait.max(backoff(attempt))).await;
        }
    }

    /// Makes a request and returns the raw body of the response.
    pub async fn request_bytes(&self, request: Request) -> Result<Vec<u8>> {
        if request.authenticated {
            if !self.has_token() {
                return Err(Error::MissingToken);
            }
            self.check_token()?;
        }

        let mut info = self.rate_limit_request(&request);
        let mut attempt = 0u32;
        let mut retry_at = None;

        loop {
            info.renew();
            let pending = PendingRequest(&*self.rate_limiter, &info);
            self.rate_limiter.acquire(&info).await?;
            if let Some(retry_at) = retry_at.take() {
                tokio::time::sleep_until(retry_at).await;
            }

            let response = self.build(&request)?.send().await;
            let response = match response {
                Ok(response) => response,
                // Discord cannot have received the request if the connection failed.
                Err(err)
                    if (err.is_connect() || (request.retry && err.is_request()))
                        && attempt < self.max_retries =>
                {
                    drop(pending);
                    attempt += 1;
                    tokio::time::sleep(backoff(attempt)).await;
                    continue;
                }
                Err(err) => return Err(err.into()),
            };

            let status = response.status();
            let mut limits = RateLimitResponse::from_headers(status.as_u16(), response.headers());

            if status == StatusCode::TOO_MANY_REQUESTS {
                let body: RateLimitBody = response.json().await.unwrap_or_default();
                let retry_after = body
                    .retry_after
                    .and_then(seconds)
                    .or(limits.retry_after)
                    .unwrap_or(Duration::from_secs(1));
                limits.retry_after = Some(retry_after);
                limits.is_global |= body.global;
                retry_at = Some(tokio::time::Instant::now() + retry_after);
                pending.answered(&limits).await;

                if attempt >= self.max_retries {
                    return Err(Error::RateLimited {
                        retry_after: retry_after.as_secs_f64(),
                        global: limits.is_global,
                    });
                }
                attempt += 1;
                continue;
            }
            pending.answered(&limits).await;

            if status.is_server_error() && request.retry && attempt < self.max_retries {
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

    fn rate_limit_request(&self, request: &Request) -> RateLimitRequest {
        let mut info = RateLimitRequest::new(request.method.clone(), &request.path, true);
        // Interaction responses and their followups, which use the ID of the application.
        info.is_global = match info.major.split(':').collect::<Vec<_>>()[..] {
            ["interactions", ..] => false,
            ["webhooks", id, _] => self
                .application_id
                .get()
                .is_none_or(|application| application.to_string() != id),
            _ => true,
        };
        info
    }

    /// Downloads a file, such as an image or an attachment. The token is not sent.
    pub async fn download(&self, url: &str) -> Result<Vec<u8>> {
        let response = self
            .client
            .get(url)
            .timeout(self.timeout.max(DOWNLOAD_TIMEOUT))
            .header(USER_AGENT, user_agent())
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::Api(crate::internal::error::ApiError {
                status: status.as_u16(),
                code: 0,
                message: format!(
                    "the download failed ({})",
                    status.canonical_reason().unwrap_or("unknown status")
                ),
                errors: None,
            }));
        }
        Ok(response.bytes().await?.to_vec())
    }

    /// Downloads a file to a path and returns its size in bytes.
    pub async fn download_to(&self, url: &str, path: impl Into<std::path::PathBuf>) -> Result<u64> {
        let data = self.download(url).await?;
        let path = path.into();
        tokio::task::spawn_blocking(move || {
            std::fs::write(path, &data)?;
            Ok(data.len() as u64)
        })
        .await
        .map_err(|error| Error::Other(error.to_string()))?
    }

    fn build(&self, request: &Request) -> Result<reqwest::RequestBuilder> {
        let url = format!("{}/{}", self.base_url, request.path.trim_start_matches('/'));
        let mut builder = self
            .client
            .request(request.method.clone(), url)
            .timeout(self.timeout);

        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, user_agent());
        if request.authenticated
            && let Token::Valid(token) = &self.token
        {
            headers.insert(AUTHORIZATION, token.clone());
        }
        if let Some(reason) = &request.reason
            && let Ok(value) = HeaderValue::from_str(&percent_encode(reason))
        {
            headers.insert("X-Audit-Log-Reason", value);
        }
        builder = builder.headers(headers);
        for (name, value) in &request.headers {
            builder = builder.header(*name, value);
        }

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

// Tells the rate limiter about requests that fail or are cancelled.
struct PendingRequest<'a>(&'a dyn RateLimiter, &'a RateLimitRequest);

impl PendingRequest<'_> {
    async fn answered(self, response: &RateLimitResponse) {
        let pending = std::mem::ManuallyDrop::new(self);
        pending.0.update(pending.1, response).await;
    }
}

impl Drop for PendingRequest<'_> {
    fn drop(&mut self) {
        self.0.release(self.1);
    }
}

#[derive(Debug, Default, serde::Deserialize)]
struct RateLimitBody {
    retry_after: Option<f64>,
    #[serde(default)]
    global: bool,
}

fn normalize_token(token: &str) -> Token {
    let token = token.trim();
    let value = if token.starts_with("Bot ") || token.starts_with("Bearer ") {
        token.to_owned()
    } else {
        format!("Bot {token}")
    };
    match HeaderValue::from_str(&value) {
        Ok(mut header) => {
            header.set_sensitive(true);
            Token::Valid(header)
        }
        Err(_) => Token::Invalid,
    }
}

fn user_agent() -> HeaderValue {
    let url = option_env!("CARGO_PKG_HOMEPAGE")
        .filter(|s| !s.is_empty())
        .unwrap_or(LIBRARY_NAME);
    HeaderValue::from_str(&format!("DiscordBot ({url}, {LIBRARY_VERSION})"))
        .unwrap_or_else(|_| HeaderValue::from_static("DiscordBot (rcrd, 0)"))
}

fn backoff(attempt: u32) -> Duration {
    Duration::from_millis(500u64.saturating_mul(1 << attempt.min(5)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_prefix() {
        for (token, expected) in [("abc", "Bot abc"), (" Bearer xyz\n", "Bearer xyz")] {
            let Token::Valid(header) = normalize_token(token) else {
                panic!("{token:?} is valid");
            };
            assert_eq!(header.to_str().unwrap(), expected);
            assert!(header.is_sensitive());
        }
    }

    #[tokio::test]
    async fn invalid_tokens_are_reported_without_showing_them() {
        let http = Http::builder().token("secret\ntoken".into()).build();
        assert!(http.has_token());
        let error = http.get_current_user().await.unwrap_err();
        assert!(matches!(error, Error::InvalidToken));
        assert!(!format!("{error} {error:?} {http:?}").contains("secret"));
    }

    // Answers each connection with the next response, or closes it if there is none.
    async fn send(request: Request, responses: &[Option<&str>]) -> (Result<Vec<u8>>, Vec<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let http = Http::builder()
            .token("test".into())
            .base_url(format!("http://{}", listener.local_addr().unwrap()))
            .build();
        let mut received = Vec::new();
        let server = async {
            for response in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = vec![0; 8192];
                let size = stream.read(&mut buffer).await.unwrap();
                received.push(String::from_utf8_lossy(&buffer[..size]).into_owned());
                if let Some(response) = response {
                    stream.write_all(response.as_bytes()).await.unwrap();
                }
            }
            std::future::pending::<()>().await;
        };
        let result = tokio::select! {
            result = http.request_bytes(request) => result,
            () = server => unreachable!(),
        };
        (result, received)
    }

    const OK: &str = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{}";
    const UNAVAILABLE: &str =
        "HTTP/1.1 503 Service Unavailable\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    const LIMITED: &str = "HTTP/1.1 429 Too Many Requests\r\nretry-after: 0\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";

    #[tokio::test]
    async fn requests_that_create_something_are_only_sent_again_if_it_is_safe() {
        for failure in [Some(UNAVAILABLE), None] {
            let (result, received) = send(Request::get("/a"), &[failure, Some(OK)]).await;
            assert_eq!((result.unwrap(), received.len()), (b"{}".to_vec(), 2));

            let (result, received) = send(Request::post("/a"), &[failure]).await;
            assert_eq!((result.is_err(), received.len()), (true, 1));

            let request = Request::post("/a").retry(true);
            let (result, received) = send(request, &[failure, Some(OK)]).await;
            assert_eq!((result.is_ok(), received.len()), (true, 2));
        }
        // Discord did not do anything if the request was rate limited.
        let (result, received) = send(Request::post("/a"), &[Some(LIMITED), Some(OK)]).await;
        assert_eq!((result.is_ok(), received.len()), (true, 2));
    }

    #[tokio::test]
    async fn downloads_do_not_send_the_token() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/image.png", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for response in [
                "HTTP/1.1 200 OK\r\ncontent-length: 3\r\nconnection: close\r\n\r\npng",
                "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            ] {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buffer = vec![0; 4096];
                let size = stream.read(&mut buffer).await.unwrap();
                requests.push(String::from_utf8_lossy(&buffer[..size]).to_lowercase());
                stream.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        let http = Http::builder().token("secret".into()).build();
        assert_eq!(http.download(&url).await.unwrap(), b"png");
        assert!(matches!(
            http.download(&url).await,
            Err(Error::Api(error)) if error.status == 404
        ));
        for request in server.await.unwrap() {
            assert!(request.starts_with("get /image.png") && !request.contains("secret"));
        }
    }

    #[test]
    fn user_agent_format() {
        let ua = user_agent();
        let ua = ua.to_str().unwrap();
        assert!(ua.starts_with("DiscordBot (") && ua.ends_with(')'), "{ua}");
    }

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
