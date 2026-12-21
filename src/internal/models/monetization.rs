//! Entitlement, SKU and Subscription Resources.

use crate::internal::macros::{api_model, child_model, flags, int_enum};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Snowflake, Timestamp};

/// The access of a user or guild to a premium offering of the app.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entitlement {
    /// The entitlement's ID.
    pub id: Snowflake,
    /// The ID of the SKU the entitlement gives access to.
    pub sku_id: Snowflake,
    /// The ID of the application the entitlement belongs to.
    pub application_id: Snowflake,
    /// The ID of the user who has access to the SKU.
    pub user_id: Option<Snowflake>,
    /// The type of the entitlement.
    #[serde(rename = "type")]
    pub kind: EntitlementType,
    /// Whether the entitlement was deleted.
    #[serde(default)]
    pub deleted: bool,
    /// When the entitlement starts to be valid.
    pub starts_at: Option<Timestamp>,
    /// When the entitlement stops being valid.
    pub ends_at: Option<Timestamp>,
    /// The ID of the guild that has access to the SKU.
    pub guild_id: Option<Snowflake>,
    /// Whether the entitlement was used, for consumable items.
    pub consumed: Option<bool>,
    /// The ID of the subscription the entitlement comes from.
    pub subscription_id: Option<Snowflake>,
}

int_enum! {
    /// The type of an entitlement.
    pub enum EntitlementType: u8 {
        /// The entitlement was purchased by the user.
        Purchase = 1,
        /// The entitlement is for a Nitro subscription.
        PremiumSubscription = 2,
        /// The entitlement was gifted by a developer.
        DeveloperGift = 3,
        /// The entitlement was purchased by a developer in the test mode of the application.
        TestModePurchase = 4,
        /// The entitlement was given while the SKU was free.
        FreePurchase = 5,
        /// The entitlement was gifted by another user.
        UserGift = 6,
        /// The entitlement was claimed for free by a user with Nitro.
        PremiumPurchase = 7,
        /// The entitlement was purchased as an app subscription.
        ApplicationSubscription = 8,
    }
}

int_enum! {
    /// The type of owner of a test entitlement.
    pub enum EntitlementOwnerType: u8 {
        /// The entitlement is given to a guild.
        Guild = 1,
        /// The entitlement is given to a user.
        User = 2,
    }
}

/// A premium offering of an app.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sku {
    /// The SKU's ID.
    pub id: Snowflake,
    /// The type of the SKU.
    #[serde(rename = "type")]
    pub kind: SkuType,
    /// The ID of the application the SKU belongs to.
    pub application_id: Snowflake,
    /// The name shown to users.
    pub name: String,
    /// The part of the URL made from the name.
    pub slug: String,
    /// The SKU's flags.
    #[serde(default)]
    pub flags: SkuFlags,
}

int_enum! {
    /// The type of a SKU.
    pub enum SkuType: u8 {
        /// The SKU is purchased once and is kept.
        Durable = 2,
        /// The SKU is purchased once and can be consumed.
        Consumable = 3,
        /// The SKU is a subscription.
        Subscription = 5,
        /// The group that is created by Discord for each subscription.
        SubscriptionGroup = 6,
    }
}

flags! {
    /// The flags of a SKU.
    pub struct SkuFlags: u64 as int {
        /// The SKU can be purchased.
        const AVAILABLE = 1 << 2;
        /// The subscription applies to every user in a guild.
        const GUILD_SUBSCRIPTION = 1 << 7;
        /// The subscription applies to a user in every guild.
        const USER_SUBSCRIPTION = 1 << 8;
    }
}

/// A subscription of a user to at least one SKU.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    /// The subscription's ID.
    pub id: Snowflake,
    /// The ID of the subscribed user.
    pub user_id: Snowflake,
    /// The IDs of the SKUs the user is subscribed to.
    #[serde(default)]
    pub sku_ids: Vec<Snowflake>,
    /// The IDs of the entitlements given by the subscription.
    #[serde(default)]
    pub entitlement_ids: Vec<Snowflake>,
    /// The IDs of the SKUs the user will be subscribed to when the subscription is renewed.
    pub renewal_sku_ids: Option<Vec<Snowflake>>,
    /// When the current period started.
    pub current_period_start: Timestamp,
    /// When the current period ends.
    pub current_period_end: Timestamp,
    /// The status of the subscription. Entitlements should be used to check whether a user has
    /// access.
    pub status: SubscriptionStatus,
    /// When the subscription was cancelled.
    pub canceled_at: Option<Timestamp>,
    /// The ISO 3166-1 code of the country of the payment method. This requires an OAuth2 scope.
    pub country: Option<String>,
}

int_enum! {
    /// The status of a subscription.
    pub enum SubscriptionStatus: u8 {
        /// The subscription is active and will be renewed.
        Active = 0,
        /// The subscription is inactive and is not charged.
        Inactive = 1,
        /// The subscription is active but will not be renewed.
        Ending = 2,
    }
}
