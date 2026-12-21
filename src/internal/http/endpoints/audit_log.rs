//! Audit Logs Resource endpoints.

use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::models::{AuditLog, AuditLogAction, Snowflake};

/// The filters used to fetch the audit log of a guild.
#[derive(Debug, Clone, Default)]
pub struct GetGuildAuditLog {
    /// The ID of the user who did the action.
    pub user_id: Option<Snowflake>,
    /// The type of the action.
    pub action_type: Option<AuditLogAction>,
    /// Entries must have a lower ID than this one. Newer entries come first.
    pub before: Option<Snowflake>,
    /// Entries must have a higher ID than this one. Older entries come first.
    pub after: Option<Snowflake>,
    /// The maximum number of entries to return, up to 100. The default is 50.
    pub limit: Option<u8>,
}

impl Http {
    /// Fetches the audit log of a guild.
    ///
    /// `GET /guilds/{guild.id}/audit-logs`
    pub async fn get_guild_audit_log(
        &self,
        guild_id: Snowflake,
        params: &GetGuildAuditLog,
    ) -> Result<AuditLog> {
        let request = Request::get(format!("/guilds/{guild_id}/audit-logs"))
            .query_opt("user_id", params.user_id)
            .query_opt("action_type", params.action_type.map(AuditLogAction::value))
            .query_opt("before", params.before)
            .query_opt("after", params.after)
            .query_opt("limit", params.limit);
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }
}
