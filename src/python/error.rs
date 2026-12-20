//! `internal::Error` as Python exceptions.
//!
//! ```text
//! DiscordException
//! ├── HTTPException        (.status, .code, .message, .errors)
//! │   └── RateLimitExceeded (.retry_after, .is_global)
//! ├── GatewayException     (gateway / voice / websocket failures)
//! └── ClientException      (no client attached, missing field/token, ...)
//! ```

use pyo3::create_exception;
use pyo3::exceptions::PyException;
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
    module.add("RateLimitExceeded", py.get_type::<RateLimitExceeded>())?;
    module.add("GatewayException", py.get_type::<GatewayException>())?;
    module.add("ClientException", py.get_type::<ClientException>())?;
    Ok(())
}

impl From<Error> for PyErr {
    fn from(err: Error) -> PyErr {
        let text = err.to_string();
        match err {
            Error::Api(api) => Python::attach(|py| {
                let exc = HTTPException::new_err(text);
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
                let exc = RateLimitExceeded::new_err(text);
                let value = exc.value(py);
                let _ = value.setattr("retry_after", retry_after);
                let _ = value.setattr("is_global", global);
                exc
            }),
            Error::TooManyInvalidRequests { retry_after } => Python::attach(|py| {
                let exc = RateLimitExceeded::new_err(text);
                let value = exc.value(py);
                let _ = value.setattr("retry_after", retry_after);
                let _ = value.setattr("is_global", true);
                exc
            }),
            Error::RateLimiter(err) => match err.downcast::<PyErr>() {
                Ok(err) => *err,
                Err(_) => ClientException::new_err(text),
            },
            Error::Json(_) | Error::Http(_) | Error::Io(_) => HTTPException::new_err(text),
            #[cfg(feature = "gateway")]
            Error::WebSocket(_) => GatewayException::new_err(text),
            Error::GatewayClosed(_) | Error::Voice(_) | Error::Closed => {
                GatewayException::new_err(text)
            }
            Error::Timeout(_) => pyo3::exceptions::PyTimeoutError::new_err(text),
            Error::MissingToken | Error::NoClient | Error::MissingField(_) | Error::Other(_) => {
                ClientException::new_err(text)
            }
        }
    }
}
