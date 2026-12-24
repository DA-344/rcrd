//! Guild Scheduled Event Resource endpoints.

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::models::{
    GuildScheduledEvent, GuildScheduledEventEntityMetadata, GuildScheduledEventEntityType,
    GuildScheduledEventException, GuildScheduledEventPrivacyLevel,
    GuildScheduledEventRecurrenceRule, GuildScheduledEventStatus, GuildScheduledEventSubscriber,
    GuildScheduledEventUserCounts, Snowflake, Timestamp,
};

/// The parameters used to create a scheduled event.
#[derive(Debug, Clone, Serialize)]
pub struct CreateGuildScheduledEvent {
    /// The ID of the channel, which is required unless the event is external.
    #[serde(skip_serializing_if = "is_none")]
    pub channel_id: Option<Snowflake>,
    /// The place of the event, which is required for external events.
    #[serde(skip_serializing_if = "is_none")]
    pub entity_metadata: Option<GuildScheduledEventEntityMetadata>,
    /// The name of the event.
    pub name: String,
    /// The privacy level of the event.
    pub privacy_level: GuildScheduledEventPrivacyLevel,
    /// When the event starts.
    pub scheduled_start_time: Timestamp,
    /// When the event ends, which is required for external events.
    #[serde(skip_serializing_if = "is_none")]
    pub scheduled_end_time: Option<Timestamp>,
    /// The description of the event.
    #[serde(skip_serializing_if = "is_none")]
    pub description: Option<String>,
    /// Where the event takes place.
    pub entity_type: GuildScheduledEventEntityType,
    /// The cover image, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub image: Option<String>,
    /// How often the event repeats.
    #[serde(skip_serializing_if = "is_none")]
    pub recurrence_rule: Option<GuildScheduledEventRecurrenceRule>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to edit a scheduled event.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyGuildScheduledEvent {
    /// The ID of the channel, which must be removed to make the event external.
    #[serde(skip_serializing_if = "is_none")]
    pub channel_id: Option<Option<Snowflake>>,
    /// The place of the event.
    #[serde(skip_serializing_if = "is_none")]
    pub entity_metadata: Option<Option<GuildScheduledEventEntityMetadata>>,
    /// The name of the event.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The privacy level of the event.
    #[serde(skip_serializing_if = "is_none")]
    pub privacy_level: Option<GuildScheduledEventPrivacyLevel>,
    /// When the event starts.
    #[serde(skip_serializing_if = "is_none")]
    pub scheduled_start_time: Option<Timestamp>,
    /// When the event ends.
    #[serde(skip_serializing_if = "is_none")]
    pub scheduled_end_time: Option<Option<Timestamp>>,
    /// The description of the event.
    #[serde(skip_serializing_if = "is_none")]
    pub description: Option<Option<String>>,
    /// Where the event takes place.
    #[serde(skip_serializing_if = "is_none")]
    pub entity_type: Option<GuildScheduledEventEntityType>,
    /// The status of the event.
    #[serde(skip_serializing_if = "is_none")]
    pub status: Option<GuildScheduledEventStatus>,
    /// The cover image, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub image: Option<Option<String>>,
    /// How often the event repeats.
    #[serde(skip_serializing_if = "is_none")]
    pub recurrence_rule: Option<Option<GuildScheduledEventRecurrenceRule>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to fetch the users subscribed to a scheduled event.
#[derive(Debug, Clone, Copy, Default)]
pub struct GetGuildScheduledEventUsers {
    /// The maximum number of users to return, up to 100.
    pub limit: Option<u8>,
    /// Whether to include the members of the users.
    pub with_member: Option<bool>,
    /// The ID users must come before.
    pub before: Option<Snowflake>,
    /// The ID users must come after.
    pub after: Option<Snowflake>,
}

/// The parameters used to change or cancel one date of a repeating event.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreateGuildScheduledEventException {
    /// When the event would start on this date.
    pub original_scheduled_start_time: Timestamp,
    /// The new start.
    #[serde(skip_serializing_if = "is_none")]
    pub scheduled_start_time: Option<Timestamp>,
    /// The new end.
    #[serde(skip_serializing_if = "is_none")]
    pub scheduled_end_time: Option<Timestamp>,
    /// Whether the event does not take place on this date.
    #[serde(skip_serializing_if = "is_none")]
    pub is_canceled: Option<bool>,
}

/// The parameters used to edit an exception of a repeating event.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyGuildScheduledEventException {
    /// The new start. ``Some(None)`` uses the original one.
    #[serde(skip_serializing_if = "is_none")]
    pub scheduled_start_time: Option<Option<Timestamp>>,
    /// The new end. ``Some(None)`` uses the original one.
    #[serde(skip_serializing_if = "is_none")]
    pub scheduled_end_time: Option<Option<Timestamp>>,
    /// Whether the event does not take place on this date.
    #[serde(skip_serializing_if = "is_none")]
    pub is_canceled: Option<bool>,
}

impl Http {
    /// Fetches the scheduled events of a guild.
    ///
    /// `GET /guilds/{guild.id}/scheduled-events`
    pub async fn list_guild_scheduled_events(
        &self,
        guild_id: Snowflake,
        with_user_count: bool,
    ) -> Result<Vec<GuildScheduledEvent>> {
        let request = Request::get(format!("/guilds/{guild_id}/scheduled-events"))
            .query("with_user_count", with_user_count);
        self.request(request).await
    }

    /// Fetches a scheduled event of a guild.
    ///
    /// `GET /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}`
    pub async fn get_guild_scheduled_event(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        with_user_count: bool,
    ) -> Result<GuildScheduledEvent> {
        let request = Request::get(format!("/guilds/{guild_id}/scheduled-events/{event_id}"))
            .query("with_user_count", with_user_count);
        self.request(request).await
    }

    /// Creates a scheduled event in a guild.
    ///
    /// `POST /guilds/{guild.id}/scheduled-events`
    pub async fn create_guild_scheduled_event(
        &self,
        guild_id: Snowflake,
        params: &CreateGuildScheduledEvent,
    ) -> Result<GuildScheduledEvent> {
        let request = Request::post(format!("/guilds/{guild_id}/scheduled-events"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Edits a scheduled event.
    ///
    /// `PATCH /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}`
    pub async fn modify_guild_scheduled_event(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        params: &ModifyGuildScheduledEvent,
    ) -> Result<GuildScheduledEvent> {
        let request = Request::patch(format!("/guilds/{guild_id}/scheduled-events/{event_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Deletes a scheduled event.
    ///
    /// `DELETE /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}`
    pub async fn delete_guild_scheduled_event(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
    ) -> Result<()> {
        self.request(Request::delete(format!(
            "/guilds/{guild_id}/scheduled-events/{event_id}"
        )))
        .await
    }

    /// Fetches the users subscribed to a scheduled event, ordered by their ID.
    ///
    /// `GET /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}/users`
    pub async fn get_guild_scheduled_event_users(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        params: &GetGuildScheduledEventUsers,
    ) -> Result<Vec<GuildScheduledEventSubscriber>> {
        let request = Request::get(format!(
            "/guilds/{guild_id}/scheduled-events/{event_id}/users"
        ))
        .query_opt("limit", params.limit)
        .query_opt("with_member", params.with_member)
        .query_opt("before", params.before)
        .query_opt("after", params.after);
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Changes or cancels one date of a repeating event.
    ///
    /// `POST /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}/exceptions`
    pub async fn create_guild_scheduled_event_exception(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        params: &CreateGuildScheduledEventException,
    ) -> Result<GuildScheduledEventException> {
        let path = format!("/guilds/{guild_id}/scheduled-events/{event_id}/exceptions");
        self.request(Request::post(path).json(params)?).await
    }

    /// Edits an exception of a repeating event.
    ///
    /// `PATCH /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}/exceptions/{exception.id}`
    pub async fn modify_guild_scheduled_event_exception(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        exception_id: Snowflake,
        params: &ModifyGuildScheduledEventException,
    ) -> Result<GuildScheduledEventException> {
        let path =
            format!("/guilds/{guild_id}/scheduled-events/{event_id}/exceptions/{exception_id}");
        self.request(Request::patch(path).json(params)?).await
    }

    /// Deletes an exception of a repeating event, so that its date is not changed anymore.
    ///
    /// `DELETE /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}/exceptions/{exception.id}`
    pub async fn delete_guild_scheduled_event_exception(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        exception_id: Snowflake,
    ) -> Result<()> {
        let path =
            format!("/guilds/{guild_id}/scheduled-events/{event_id}/exceptions/{exception_id}");
        self.request(Request::delete(path)).await
    }

    /// Fetches the users subscribed to an exception of a repeating event, ordered by their ID.
    ///
    /// `GET /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}/{exception.id}/users`
    pub async fn get_guild_scheduled_event_exception_users(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        exception_id: Snowflake,
        params: &GetGuildScheduledEventUsers,
    ) -> Result<Vec<GuildScheduledEventSubscriber>> {
        let request = Request::get(format!(
            "/guilds/{guild_id}/scheduled-events/{event_id}/{exception_id}/users"
        ))
        .query_opt("limit", params.limit)
        .query_opt("with_member", params.with_member)
        .query_opt("before", params.before)
        .query_opt("after", params.after);
        let users: Option<Vec<GuildScheduledEventSubscriber>> = self.request(request).await?;
        Ok(users.unwrap_or_default().in_guild(guild_id))
    }

    /// Counts the users subscribed to a scheduled event, and to some of its exceptions.
    ///
    /// `GET /guilds/{guild.id}/scheduled-events/{guild_scheduled_event.id}/users/counts`
    pub async fn count_guild_scheduled_event_users(
        &self,
        guild_id: Snowflake,
        event_id: Snowflake,
        exception_ids: &[Snowflake],
    ) -> Result<GuildScheduledEventUserCounts> {
        let mut request = Request::get(format!(
            "/guilds/{guild_id}/scheduled-events/{event_id}/users/counts"
        ));
        for id in exception_ids {
            request = request.query("guild_scheduled_event_exception_ids", id);
        }
        self.request(request).await
    }
}
