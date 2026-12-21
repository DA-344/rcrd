//! The methods of entitlements and SKUs.

use bon::bon;

use crate::internal::error::Result;
use crate::internal::http::ListSkuSubscriptions;
use crate::internal::models::{
    Entitlement, EntitlementOwnerType, Sku, SkuFlags, Snowflake, Subscription,
};

impl Entitlement {
    /// Fetches the entitlement again.
    pub async fn refresh(&self) -> Result<Entitlement> {
        self.http()?.get_entitlement(self.id).await
    }

    /// Marks the entitlement of a consumable item as used.
    pub async fn consume(&self) -> Result<()> {
        self.http()?.consume_entitlement(self.id).await
    }

    /// Deletes the entitlement, which must be a test entitlement.
    pub async fn delete(&self) -> Result<()> {
        self.http()?.delete_test_entitlement(self.id).await
    }
}

impl Sku {
    /// Creates an entitlement that is used to test the SKU. The owner is a guild for guild
    /// subscriptions, and a user for everything else.
    pub async fn create_test_entitlement(&self, owner_id: Snowflake) -> Result<Entitlement> {
        let owner_type = if self.flags.contains(SkuFlags::GUILD_SUBSCRIPTION) {
            EntitlementOwnerType::Guild
        } else {
            EntitlementOwnerType::User
        };
        self.http()?
            .create_test_entitlement(self.id, owner_id, owner_type)
            .await
    }

    /// Fetches a subscription that contains the SKU.
    pub async fn fetch_subscription(&self, subscription_id: Snowflake) -> Result<Subscription> {
        self.http()?
            .get_sku_subscription(self.id, subscription_id)
            .await
    }
}

#[bon]
impl Sku {
    /// Fetches the subscriptions of a user that contain the SKU.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn subscriptions(
        &self,
        #[builder(start_fn)] user_id: Snowflake,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        /// The maximum number of subscriptions to return, up to 100. The default is 50.
        limit: Option<u8>,
    ) -> Result<Vec<Subscription>> {
        let params = ListSkuSubscriptions {
            before,
            after,
            limit,
            user_id: Some(user_id),
        };
        self.http()?.list_sku_subscriptions(self.id, &params).await
    }
}
