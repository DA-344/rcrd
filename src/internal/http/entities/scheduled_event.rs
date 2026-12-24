//! The methods of scheduled events.

use bon::bon;

use crate::internal::error::Result;
use crate::internal::http::{
    CreateGuildScheduledEventException, GetGuildScheduledEventUsers, ModifyGuildScheduledEvent,
    ModifyGuildScheduledEventException,
};
use crate::internal::models::{
    GuildScheduledEvent, GuildScheduledEventEntityMetadata, GuildScheduledEventEntityType,
    GuildScheduledEventException, GuildScheduledEventRecurrenceRule, GuildScheduledEventStatus,
    GuildScheduledEventSubscriber, GuildScheduledEventUserCounts, Snowflake, Timestamp,
};

impl GuildScheduledEvent {
    /// Changes or cancels one date of the event, which must repeat.
    pub async fn create_exception(
        &self,
        params: &CreateGuildScheduledEventException,
    ) -> Result<GuildScheduledEventException> {
        self.http()?
            .create_guild_scheduled_event_exception(self.guild_id, self.id, params)
            .await
    }

    /// Edits an exception of the event.
    pub async fn edit_exception(
        &self,
        exception_id: Snowflake,
        params: &ModifyGuildScheduledEventException,
    ) -> Result<GuildScheduledEventException> {
        self.http()?
            .modify_guild_scheduled_event_exception(self.guild_id, self.id, exception_id, params)
            .await
    }

    /// Deletes an exception of the event, so that its date is not changed anymore.
    pub async fn delete_exception(&self, exception_id: Snowflake) -> Result<()> {
        self.http()?
            .delete_guild_scheduled_event_exception(self.guild_id, self.id, exception_id)
            .await
    }

    /// Fetches up to 100 users who are subscribed to an exception of the event.
    pub async fn exception_users(
        &self,
        exception_id: Snowflake,
        params: &GetGuildScheduledEventUsers,
    ) -> Result<Vec<GuildScheduledEventSubscriber>> {
        self.http()?
            .get_guild_scheduled_event_exception_users(self.guild_id, self.id, exception_id, params)
            .await
    }

    /// Counts the users who are subscribed to the event, and to some of its exceptions.
    pub async fn user_counts(
        &self,
        exception_ids: &[Snowflake],
    ) -> Result<GuildScheduledEventUserCounts> {
        self.http()?
            .count_guild_scheduled_event_users(self.guild_id, self.id, exception_ids)
            .await
    }

    /// Fetches the event again, including the number of subscribed users.
    pub async fn refresh(&self) -> Result<GuildScheduledEvent> {
        self.http()?
            .get_guild_scheduled_event(self.guild_id, self.id, true)
            .await
    }

    /// Deletes the event.
    pub async fn delete(&self) -> Result<()> {
        self.http()?
            .delete_guild_scheduled_event(self.guild_id, self.id)
            .await
    }

    async fn set_status(
        &self,
        status: GuildScheduledEventStatus,
        reason: Option<String>,
    ) -> Result<GuildScheduledEvent> {
        self.edit().status(status).maybe_reason(reason).await
    }
}

#[bon]
impl GuildScheduledEvent {
    /// Edits the event. Only the given parameters are changed.
    ///
    /// Giving a location makes the event external, which also requires an end.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        #[builder(into)] description: Option<Option<String>>,
        channel_id: Option<Option<Snowflake>>,
        #[builder(into)] location: Option<String>,
        #[builder(into)] scheduled_start_time: Option<Timestamp>,
        #[builder(into)] scheduled_end_time: Option<Option<Timestamp>>,
        entity_type: Option<GuildScheduledEventEntityType>,
        status: Option<GuildScheduledEventStatus>,
        /// The cover image, as a data URI.
        #[builder(into)]
        image: Option<Option<String>>,
        recurrence_rule: Option<Option<GuildScheduledEventRecurrenceRule>>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<GuildScheduledEvent> {
        let mut params = ModifyGuildScheduledEvent {
            name,
            description,
            channel_id,
            scheduled_start_time,
            scheduled_end_time,
            entity_type,
            status,
            image,
            recurrence_rule,
            reason,
            ..Default::default()
        };
        if let Some(location) = location {
            params.entity_type = entity_type.or(Some(GuildScheduledEventEntityType::External));
            params.channel_id = channel_id.or(Some(None));
            params.entity_metadata = Some(Some(GuildScheduledEventEntityMetadata {
                location: Some(location),
            }));
        }
        self.http()?
            .modify_guild_scheduled_event(self.guild_id, self.id, &params)
            .await
    }

    /// Starts the event.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn start(
        &self,
        #[builder(into)] reason: Option<String>,
    ) -> Result<GuildScheduledEvent> {
        self.set_status(GuildScheduledEventStatus::Active, reason)
            .await
    }

    /// Ends the event, which must have started.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn end(
        &self,
        #[builder(into)] reason: Option<String>,
    ) -> Result<GuildScheduledEvent> {
        self.set_status(GuildScheduledEventStatus::Completed, reason)
            .await
    }

    /// Cancels the event, which must not have started.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn cancel(
        &self,
        #[builder(into)] reason: Option<String>,
    ) -> Result<GuildScheduledEvent> {
        self.set_status(GuildScheduledEventStatus::Canceled, reason)
            .await
    }

    /// Fetches up to 100 users who are subscribed to the event, ordered by their ID.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn users(
        &self,
        limit: Option<u8>,
        with_member: Option<bool>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
    ) -> Result<Vec<GuildScheduledEventSubscriber>> {
        let params = GetGuildScheduledEventUsers {
            limit,
            with_member,
            before,
            after,
        };
        self.http()?
            .get_guild_scheduled_event_users(self.guild_id, self.id, &params)
            .await
    }
}
