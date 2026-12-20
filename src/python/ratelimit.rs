//! `rcrd.MemoryRateLimiter`, the objects passed to rate limiters, and the bridge to custom ones.

use std::any::Any;
use std::sync::Arc;
use std::time::Duration;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::callback::call_python;
use super::convert::awaitable;
use super::stubs::{init_doc, stubs};
use crate::internal::error::{Error, Result};
use crate::internal::http::{
    InMemoryRateLimiter, Method, RateLimitConfig, RateLimitFuture, RateLimitRequest,
    RateLimitResponse, RateLimiter,
};

// Exceptions raised by ``acquire`` are raised by the request. The other methods cannot stop it, so
// their exceptions are reported to ``sys.unraisablehook``.
struct PyRateLimiter(Arc<Py<PyAny>>);

impl RateLimiter for PyRateLimiter {
    fn acquire<'a>(&'a self, request: &'a RateLimitRequest) -> RateLimitFuture<'a, Result<()>> {
        Box::pin(async move {
            call_python(
                &self.0,
                "acquire",
                |py| (PyRateLimitRequest(request.clone()),).into_pyobject(py),
                |_| Ok(()),
            )
            .await
            .map(|_| ())
            .map_err(|error| Error::RateLimiter(Box::new(error)))
        })
    }

    fn update<'a>(
        &'a self,
        request: &'a RateLimitRequest,
        response: &'a RateLimitResponse,
    ) -> RateLimitFuture<'a, ()> {
        Box::pin(async move {
            let result = call_python(
                &self.0,
                "update",
                |py| {
                    (
                        PyRateLimitRequest(request.clone()),
                        PyRateLimitResponse(response.clone()),
                    )
                        .into_pyobject(py)
                },
                |_| Ok(()),
            )
            .await;
            report(&self.0, result);
        })
    }

    fn release(&self, request: &RateLimitRequest) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let locals = Python::try_attach(|py| {
            pyo3_async_runtimes::tokio::get_current_locals(py)
                .ok()
                .filter(|locals| {
                    let closed = locals.event_loop(py).call_method0("is_closed");
                    closed.is_ok_and(|closed| !closed.is_truthy().unwrap_or(true))
                })
        });
        let Some(Some(locals)) = locals else {
            return;
        };
        let limiter = self.0.clone();
        let request = PyRateLimitRequest(request.clone());
        runtime.spawn(pyo3_async_runtimes::tokio::scope(locals, async move {
            let result = call_python(
                &limiter,
                "release",
                |py| (request,).into_pyobject(py),
                |_| Ok(()),
            )
            .await;
            report(&limiter, result);
        }));
    }
}

fn report(limiter: &Py<PyAny>, result: PyResult<Option<()>>) {
    if let Err(error) = result {
        Python::attach(|py| error.write_unraisable(py, Some(limiter.bind(py))));
    }
}

pub(super) fn to_limiter(object: &Bound<'_, PyAny>) -> Arc<dyn RateLimiter> {
    match object.cast::<PyMemoryRateLimiter>() {
        Ok(limiter) => limiter.get().0.clone(),
        Err(_) => Arc::new(PyRateLimiter(Arc::new(object.clone().unbind()))),
    }
}

pub(super) fn from_limiter(py: Python<'_>, limiter: &Arc<dyn RateLimiter>) -> PyResult<Py<PyAny>> {
    let limiter: Arc<dyn Any + Send + Sync> = limiter.clone();
    match limiter.downcast::<PyRateLimiter>() {
        Ok(limiter) => Ok(limiter.0.clone_ref(py)),
        Err(limiter) => match limiter.downcast::<InMemoryRateLimiter>() {
            Ok(limiter) => Ok(Py::new(py, PyMemoryRateLimiter(limiter))?.into_any()),
            Err(_) => Ok(py.None()),
        },
    }
}

fn duration(name: &str, seconds: Option<f64>) -> PyResult<Option<Duration>> {
    seconds
        .map(|seconds| {
            Duration::try_from_secs_f64(seconds)
                .map_err(|_| PyValueError::new_err(format!("{name} must be a positive number")))
        })
        .transpose()
}

/// Describes a request to a :class:`RateLimiter`.
#[pyclass(name = "RateLimitRequest", module = "rcrd", frozen, from_py_object)]
#[derive(Clone)]
pub struct PyRateLimitRequest(RateLimitRequest);

#[pymethods]
impl PyRateLimitRequest {
    #[new]
    #[pyo3(signature = (method, path, *, is_global = true))]
    fn new(method: &str, path: &str, is_global: bool) -> PyResult<Self> {
        let method = Method::from_bytes(method.to_uppercase().as_bytes())
            .map_err(|_| PyValueError::new_err("the method is not valid"))?;
        Ok(Self(RateLimitRequest::new(method, path, is_global)))
    }

    /// :class:`int`: The number that identifies the request. Every retry has a new one.
    #[getter]
    fn id(&self) -> u64 {
        self.0.id
    }

    /// :class:`str`: The HTTP method, such as ``"POST"``.
    #[getter]
    fn method(&self) -> &str {
        self.0.method.as_str()
    }

    /// :class:`str`: The method and path with placeholders instead of IDs, such as
    /// ``"POST /channels/{major}/messages"``.
    #[getter]
    fn route(&self) -> &str {
        &self.0.route
    }

    /// :class:`str`: The channel, guild, webhook or interaction in the path, such as
    /// ``"channels:123"``. Discord counts requests separately for each of them.
    #[getter]
    fn major(&self) -> &str {
        &self.0.major
    }

    /// :class:`bool`: Whether the request counts towards the global rate limit. Responses to
    /// interactions do not.
    #[getter]
    fn is_global(&self) -> bool {
        self.0.is_global
    }

    fn __repr__(&self) -> String {
        format!(
            "<RateLimitRequest id={} route='{}' major='{}'>",
            self.0.id, self.0.route, self.0.major
        )
    }
}

/// Represents the rate limit information of a response.
#[pyclass(name = "RateLimitResponse", module = "rcrd", frozen, from_py_object)]
#[derive(Clone)]
pub struct PyRateLimitResponse(RateLimitResponse);

#[pymethods]
impl PyRateLimitResponse {
    #[new]
    #[pyo3(signature = (status, *, limit = None, remaining = None, reset_after = None, bucket = None, retry_after = None, scope = None, is_global = false))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        status: u16,
        limit: Option<u32>,
        remaining: Option<u32>,
        reset_after: Option<f64>,
        bucket: Option<String>,
        retry_after: Option<f64>,
        scope: Option<String>,
        is_global: bool,
    ) -> PyResult<Self> {
        Ok(Self(RateLimitResponse {
            status,
            limit,
            remaining,
            reset_after: duration("reset_after", reset_after)?,
            bucket,
            retry_after: duration("retry_after", retry_after)?,
            scope,
            is_global,
        }))
    }

    /// :class:`int`: The HTTP status code.
    #[getter]
    fn status(&self) -> u16 {
        self.0.status
    }

    /// :class:`int` | :data:`None`: The number of requests that can be made until the bucket resets.
    #[getter]
    fn limit(&self) -> Option<u32> {
        self.0.limit
    }

    /// :class:`int` | :data:`None`: The number of requests that are left until the bucket resets.
    #[getter]
    fn remaining(&self) -> Option<u32> {
        self.0.remaining
    }

    /// :class:`float` | :data:`None`: The number of seconds until the bucket resets.
    #[getter]
    fn reset_after(&self) -> Option<f64> {
        self.0.reset_after.map(|value| value.as_secs_f64())
    }

    /// :class:`str` | :data:`None`: The identifier of the bucket. Routes with the same one share
    /// their limit.
    #[getter]
    fn bucket(&self) -> Option<&str> {
        self.0.bucket.as_deref()
    }

    /// :class:`float` | :data:`None`: The number of seconds to wait before trying again, if the
    /// request was rate limited.
    #[getter]
    fn retry_after(&self) -> Option<f64> {
        self.0.retry_after.map(|value| value.as_secs_f64())
    }

    /// :class:`str` | :data:`None`: What was rate limited: ``"user"``, ``"global"`` or
    /// ``"shared"``.
    #[getter]
    fn scope(&self) -> Option<&str> {
        self.0.scope.as_deref()
    }

    /// :class:`bool`: Whether the global rate limit was exceeded.
    #[getter]
    fn is_global(&self) -> bool {
        self.0.is_global
    }

    /// :class:`bool`: Whether the request was rejected because of a rate limit.
    #[getter]
    fn is_rate_limited(&self) -> bool {
        self.0.is_rate_limited()
    }

    /// :class:`bool`: Whether Discord counts the request as invalid. IP addresses that make too
    /// many invalid requests are temporarily blocked.
    #[getter]
    fn is_invalid(&self) -> bool {
        self.0.is_invalid()
    }

    fn __repr__(&self) -> String {
        let number = |value: Option<u32>| value.map_or("None".into(), |value| value.to_string());
        format!(
            "<RateLimitResponse status={} limit={} remaining={}>",
            self.0.status,
            number(self.0.limit),
            number(self.0.remaining)
        )
    }
}

/// The built-in rate limiter, which keeps its own copy of Discord's counters in memory. Requests
/// wait before they would be rate limited.
///
/// This is the rate limiter used by a :class:`Client` unless another one is given. The limits
/// belong to a bot, so clients with different tokens must not share one.
#[pyclass(name = "MemoryRateLimiter", module = "rcrd", frozen)]
pub struct PyMemoryRateLimiter(Arc<InMemoryRateLimiter>);

#[pymethods]
impl PyMemoryRateLimiter {
    #[new]
    #[pyo3(signature = (*, global_limit = Some(50), invalid_limit = Some(9_500), max_wait = None))]
    fn new(
        global_limit: Option<u32>,
        invalid_limit: Option<u32>,
        max_wait: Option<f64>,
    ) -> PyResult<Self> {
        if global_limit == Some(0) || invalid_limit == Some(0) {
            return Err(PyValueError::new_err("limits must be at least 1"));
        }
        Ok(Self(Arc::new(InMemoryRateLimiter::new(RateLimitConfig {
            global_limit,
            invalid_limit,
            max_wait: duration("max_wait", max_wait)?,
        }))))
    }

    /// :class:`int` | :data:`None`: The number of requests that can be sent per second.
    #[getter]
    fn global_limit(&self) -> Option<u32> {
        self.0.config().global_limit
    }

    /// :class:`int` | :data:`None`: The number of invalid requests allowed in 10 minutes.
    #[getter]
    fn invalid_limit(&self) -> Option<u32> {
        self.0.config().invalid_limit
    }

    /// :class:`float` | :data:`None`: The longest time a request can wait, in seconds.
    #[getter]
    fn max_wait(&self) -> Option<f64> {
        self.0.config().max_wait.map(|value| value.as_secs_f64())
    }

    /// |coro|
    ///
    /// Waits until a request can be sent.
    ///
    /// Parameters
    /// -----------
    /// request: :class:`RateLimitRequest`
    ///     The request.
    ///
    /// Raises
    /// -------
    /// RateLimitExceeded
    ///     The request would have to wait for longer than :attr:`max_wait`, or too many requests
    ///     were invalid.
    fn acquire<'py>(
        &self,
        py: Python<'py>,
        request: PyRateLimitRequest,
    ) -> PyResult<Bound<'py, PyAny>> {
        let limiter = self.0.clone();
        awaitable(py, async move { limiter.acquire(&request.0).await })
    }

    /// Updates the counters with the response of a request.
    ///
    /// Parameters
    /// -----------
    /// request: :class:`RateLimitRequest`
    ///     The request.
    /// response: :class:`RateLimitResponse`
    ///     The rate limit information of the response.
    fn update(&self, request: &PyRateLimitRequest, response: &PyRateLimitResponse) {
        drop(self.0.update(&request.0, &response.0));
    }

    /// Stops counting a request that ended without a response.
    ///
    /// Parameters
    /// -----------
    /// request: :class:`RateLimitRequest`
    ///     The request.
    fn release(&self, request: &PyRateLimitRequest) {
        self.0.release(&request.0);
    }

    /// Forgets every limit.
    fn clear(&self) {
        self.0.clear();
    }
}

init_doc! {
    RateLimitRequest
    /// Describes a request. The client does this itself, so it is only needed to test a rate
    /// limiter.
    ///
    /// Parameters
    /// -----------
    /// method: :class:`str`
    ///     The HTTP method.
    /// path: :class:`str`
    ///     The path, such as ``"/channels/123/messages"``.
    /// is_global: :class:`bool`
    ///     Whether the request counts towards the global rate limit.
}

init_doc! {
    RateLimitResponse
    /// Describes a response. The client does this itself, so it is only needed to test a rate
    /// limiter. The parameters are described by the attributes.
}

init_doc! {
    MemoryRateLimiter
    /// Creates a rate limiter.
    ///
    /// Parameters
    /// -----------
    /// global_limit: :class:`int` | :data:`None`
    ///     The number of requests that can be sent per second, or :data:`None` to not limit them.
    ///     Discord allows 50 unless the bot has a higher limit.
    /// invalid_limit: :class:`int` | :data:`None`
    ///     The number of requests that can fail with the status 401, 403 or 429 in 10 minutes, or
    ///     :data:`None` to not limit them. Other requests raise :exc:`RateLimitExceeded` after it is
    ///     reached. Discord blocks the IP address for some time after 10,000.
    /// max_wait: :class:`float` | :data:`None`
    ///     The longest time a request can wait before it is sent, in seconds.
    ///     :exc:`RateLimitExceeded` is raised if it would have to wait for longer. Requests wait as
    ///     long as needed if this is :data:`None`.
    ///
    /// Raises
    /// -------
    /// ValueError
    ///     A limit is 0, or ``max_wait`` is negative.
}

stubs! {
    "" => r#"
class RateLimitRequest:
    def __init__(self, method: str, path: str, *, is_global: bool = True) -> None: ...
    @property
    def id(self) -> int: ...
    @property
    def method(self) -> str: ...
    @property
    def route(self) -> str: ...
    @property
    def major(self) -> str: ...
    @property
    def is_global(self) -> bool: ...

class RateLimitResponse:
    def __init__(
        self,
        status: int,
        *,
        limit: int | None = None,
        remaining: int | None = None,
        reset_after: float | None = None,
        bucket: str | None = None,
        retry_after: float | None = None,
        scope: str | None = None,
        is_global: bool = False,
    ) -> None: ...
    @property
    def status(self) -> int: ...
    @property
    def limit(self) -> int | None: ...
    @property
    def remaining(self) -> int | None: ...
    @property
    def reset_after(self) -> float | None: ...
    @property
    def bucket(self) -> str | None: ...
    @property
    def retry_after(self) -> float | None: ...
    @property
    def scope(self) -> str | None: ...
    @property
    def is_global(self) -> bool: ...
    @property
    def is_rate_limited(self) -> bool: ...
    @property
    def is_invalid(self) -> bool: ...

class MemoryRateLimiter:
    def __init__(
        self,
        *,
        global_limit: int | None = 50,
        invalid_limit: int | None = 9500,
        max_wait: float | None = None,
    ) -> None: ...
    @property
    def global_limit(self) -> int | None: ...
    @property
    def invalid_limit(self) -> int | None: ...
    @property
    def max_wait(self) -> float | None: ...
    async def acquire(self, request: RateLimitRequest) -> None: ...
    def update(self, request: RateLimitRequest, response: RateLimitResponse) -> None: ...
    def release(self, request: RateLimitRequest) -> None: ...
    def clear(self) -> None: ...
"#,
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyRateLimitRequest>()?;
    module.add_class::<PyRateLimitResponse>()?;
    module.add_class::<PyMemoryRateLimiter>()?;
    Ok(())
}
