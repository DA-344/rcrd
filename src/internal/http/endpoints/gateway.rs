//! Get Gateway / Get Gateway Bot.

use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::macros::attachable;

/// The information needed to connect to the gateway.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayInfo {
    /// The URL.
    pub url: String,
}

/// The information needed to connect to the gateway as a bot.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayBotInfo {
    /// The URL.
    pub url: String,
    /// The recommended number of shards.
    pub shards: u32,
    /// The limit on starting new sessions.
    pub session_start_limit: SessionStartLimit,
}

/// The limit on how many sessions can be started.
#[apply(attachable)]
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SessionStartLimit {
    /// The total number of sessions that can be started per day.
    pub total: u32,
    /// The number of sessions that can still be started.
    pub remaining: u32,
    /// The time until the limit resets, in milliseconds.
    pub reset_after: u64,
    /// The number of identify commands allowed every 5 seconds.
    pub max_concurrency: u32,
}

impl Http {
    /// Fetches the gateway URL.
    ///
    /// `GET /gateway` (no authentication). Cache the URL.
    pub async fn get_gateway(&self) -> Result<GatewayInfo> {
        self.request(Request::get("/gateway").unauthenticated())
            .await
    }

    /// Fetches the gateway URL, along with the recommended number of shards and the session limits.
    ///
    /// `GET /gateway/bot`. Don't cache for long: shard count and limits change.
    pub async fn get_gateway_bot(&self) -> Result<GatewayBotInfo> {
        self.request(Request::get("/gateway/bot")).await
    }
}
