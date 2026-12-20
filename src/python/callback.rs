//! Calls the methods of Python objects that implement a Rust protocol, such as caches.

use pyo3::exceptions::{PyAttributeError, PyRuntimeError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyTuple;

static CALLBACK: PyOnceLock<Py<PyAny>> = PyOnceLock::new();

fn callback_wrapper(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    let callback = CALLBACK.get_or_try_init(py, || {
        let module = PyModule::from_code(
            py,
            cr#"
from inspect import isawaitable

async def invoke(callback, args):
    value = callback(*args)
    if isawaitable(value):
        return await value
    return value
"#,
            c"<rcrd callback>",
            c"_rcrd_callback",
        )?;
        Ok::<_, PyErr>(module.getattr("invoke")?.unbind())
    })?;
    Ok(callback.bind(py))
}

// The method can return a value or an awaitable. Returns nothing if the object does not have it.
pub(super) async fn call_python<T: Send>(
    object: &Py<PyAny>,
    method: &str,
    args: impl for<'py> FnOnce(Python<'py>) -> PyResult<Bound<'py, PyTuple>> + Send,
    convert: impl for<'py> FnOnce(Bound<'py, PyAny>) -> PyResult<T> + Send,
) -> PyResult<Option<T>> {
    let pending = Python::attach(|py| {
        let callback = match object.bind(py).getattr(method) {
            Ok(callback) => callback,
            Err(error) if error.is_instance_of::<PyAttributeError>(py) => return Ok(None),
            Err(error) => return Err(error),
        };
        let args = args(py)?;
        if let Ok(locals) = pyo3_async_runtimes::tokio::get_current_locals(py) {
            // Call on the Python loop so even a regular function can
            // create a loop-bound Future and return it.
            let coroutine = callback_wrapper(py)?.call1((callback, args))?;
            let future = pyo3_async_runtimes::into_future_with_locals(&locals, coroutine.clone());
            if future.is_err() {
                coroutine.call_method0("close")?;
            }
            Ok(Some(Err(future?)))
        } else {
            let value = callback.call1(args)?;
            let inspect = py.import("inspect")?;
            if inspect
                .call_method1("isawaitable", (&value,))?
                .is_truthy()?
            {
                if inspect
                    .call_method1("iscoroutine", (&value,))?
                    .is_truthy()?
                {
                    value.call_method0("close")?;
                }
                return Err(PyRuntimeError::new_err(
                    "an async callback needs a running Python event loop",
                ));
            }
            Ok(Some(Ok(value.unbind())))
        }
    })?;
    let value = match pending {
        Some(Ok(value)) => value,
        Some(Err(future)) => future.await?,
        None => return Ok(None),
    };
    Python::attach(|py| convert(value.into_bound(py)).map(Some))
}
