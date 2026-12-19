//! The Python methods of stages.

use pyo3::prelude::*;

use crate::internal::models::{StageInstance, StagePrivacyLevel};
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;

#[pymethods]
impl StageInstance {
    /// |coro|
    ///
    /// Edits the stage.
    /// Only the given parameters are changed.
    ///
    /// Parameters
    /// -----------
    /// topic: :class:`str` | :data:`None`
    ///     The new topic.
    /// privacy_level: :class:`StagePrivacyLevel` | :class:`int` | :data:`None`
    ///     The new privacy level.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the stage failed.
    ///
    /// Returns
    /// --------
    /// :class:`StageInstance`
    ///     The edited stage.
    #[pyo3(name = "edit", signature = (*, topic = None, privacy_level = None, reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        topic: Option<String>,
        privacy_level: Option<StagePrivacyLevel>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let stage = self.clone();
        awaitable(py, async move {
            stage
                .edit()
                .maybe_topic(topic)
                .maybe_privacy_level(privacy_level)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Ends the stage.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Ending the stage failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let stage = self.clone();
        awaitable(py, async move { stage.delete().maybe_reason(reason).await })
    }
}

stubs! {
    "StageInstance" => r#"
    async def edit(self, *, topic: str | None = None, privacy_level: StagePrivacyLevel | int | None = None, reason: str | None = None) -> StageInstance: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
"#
}
