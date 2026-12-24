//! The methods of requests to join a guild.

use crate::internal::error::Result;
use crate::internal::models::{GuildJoinRequest, GuildJoinRequestStatus};

impl GuildJoinRequest {
    /// Approves the request.
    pub async fn approve(&self) -> Result<GuildJoinRequest> {
        self.http()?
            .action_guild_join_request(
                self.guild_id,
                self.id,
                GuildJoinRequestStatus::Approved,
                None,
            )
            .await
    }

    /// Rejects the request.
    pub async fn reject(&self, reason: Option<&str>) -> Result<GuildJoinRequest> {
        self.http()?
            .action_guild_join_request(
                self.guild_id,
                self.id,
                GuildJoinRequestStatus::Rejected,
                reason,
            )
            .await
    }
}
