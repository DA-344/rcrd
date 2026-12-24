//! The Python methods of stickers.

use pyo3::prelude::*;

use crate::internal::http::ModifyGuildSticker;
use crate::internal::models::Sticker;
use crate::python::convert::{Maybe, awaitable};
use crate::python::stubs::stubs;

#[pymethods]
impl Sticker {
    /// |coro|
    ///
    /// Edits the custom sticker of a guild.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name, between 2 and 30 characters.
    /// description: :class:`str` | :data:`None`
    ///     The new description.
    /// tags: :class:`str`
    ///     The new autocomplete tags of the sticker, separated by commas.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the sticker failed.
    ///
    /// Returns
    /// --------
    /// :class:`Sticker`
    ///     The edited sticker.
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), description = Maybe(None), tags = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        description: Maybe<Option<String>>,
        tags: Maybe<String>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let sticker = self.clone();
        let params = ModifyGuildSticker {
            name: name.0,
            description: description.0,
            tags: tags.0,
            reason,
        };
        awaitable(py, async move { sticker.edit(&params).await })
    }

    /// |coro|
    ///
    /// Deletes the custom sticker of a guild.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the sticker failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let sticker = self.clone();

        awaitable(py, async move { sticker.delete(reason.as_deref()).await })
    }
}

stubs! {
    "Sticker" => r#"
    async def edit(self, *, name: str | Unset = UNSET, description: str | None | Unset = UNSET, tags: str | Unset = UNSET, reason: str | None = None) -> Sticker: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
"#
}
