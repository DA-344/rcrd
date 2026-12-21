//! The Python methods of integrations.

use pyo3::prelude::*;

use crate::internal::models::{Guild, Integration};
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Fetches the integrations of the guild. Only the first 50 are returned.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the integrations failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Integration`]
    ///     The guild's integrations.
    #[pyo3(name = "fetch_integrations")]
    fn py_fetch_integrations<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.integrations().await })
    }
}

#[pymethods]
impl Integration {
    /// |coro|
    ///
    /// Removes the integration from the guild, along with its webhooks and its bot.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the integration failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(
            py,
            async move { object.delete().maybe_reason(reason).await },
        )
    }
}

stubs! {
    "Guild" => r#"
    async def fetch_integrations(self) -> list[Integration]: ...
"#,
    "Integration" => r#"
    async def delete(self, *, reason: str | None = None) -> None: ...
"#,
}
