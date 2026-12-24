//! Endpoints for the requests to join a guild.

use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{
    GuildJoinRequest, GuildJoinRequestStatus, GuildJoinRequests, Snowflake,
};

/// The parameters used to fetch the requests to join a guild.
#[derive(Debug, Clone, Default)]
pub struct GetGuildJoinRequests {
    /// The status of the requests.
    pub status: Option<GuildJoinRequestStatus>,
    /// The maximum number of requests to return, up to 100.
    pub limit: Option<u8>,
    /// The ID requests must come before.
    pub before: Option<Snowflake>,
    /// The ID requests must come after.
    pub after: Option<Snowflake>,
}

impl Http {
    /// Fetches the requests to join a guild.
    ///
    /// `GET /guilds/{guild.id}/requests`
    pub async fn get_guild_join_requests(
        &self,
        guild_id: Snowflake,
        params: &GetGuildJoinRequests,
    ) -> Result<GuildJoinRequests> {
        let request = Request::get(format!("/guilds/{guild_id}/requests"))
            .query_opt(
                "status",
                params.status.as_ref().map(GuildJoinRequestStatus::as_str),
            )
            .query_opt("limit", params.limit)
            .query_opt("before", params.before)
            .query_opt("after", params.after);
        self.request(request).await
    }

    /// Approves or rejects a request to join a guild.
    ///
    /// `PATCH /guilds/{guild.id}/requests/{request.id}`
    pub async fn action_guild_join_request(
        &self,
        guild_id: Snowflake,
        request_id: Snowflake,
        action: GuildJoinRequestStatus,
        rejection_reason: Option<&str>,
    ) -> Result<GuildJoinRequest> {
        let mut body = json_map!({ "action": action });
        if let Some(reason) = rejection_reason {
            body.insert("rejection_reason".into(), reason.into());
        }
        self.request(
            Request::patch(format!("/guilds/{guild_id}/requests/{request_id}")).json(&body)?,
        )
        .await
    }
}
