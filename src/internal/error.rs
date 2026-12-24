//! The library-wide error type.

use std::fmt;

/// The result type used by the library.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// The error data returned by the HTTP API.
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct ApiError {
    /// The HTTP status code of the response.
    #[serde(skip)]
    pub status: u16,
    /// The error code sent by Discord.
    #[serde(default)]
    pub code: u64,
    /// The error message sent by Discord.
    #[serde(default)]
    pub message: String,
    /// The errors of individual fields, if the request contained invalid values.
    pub errors: Option<serde_json::Value>,
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "HTTP {}: {} (code {})",
            self.status, self.message, self.code
        )?;
        if let Some(errors) = &self.errors {
            write!(f, " {errors}")?;
        }
        Ok(())
    }
}

/// The error raised when the gateway connection was closed and cannot be restored.
#[derive(Debug, Clone)]
pub struct GatewayCloseError {
    /// The close code sent by Discord.
    pub code: u16,
    /// The reason why the connection was closed.
    pub reason: String,
}

/// An error raised by the library.
#[derive(Debug)]
pub enum Error {
    /// The HTTP API returned an error.
    Api(ApiError),
    /// The request was still rate limited after every retry, or the rate limiter would have to wait
    /// for too long before sending it.
    RateLimited { retry_after: f64, global: bool },
    /// The request was not sent, as Discord would block the IP address for making too many invalid
    /// requests.
    TooManyInvalidRequests { retry_after: f64 },
    /// A custom rate limiter failed.
    RateLimiter(Box<dyn std::error::Error + Send + Sync>),
    /// The data could not be converted to or from JSON.
    Json(serde_json::Error),
    /// The HTTP request could not be completed.
    #[cfg(feature = "http")]
    Http(reqwest::Error),
    /// The websocket connection failed.
    #[cfg(feature = "gateway")]
    WebSocket(tokio_tungstenite::tungstenite::Error),
    /// The gateway connection was closed with a code that does not allow reconnecting.
    GatewayClosed(GatewayCloseError),
    /// The voice connection could not be established or was closed.
    Voice(String),
    /// An input or output operation failed.
    Io(std::io::Error),
    /// The request requires a token, but the client does not have one.
    MissingToken,
    /// The token has characters that cannot be sent, such as a line break.
    InvalidToken,
    /// The operation took too long.
    Timeout(&'static str),
    /// The connection has already been closed.
    Closed,
    /// The object is not attached to a client, so it cannot make requests.
    NoClient,
    /// The object does not have a field that is required for the operation.
    MissingField(&'static str),
    /// Another error, described by its message.
    Other(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api(err) => write!(f, "{err}"),
            Self::RateLimited {
                retry_after,
                global,
            } => {
                write!(
                    f,
                    "rate limited (global: {global}), retry after {retry_after}s"
                )
            }
            Self::TooManyInvalidRequests { retry_after } => write!(
                f,
                "too many requests failed with the status 401, 403 or 429, retry after {retry_after}s"
            ),
            Self::RateLimiter(err) => write!(f, "rate limiter error: {err}"),
            Self::Json(err) => write!(f, "json error: {err}"),
            #[cfg(feature = "http")]
            Self::Http(err) => write!(f, "http error: {err}"),
            #[cfg(feature = "gateway")]
            Self::WebSocket(err) => write!(f, "websocket error: {err}"),
            Self::GatewayClosed(err) => {
                write!(f, "gateway closed with {}: {}", err.code, err.reason)
            }
            Self::Voice(msg) => write!(f, "voice error: {msg}"),
            Self::Io(err) => write!(f, "io error: {err}"),
            Self::MissingToken => f.write_str("no token provided"),
            // The token must never be part of the message.
            Self::InvalidToken => f.write_str("the token has invalid characters"),
            Self::Timeout(what) => write!(f, "timed out waiting for {what}"),
            Self::Closed => f.write_str("the connection task has stopped"),
            Self::NoClient => {
                f.write_str("there is no HTTP client attached, API requests cannot be made")
            }
            Self::MissingField(field) => {
                write!(f, "this object has no `{field}`, which is required")
            }
            Self::Other(msg) => f.write_str(msg),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(err) => Some(err),
            Self::RateLimiter(err) => Some(&**err),
            #[cfg(feature = "http")]
            Self::Http(err) => Some(err),
            #[cfg(feature = "gateway")]
            Self::WebSocket(err) => Some(err),
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(err: serde_json::Error) -> Self {
        Self::Json(err)
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

#[cfg(feature = "http")]
impl From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        Self::Http(err)
    }
}

#[cfg(feature = "gateway")]
impl From<tokio_tungstenite::tungstenite::Error> for Error {
    fn from(err: tokio_tungstenite::tungstenite::Error) -> Self {
        Self::WebSocket(err)
    }
}
