//! The Python methods of entitlements and SKUs.

use pyo3::prelude::*;

use crate::internal::http::ListEntitlements;
use crate::internal::models::{Entitlement, Sku, Snowflake};
use crate::python::convert::awaitable;
use crate::python::http::PyHttp;
use crate::python::stubs::stubs;

#[pymethods]
impl Entitlement {
    /// |coro|
    ///
    /// Fetches the entitlement again.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the entitlement failed.
    ///
    /// Returns
    /// --------
    /// :class:`Entitlement`
    ///     The entitlement with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.refresh().await })
    }

    /// |coro|
    ///
    /// Marks the entitlement of a consumable item as used.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Consuming the entitlement failed.
    #[pyo3(name = "consume")]
    fn py_consume<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.consume().await })
    }

    /// |coro|
    ///
    /// Deletes the entitlement, which must be a test entitlement.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the entitlement failed.
    #[pyo3(name = "delete")]
    fn py_delete<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.delete().await })
    }
}

#[pymethods]
impl Sku {
    /// |coro|
    ///
    /// Creates an entitlement that is used to test the SKU.
    ///
    /// Parameters
    /// -----------
    /// owner_id: :class:`SnowflakeLike`
    ///     The ID of the owner. This is a guild for guild subscriptions, and a user for everything
    ///     else.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the entitlement failed.
    ///
    /// Returns
    /// --------
    /// :class:`Entitlement`
    ///     The created entitlement.
    #[pyo3(name = "create_test_entitlement", signature = (owner_id))]
    fn py_create_test_entitlement<'py>(
        &self,
        py: Python<'py>,
        owner_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(
            py,
            async move { object.create_test_entitlement(owner_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches the subscriptions of a user that contain the SKU.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// limit: :class:`int` | :data:`None`
    ///     The maximum number of subscriptions to return, up to 100.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the subscriptions must come before.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the subscriptions must come after.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the subscriptions failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Subscription`]
    ///     The user's subscriptions.
    #[pyo3(name = "fetch_subscriptions", signature = (user_id, *, limit = None, before = None, after = None))]
    fn py_fetch_subscriptions<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        limit: Option<u8>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .subscriptions(user_id)
                .maybe_limit(limit)
                .maybe_before(before)
                .maybe_after(after)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches a subscription that contains the SKU.
    ///
    /// Parameters
    /// -----------
    /// subscription_id: :class:`SnowflakeLike`
    ///     The ID of the subscription.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the subscription failed.
    ///
    /// Returns
    /// --------
    /// :class:`Subscription`
    ///     The requested subscription.
    #[pyo3(name = "fetch_subscription", signature = (subscription_id))]
    fn py_fetch_subscription<'py>(
        &self,
        py: Python<'py>,
        subscription_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object.fetch_subscription(subscription_id).await
        })
    }
}

#[pymethods]
impl PyHttp {
    /// |coro|
    ///
    /// Fetches the SKUs of the application.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the SKUs failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Sku`]
    ///     The application's SKUs.
    #[pyo3(name = "fetch_skus")]
    fn py_fetch_skus<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.0.clone();
        awaitable(py, async move { object.list_skus().await })
    }

    /// |coro|
    ///
    /// Fetches an entitlement of the application.
    ///
    /// Parameters
    /// -----------
    /// entitlement_id: :class:`SnowflakeLike`
    ///     The ID of the entitlement.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the entitlement failed.
    ///
    /// Returns
    /// --------
    /// :class:`Entitlement`
    ///     The requested entitlement.
    #[pyo3(name = "fetch_entitlement", signature = (entitlement_id))]
    fn py_fetch_entitlement<'py>(
        &self,
        py: Python<'py>,
        entitlement_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.0.clone();
        awaitable(
            py,
            async move { object.get_entitlement(entitlement_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches the entitlements of the application.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the user the entitlements belong to.
    /// guild_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the guild the entitlements belong to.
    /// sku_ids: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the SKUs of the entitlements.
    /// limit: :class:`int` | :data:`None`
    ///     The maximum number of entitlements to return, up to 100.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the entitlements must come before.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the entitlements must come after.
    /// exclude_ended: :class:`bool` | :data:`None`
    ///     Whether to leave out entitlements that have ended. They are included by default.
    /// exclude_deleted: :class:`bool` | :data:`None`
    ///     Whether to leave out entitlements that were deleted. They are left out by default.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the entitlements failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Entitlement`]
    ///     The application's entitlements.
    #[pyo3(name = "fetch_entitlements", signature = (*, user_id = None, guild_id = None, sku_ids = None, limit = None, before = None, after = None, exclude_ended = None, exclude_deleted = None))]
    fn py_fetch_entitlements<'py>(
        &self,
        py: Python<'py>,
        user_id: Option<Snowflake>,
        guild_id: Option<Snowflake>,
        sku_ids: Option<Vec<Snowflake>>,
        limit: Option<u8>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        exclude_ended: Option<bool>,
        exclude_deleted: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.0.clone();
        awaitable(py, async move {
            let params = ListEntitlements {
                user_id,
                guild_id,
                sku_ids: sku_ids.unwrap_or_default(),
                before,
                after,
                limit,
                exclude_ended,
                exclude_deleted,
            };
            object.list_entitlements(&params).await
        })
    }

    /// |coro|
    ///
    /// Fetches the soundboard sounds that everyone can use.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the sounds failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`SoundboardSound`]
    ///     The default sounds.
    #[pyo3(name = "fetch_default_soundboard_sounds")]
    fn py_fetch_default_soundboard_sounds<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.0.clone();
        awaitable(
            py,
            async move { object.list_default_soundboard_sounds().await },
        )
    }
}

stubs! {
    "Entitlement" => r#"
    async def refresh(self) -> Entitlement: ...
    async def consume(self) -> None: ...
    async def delete(self) -> None: ...
"#,
    "Sku" => r#"
    async def create_test_entitlement(self, owner_id: SnowflakeLike) -> Entitlement: ...
    async def fetch_subscriptions(self, user_id: SnowflakeLike, *, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None) -> list[Subscription]: ...
    async def fetch_subscription(self, subscription_id: SnowflakeLike) -> Subscription: ...
"#,
}
