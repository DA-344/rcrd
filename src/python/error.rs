//! `internal::Error` as Python exceptions.
//!
//! ```text
//! DiscordException
//! ├── HTTPException        (.status, .code, .message, .errors)
//! │   ├── NotFound, Forbidden
//! │   ├── ConnectionFailed  (no response, the reason is the cause)
//! │   └── RateLimitExceeded (.retry_after, .is_global)
//! ├── GatewayException     (gateway / voice / websocket failures)
//! └── ClientException      (no client attached, missing field/token, ...)
//! ```

use pyo3::create_exception;
use pyo3::exceptions::{PyException, PyTimeoutError, PyValueError};
use pyo3::prelude::*;

use super::convert::to_py_serde;
use crate::internal::Error;

create_exception!(
    rcrd,
    DiscordException,
    PyException,
    "Base class of every rcrd error."
);
create_exception!(
    rcrd,
    HTTPException,
    DiscordException,
    "A REST request failed."
);
create_exception!(
    rcrd,
    NotFound,
    HTTPException,
    "The object does not exist, or the bot cannot see it."
);
create_exception!(
    rcrd,
    Forbidden,
    HTTPException,
    "The bot is not allowed to do this."
);
create_exception!(
    rcrd,
    ConnectionFailed,
    HTTPException,
    "Discord did not answer a request."
);
create_exception!(
    rcrd,
    RateLimitExceeded,
    HTTPException,
    "Rate limited, or the rate limiter did not send the request."
);
create_exception!(
    rcrd,
    GatewayException,
    DiscordException,
    "Gateway, voice or websocket failure."
);
create_exception!(
    rcrd,
    ClientException,
    DiscordException,
    "The request could not be made."
);

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = module.py();
    module.add("DiscordException", py.get_type::<DiscordException>())?;
    module.add("HTTPException", py.get_type::<HTTPException>())?;
    let http = py.get_type::<HTTPException>();
    for name in ["status", "code", "message", "errors"] {
        http.setattr(name, py.None())?;
    }
    py.get_type::<RateLimitExceeded>().setattr("status", 429)?;
    module.add("NotFound", py.get_type::<NotFound>())?;
    module.add("Forbidden", py.get_type::<Forbidden>())?;
    module.add("ConnectionFailed", py.get_type::<ConnectionFailed>())?;
    module.add("RateLimitExceeded", py.get_type::<RateLimitExceeded>())?;
    module.add("GatewayException", py.get_type::<GatewayException>())?;
    module.add("ClientException", py.get_type::<ClientException>())?;
    Ok(())
}

fn with_message(exc: PyErr) -> PyErr {
    Python::attach(|py| {
        let value = exc.value(py);
        let _ = value.setattr("message", value.to_string());
    });
    exc
}

// The cause is a TimeoutError, or the OSError of the connection.
fn connection_failed(err: &reqwest::Error) -> PyErr {
    let mut reason: &(dyn std::error::Error + 'static) = err;
    let mut cause = None;
    while let Some(source) = reason.source() {
        reason = source;
        if let Some(io) = reason.downcast_ref::<std::io::Error>() {
            cause = Some(PyErr::from(std::io::Error::new(io.kind(), io.to_string())));
        }
    }
    let cause = if err.is_timeout() {
        PyTimeoutError::new_err("the request timed out")
    } else {
        cause.unwrap_or_else(|| pyo3::exceptions::PyConnectionError::new_err(reason.to_string()))
    };
    let exc = ConnectionFailed::new_err(format!("{err}: {reason}"));
    Python::attach(|py| exc.set_cause(py, Some(cause)));
    with_message(exc)
}

impl From<Error> for PyErr {
    fn from(err: Error) -> PyErr {
        let text = err.to_string();
        match err {
            Error::Api(api) => Python::attach(|py| {
                let exc = match api.status {
                    403 => Forbidden::new_err(text),
                    404 => NotFound::new_err(text),
                    _ => HTTPException::new_err(text),
                };
                let value = exc.value(py);
                let _ = value.setattr("status", api.status);
                let _ = value.setattr("code", api.code);
                let _ = value.setattr("message", &api.message);
                let _ = value.setattr("errors", to_py_serde(py, &api.errors).ok());
                exc
            }),
            Error::RateLimited {
                retry_after,
                global,
            } => Python::attach(|py| {
                let exc = with_message(RateLimitExceeded::new_err(text));
                let value = exc.value(py);
                let _ = value.setattr("retry_after", retry_after);
                let _ = value.setattr("is_global", global);
                exc
            }),
            Error::TooManyInvalidRequests { retry_after } => Python::attach(|py| {
                let exc = with_message(RateLimitExceeded::new_err(text));
                let value = exc.value(py);
                let _ = value.setattr("retry_after", retry_after);
                let _ = value.setattr("is_global", true);
                exc
            }),
            Error::RateLimiter(err) => match err.downcast::<PyErr>() {
                Ok(err) => *err,
                Err(_) => ClientException::new_err(text),
            },
            Error::Http(err) if !err.is_builder() && !err.is_decode() => connection_failed(&err),
            Error::Json(_) | Error::Http(_) | Error::Io(_) => {
                with_message(HTTPException::new_err(text))
            }
            Error::InvalidToken => PyValueError::new_err(text),
            #[cfg(feature = "gateway")]
            Error::WebSocket(_) => GatewayException::new_err(text),
            Error::GatewayClosed(_) | Error::Voice(_) | Error::Closed => {
                GatewayException::new_err(text)
            }
            Error::Timeout(_) => PyTimeoutError::new_err(text),
            Error::MissingToken | Error::NoClient | Error::MissingField(_) | Error::Other(_) => {
                ClientException::new_err(text)
            }
        }
    }
}
