//! The Python methods of requests to join a guild.

use pyo3::prelude::*;

use crate::internal::models::GuildJoinRequest;
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;

#[pymethods]
impl GuildJoinRequest {
    /// |coro|
    ///
    /// Approves the request.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Approving the request failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildJoinRequest`
    ///     The approved request.
    #[pyo3(name = "approve")]
    fn py_approve<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let request = self.clone();

        awaitable(py, async move { request.approve().await })
    }

    /// |coro|
    ///
    /// Rejects the request.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason why the request is rejected, up to 160 characters. The user can see it.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Rejecting the request failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildJoinRequest`
    ///     The rejected request.
    #[pyo3(name = "reject", signature = (*, reason = None))]
    fn py_reject<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let request = self.clone();

        awaitable(py, async move { request.reject(reason.as_deref()).await })
    }
}

stubs! {
    "GuildJoinRequest" => r#"
    async def approve(self) -> GuildJoinRequest: ...
    async def reject(self, *, reason: str | None = None) -> GuildJoinRequest: ...
"#
}
