//! The Python methods of guild templates.

use pyo3::prelude::*;

use crate::internal::models::GuildTemplate;
use crate::python::convert::{Maybe, awaitable};
use crate::python::stubs::stubs;

#[pymethods]
impl GuildTemplate {
    /// |coro|
    ///
    /// Updates the template with the current channels, roles and settings of its guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Updating the template failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildTemplate`
    ///     The updated template.
    #[pyo3(name = "sync")]
    fn py_sync<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let template = self.clone();

        awaitable(py, async move { template.sync().await })
    }

    /// |coro|
    ///
    /// Edits the template.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name.
    /// description: :class:`str` | :data:`None`
    ///     The new description.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the template failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildTemplate`
    ///     The edited template.
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), description = Maybe(None)))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        description: Maybe<Option<String>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let template = self.clone();

        awaitable(py, async move {
            template
                .edit(
                    name.0.as_deref(),
                    description.0.as_ref().map(|text| text.as_deref()),
                )
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the template.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the template failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildTemplate`
    ///     The deleted template.
    #[pyo3(name = "delete")]
    fn py_delete<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let template = self.clone();

        awaitable(py, async move { template.delete().await })
    }
}

stubs! {
    "GuildTemplate" => r#"
    async def sync(self) -> GuildTemplate: ...
    async def edit(self, *, name: str | Unset = UNSET, description: str | None | Unset = UNSET) -> GuildTemplate: ...
    async def delete(self) -> GuildTemplate: ...
"#
}
