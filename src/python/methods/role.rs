//! The Python methods of roles.

use pyo3::prelude::*;

use crate::internal::models::{Permissions, Role, RoleColors};
use crate::python::convert::{Json, Maybe, awaitable, json};
use crate::python::stubs::stubs;

#[pymethods]
impl Role {
    /// :class:`str`: The string used to mention the role.
    #[getter(mention)]
    fn py_mention(&self) -> String {
        self.mention()
    }

    /// |coro|
    ///
    /// Edits the role.
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name.
    /// permissions: :class:`Permissions` | :class:`int`
    ///     The new permissions.
    /// colors: :class:`RoleColors` | Mapping[:class:`str`, Any]
    ///     The new colours.
    /// hoist: :class:`bool`
    ///     Whether the role is displayed separately in the member list.
    /// mentionable: :class:`bool`
    ///     Whether the role can be mentioned by anyone.
    /// icon: :class:`str` | :data:`None`
    ///     The new icon, as a data URI.
    /// unicode_emoji: :class:`str` | :data:`None`
    ///     The Unicode emoji shown as the role's icon.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the role failed.
    ///
    /// Returns
    /// --------
    /// :class:`Role`
    ///     The edited role.
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), permissions = Maybe(None), colors = Maybe(None), hoist = Maybe(None), mentionable = Maybe(None), icon = Maybe(None), unicode_emoji = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        permissions: Maybe<Permissions>,
        colors: Maybe<Json<RoleColors>>,
        hoist: Maybe<bool>,
        mentionable: Maybe<bool>,
        icon: Maybe<Option<String>>,
        unicode_emoji: Maybe<Option<String>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let role = self.clone();
        awaitable(py, async move {
            role.edit()
                .maybe_name(name.0)
                .maybe_permissions(permissions.0)
                .maybe_colors(json(colors.0))
                .maybe_hoist(hoist.0)
                .maybe_mentionable(mentionable.0)
                .maybe_icon(icon.0)
                .maybe_unicode_emoji(unicode_emoji.0)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Moves the role to another position.
    ///
    /// Parameters
    /// -----------
    /// position: :class:`int`
    ///     The new position.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Moving the role failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Role`]
    ///     The roles of the guild.
    #[pyo3(name = "move_to", signature = (position, *, reason = None))]
    fn py_move_to<'py>(
        &self,
        py: Python<'py>,
        position: i64,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let role = self.clone();
        awaitable(py, async move {
            role.move_to(position).maybe_reason(reason).await
        })
    }

    /// |coro|
    ///
    /// Deletes the role.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the role failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let role = self.clone();
        awaitable(py, async move { role.delete().maybe_reason(reason).await })
    }
}

stubs! {
    "Role" => r#"
    @property
    def mention(self) -> str: ...
    async def edit(
        self,
        *,
        name: str | Unset = UNSET,
        permissions: Permissions | int | Unset = UNSET,
        colors: RoleColors | Mapping[str, Any] | Unset = UNSET,
        hoist: bool | Unset = UNSET,
        mentionable: bool | Unset = UNSET,
        icon: str | None | Unset = UNSET,
        unicode_emoji: str | None | Unset = UNSET,
        reason: str | None = None,
    ) -> Role: ...
    async def move_to(self, position: int, *, reason: str | None = None) -> list[Role]: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
"#
}
