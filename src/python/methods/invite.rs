//! The Python methods of invites.

use pyo3::prelude::*;

use crate::internal::models::{Invite, Snowflake};
use crate::python::convert::awaitable;
use crate::python::stubs::stubs;

#[pymethods]
impl Invite {
    /// |coro|
    ///
    /// Deletes the invite.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the invite failed.
    ///
    /// Returns
    /// --------
    /// :class:`Invite`
    ///     The deleted invite.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let invite = self.clone();

        awaitable(py, async move { invite.delete(reason.as_deref()).await })
    }
}

#[pymethods]
impl Invite {
    /// |coro|
    ///
    /// Fetches the IDs of the users who can accept the invite.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the users failed, for example because everyone can accept the invite.
    ///
    /// Returns
    /// --------
    /// list[:class:`int`]
    ///     The IDs of the users.
    #[pyo3(name = "fetch_target_users")]
    fn py_fetch_target_users<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let invite = self.clone();

        awaitable(py, async move { invite.target_users().await })
    }

    /// |coro|
    ///
    /// Replaces the users who can accept the invite.
    ///
    /// Discord processes them in the background, see :meth:`fetch_target_users_job`.
    ///
    /// Parameters
    /// -----------
    /// user_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the users.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the users failed.
    #[pyo3(name = "edit_target_users")]
    fn py_edit_target_users<'py>(
        &self,
        py: Python<'py>,
        user_ids: Vec<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let invite = self.clone();

        awaitable(py, async move { invite.edit_target_users(&user_ids).await })
    }

    /// |coro|
    ///
    /// Fetches the progress of the last change to the users who can accept the invite.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the progress failed.
    ///
    /// Returns
    /// --------
    /// :class:`InviteTargetUsersJob`
    ///     The progress of the change.
    #[pyo3(name = "fetch_target_users_job")]
    fn py_fetch_target_users_job<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let invite = self.clone();

        awaitable(py, async move { invite.target_users_job().await })
    }

    /// |coro|
    ///
    /// Allows more users to accept the invite.
    ///
    /// Parameters
    /// -----------
    /// user_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the users.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Adding the users failed.
    #[pyo3(name = "add_target_users")]
    fn py_add_target_users<'py>(
        &self,
        py: Python<'py>,
        user_ids: Vec<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let invite = self.clone();

        awaitable(py, async move { invite.add_target_users(&user_ids).await })
    }

    /// |coro|
    ///
    /// Stops allowing users to accept the invite.
    ///
    /// Parameters
    /// -----------
    /// user_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the users.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Removing the users failed.
    #[pyo3(name = "remove_target_users")]
    fn py_remove_target_users<'py>(
        &self,
        py: Python<'py>,
        user_ids: Vec<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let invite = self.clone();

        awaitable(
            py,
            async move { invite.remove_target_users(&user_ids).await },
        )
    }
}

stubs! {
    "Invite" => r#"
    async def delete(self, *, reason: str | None = None) -> Invite: ...
    async def fetch_target_users(self) -> list[int]: ...
    async def edit_target_users(self, user_ids: Sequence[SnowflakeLike]) -> None: ...
    async def fetch_target_users_job(self) -> InviteTargetUsersJob: ...
    async def add_target_users(self, user_ids: Sequence[SnowflakeLike]) -> None: ...
    async def remove_target_users(self, user_ids: Sequence[SnowflakeLike]) -> None: ...
"#
}
