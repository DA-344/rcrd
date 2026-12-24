//! User Resource endpoints.

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::models::{Channel, Connection, Member, PartialGuild, Snowflake, User};

/// The parameters used to edit the current user.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyCurrentUser {
    /// The username.
    #[serde(skip_serializing_if = "is_none")]
    pub username: Option<String>,
    /// The avatar, as a data URI. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub avatar: Option<Option<String>>,
    /// The banner, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub banner: Option<Option<String>>,
}

/// The parameters used to fetch the guilds of the current user.
#[derive(Debug, Clone, Default)]
pub struct GetCurrentUserGuilds {
    /// Only return results whose ID comes before this one.
    pub before: Option<Snowflake>,
    /// Only return results whose ID comes after this one.
    pub after: Option<Snowflake>,
    /// The number of guilds to fetch, up to 200.
    pub limit: Option<u16>,
    /// The ID of the shard whose guilds are fetched.
    pub shard: Option<u32>,
    /// Whether to include the approximate member counts.
    pub with_counts: Option<bool>,
}

impl Http {
    /// Fetches the current user.
    ///
    /// `GET /users/@me`
    pub async fn get_current_user(&self) -> Result<User> {
        self.request(Request::get("/users/@me")).await
    }

    /// Fetches a user.
    ///
    /// `GET /users/{user.id}`
    pub async fn get_user(&self, user_id: Snowflake) -> Result<User> {
        self.request(Request::get(format!("/users/{user_id}")))
            .await
    }

    /// Edits the current user.
    ///
    /// `PATCH /users/@me`
    pub async fn modify_current_user(&self, params: &ModifyCurrentUser) -> Result<User> {
        self.request(Request::patch("/users/@me").json(params)?)
            .await
    }

    /// Fetches the guilds the current user is in.
    ///
    /// `GET /users/@me/guilds`
    pub async fn get_current_user_guilds(
        &self,
        params: &GetCurrentUserGuilds,
    ) -> Result<Vec<PartialGuild>> {
        let request = Request::get("/users/@me/guilds")
            .query_opt("before", params.before)
            .query_opt("after", params.after)
            .query_opt("limit", params.limit)
            .query_opt("shard", params.shard)
            .query_opt("with_counts", params.with_counts);
        self.request(request).await
    }

    /// Fetches the current user's member in a guild.
    ///
    /// `GET /users/@me/guilds/{guild.id}/member` (OAuth2 `guilds.members.read`).
    pub async fn get_current_user_guild_member(&self, guild_id: Snowflake) -> Result<Member> {
        self.request(Request::get(format!("/users/@me/guilds/{guild_id}/member")))
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Leaves a guild.
    ///
    /// `DELETE /users/@me/guilds/{guild.id}`
    pub async fn leave_guild(&self, guild_id: Snowflake) -> Result<()> {
        self.request(Request::delete(format!("/users/@me/guilds/{guild_id}")))
            .await
    }

    /// Opens a direct message with a user.
    ///
    /// `POST /users/@me/channels`: opens (or returns the existing) DM.
    pub async fn create_dm(&self, recipient_id: Snowflake) -> Result<Channel> {
        let body = crate::internal::macros::json_map!({ "recipient_id": recipient_id });
        self.request(
            Request::post("/users/@me/channels")
                .json(&body)?
                .retry(true),
        )
        .await
    }

    /// Fetches the accounts connected to the current user.
    ///
    /// `GET /users/@me/connections` (OAuth2 `connections`).
    pub async fn get_current_user_connections(&self) -> Result<Vec<Connection>> {
        self.request(Request::get("/users/@me/connections")).await
    }
}
