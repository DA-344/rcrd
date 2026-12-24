//! The Python methods of stages.

use pyo3::prelude::*;

use crate::internal::models::{StageInstance, StagePrivacyLevel};
use crate::python::convert::{Maybe, awaitable};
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
    /// topic: :class:`str`
    ///     The new topic.
    /// privacy_level: :class:`StagePrivacyLevel` | :class:`int`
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
    #[pyo3(name = "edit", signature = (*, topic = Maybe(None), privacy_level = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        topic: Maybe<String>,
        privacy_level: Maybe<StagePrivacyLevel>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let stage = self.clone();
        awaitable(py, async move {
            stage
                .edit()
                .maybe_topic(topic.0)
                .maybe_privacy_level(privacy_level.0)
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
    async def edit(self, *, topic: str | Unset = UNSET, privacy_level: StagePrivacyLevel | int | Unset = UNSET, reason: str | None = None) -> StageInstance: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
"#
}
