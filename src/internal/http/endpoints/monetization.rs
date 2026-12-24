//! Entitlement, SKU and Subscription Resource endpoints.

use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{Entitlement, EntitlementOwnerType, Sku, Snowflake, Subscription};

/// The filters used to fetch the entitlements of the application.
#[derive(Debug, Clone, Default)]
pub struct ListEntitlements {
    /// The ID of the user the entitlements belong to.
    pub user_id: Option<Snowflake>,
    /// The IDs of the SKUs of the entitlements. Every SKU is included if this is empty.
    pub sku_ids: Vec<Snowflake>,
    /// The ID entitlements must come before.
    pub before: Option<Snowflake>,
    /// The ID entitlements must come after.
    pub after: Option<Snowflake>,
    /// The maximum number of entitlements to return, up to 100.
    pub limit: Option<u8>,
    /// The ID of the guild the entitlements belong to.
    pub guild_id: Option<Snowflake>,
    /// Whether to leave out entitlements that have ended. They are included by default.
    pub exclude_ended: Option<bool>,
    /// Whether to leave out entitlements that were deleted. They are left out by default.
    pub exclude_deleted: Option<bool>,
}

/// The parameters used to fetch the subscriptions of a SKU.
#[derive(Debug, Clone, Copy, Default)]
pub struct ListSkuSubscriptions {
    /// The ID subscriptions must come before.
    pub before: Option<Snowflake>,
    /// The ID subscriptions must come after.
    pub after: Option<Snowflake>,
    /// The maximum number of subscriptions to return, up to 100. The default is 50.
    pub limit: Option<u8>,
    /// The ID of the subscribed user. This is required unless an OAuth2 token is used.
    pub user_id: Option<Snowflake>,
}

impl Http {
    /// Fetches the entitlements of the application.
    ///
    /// `GET /applications/{application.id}/entitlements`
    pub async fn list_entitlements(&self, params: &ListEntitlements) -> Result<Vec<Entitlement>> {
        let application_id = self.application_id().await?;
        let sku_ids = params.sku_ids.iter().map(ToString::to_string);
        let sku_ids = sku_ids.collect::<Vec<_>>().join(",");
        let request = Request::get(format!("/applications/{application_id}/entitlements"))
            .query_opt("user_id", params.user_id)
            .query_opt("sku_ids", (!sku_ids.is_empty()).then_some(sku_ids))
            .query_opt("before", params.before)
            .query_opt("after", params.after)
            .query_opt("limit", params.limit)
            .query_opt("guild_id", params.guild_id)
            .query_opt("exclude_ended", params.exclude_ended)
            .query_opt("exclude_deleted", params.exclude_deleted);
        self.request(request).await
    }

    /// Fetches an entitlement of the application.
    ///
    /// `GET /applications/{application.id}/entitlements/{entitlement.id}`
    pub async fn get_entitlement(&self, entitlement_id: Snowflake) -> Result<Entitlement> {
        let application_id = self.application_id().await?;
        self.request(Request::get(format!(
            "/applications/{application_id}/entitlements/{entitlement_id}"
        )))
        .await
    }

    /// Marks an entitlement of a consumable item as used.
    ///
    /// `POST /applications/{application.id}/entitlements/{entitlement.id}/consume`
    pub async fn consume_entitlement(&self, entitlement_id: Snowflake) -> Result<()> {
        let application_id = self.application_id().await?;
        self.request(Request::post(format!(
            "/applications/{application_id}/entitlements/{entitlement_id}/consume"
        )))
        .await
    }

    /// Creates an entitlement that is used to test a SKU. It does not have a start or end.
    ///
    /// `POST /applications/{application.id}/entitlements`
    pub async fn create_test_entitlement(
        &self,
        sku_id: Snowflake,
        owner_id: Snowflake,
        owner_type: EntitlementOwnerType,
    ) -> Result<Entitlement> {
        let application_id = self.application_id().await?;
        let body = json_map!({
            "sku_id": sku_id, "owner_id": owner_id, "owner_type": owner_type
        });
        let request =
            Request::post(format!("/applications/{application_id}/entitlements")).json(&body)?;
        self.request(request).await
    }

    /// Deletes a test entitlement.
    ///
    /// `DELETE /applications/{application.id}/entitlements/{entitlement.id}`
    pub async fn delete_test_entitlement(&self, entitlement_id: Snowflake) -> Result<()> {
        let application_id = self.application_id().await?;
        self.request(Request::delete(format!(
            "/applications/{application_id}/entitlements/{entitlement_id}"
        )))
        .await
    }

    /// Fetches the SKUs of the application.
    ///
    /// `GET /applications/{application.id}/skus`
    pub async fn list_skus(&self) -> Result<Vec<Sku>> {
        let application_id = self.application_id().await?;
        self.request(Request::get(format!("/applications/{application_id}/skus")))
            .await
    }

    /// Fetches the subscriptions that contain a SKU.
    ///
    /// `GET /skus/{sku.id}/subscriptions`
    pub async fn list_sku_subscriptions(
        &self,
        sku_id: Snowflake,
        params: &ListSkuSubscriptions,
    ) -> Result<Vec<Subscription>> {
        let request = Request::get(format!("/skus/{sku_id}/subscriptions"))
            .query_opt("before", params.before)
            .query_opt("after", params.after)
            .query_opt("limit", params.limit)
            .query_opt("user_id", params.user_id);
        self.request(request).await
    }

    /// Fetches a subscription that contains a SKU.
    ///
    /// `GET /skus/{sku.id}/subscriptions/{subscription.id}`
    pub async fn get_sku_subscription(
        &self,
        sku_id: Snowflake,
        subscription_id: Snowflake,
    ) -> Result<Subscription> {
        self.request(Request::get(format!(
            "/skus/{sku_id}/subscriptions/{subscription_id}"
        )))
        .await
    }

    /// Fetches the entitlements of the user for an application. This needs an access token with the scope ``applications.entitlements``.
    ///
    /// `GET /users/@me/applications/{application.id}/entitlements`
    pub async fn list_current_user_entitlements(
        &self,
        application_id: Snowflake,
        sku_ids: &[Snowflake],
        exclude_consumed: Option<bool>,
    ) -> Result<Vec<Entitlement>> {
        let mut request = Request::get(format!(
            "/users/@me/applications/{application_id}/entitlements"
        ))
        .query_opt("exclude_consumed", exclude_consumed);
        for id in sku_ids {
            request = request.query("sku_ids", id);
        }
        self.request(request).await
    }
}
