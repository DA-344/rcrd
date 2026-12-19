//! The Python methods of application identity profiles.

use pyo3::prelude::*;

use crate::internal::models::{
    ApplicationIdentityProfile, ApplicationIdentityProfileData, Snowflake,
};
use crate::python::convert::{Json, awaitable, json};
use crate::python::stubs::stubs;

#[pymethods]
impl ApplicationIdentityProfile {
    /// |coro|
    ///
    /// Updates the profile.
    /// The IDs default to the ones the profile was fetched with. The stored data is replaced
    /// entirely when new data is given.
    ///
    /// Parameters
    /// -----------
    /// username: :class:`str` | :data:`None`
    ///     The user's name in the application.
    /// data: :class:`ApplicationIdentityProfileData` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The data displayed on the profile.
    /// user_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the user the profile belongs to.
    /// provider_issued_user_id: :class:`str` | :data:`None`
    ///     The ID the identity provider issued to the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Updating the profile failed.
    /// ClientException
    ///     The profile does not have the required IDs.
    ///
    /// Returns
    /// --------
    /// :class:`ApplicationIdentityProfile`
    ///     The updated profile.
    #[pyo3(name = "update", signature = (*, username = None, data = None, user_id = None, provider_issued_user_id = None))]
    fn py_update<'py>(
        &self,
        py: Python<'py>,
        username: Option<String>,
        data: Option<Json<ApplicationIdentityProfileData>>,
        user_id: Option<Snowflake>,
        provider_issued_user_id: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let profile = self.clone();
        awaitable(py, async move {
            profile
                .update()
                .maybe_username(username)
                .maybe_data(json(data))
                .maybe_user_id(user_id)
                .maybe_provider_issued_user_id(provider_issued_user_id)
                .await
        })
    }
}

stubs! {
    "ApplicationIdentityProfile" => r#"
    async def update(
        self,
        *,
        username: str | None = None,
        data: ApplicationIdentityProfileData | Mapping[str, Any] | None = None,
        user_id: SnowflakeLike | None = None,
        provider_issued_user_id: str | None = None,
    ) -> ApplicationIdentityProfile: ...
"#
}
