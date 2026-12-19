//! The Python methods of emojis.

use pyo3::prelude::*;

use crate::internal::models::{Emoji, Snowflake};
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;

#[pymethods]
impl Emoji {
    /// :class:`str`: The string used to write the emoji in a message.
    #[getter(mention)]
    fn py_mention(&self) -> String {
        self.mention()
    }

    /// |coro|
    ///
    /// Edits the custom emoji.
    /// Only the given parameters are changed.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The new name.
    /// roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the roles that can use the emoji. An empty list allows everyone to
    ///     use it.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the emoji failed.
    ///
    /// Returns
    /// --------
    /// :class:`Emoji`
    ///     The edited emoji.
    #[pyo3(name = "edit", signature = (*, name = None, roles = None, reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Option<String>,
        roles: Option<Vec<Snowflake>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let emoji = self.clone();
        awaitable(py, async move {
            emoji
                .edit()
                .maybe_name(name)
                .maybe_roles(roles)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the custom emoji.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the emoji failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let emoji = self.clone();
        awaitable(py, async move { emoji.delete().maybe_reason(reason).await })
    }
}

stubs! {
    "Emoji" => r#"
    @property
    def mention(self) -> str: ...
    async def edit(self, *, name: str | None = None, roles: Sequence[SnowflakeLike] | None = None, reason: str | None = None) -> Emoji: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
"#
}
