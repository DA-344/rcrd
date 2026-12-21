//! The Python methods of scheduled events.

use pyo3::prelude::*;

use super::member::TimestampArg;
use crate::internal::models::{
    Guild, GuildScheduledEvent, GuildScheduledEventEntityType, GuildScheduledEventRecurrenceRule,
    GuildScheduledEventStatus, Snowflake,
};
use crate::python::convert::{Json, awaitable, json};
use crate::python::stubs::stubs;

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Fetches the scheduled events of the guild, including their numbers of subscribed users.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the events failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`GuildScheduledEvent`]
    ///     The guild's scheduled events.
    #[pyo3(name = "fetch_scheduled_events")]
    fn py_fetch_scheduled_events<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.scheduled_events().await })
    }

    /// |coro|
    ///
    /// Fetches a scheduled event of the guild, including its number of subscribed users.
    ///
    /// Parameters
    /// -----------
    /// event_id: :class:`SnowflakeLike`
    ///     The ID of the event.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the event failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEvent`
    ///     The requested event.
    #[pyo3(name = "fetch_scheduled_event", signature = (event_id))]
    fn py_fetch_scheduled_event<'py>(
        &self,
        py: Python<'py>,
        event_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(
            py,
            async move { object.fetch_scheduled_event(event_id).await },
        )
    }

    /// |coro|
    ///
    /// Creates a scheduled event in the guild.
    ///
    /// The event takes place in a voice or stage channel, or at a location.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the event.
    /// scheduled_start_time: :class:`str` | :class:`datetime.datetime`
    ///     When the event starts.
    /// scheduled_end_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     When the event ends. This is required for events at a location.
    /// description: :class:`str` | :data:`None`
    ///     The description of the event.
    /// channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the voice or stage channel the event takes place in.
    /// location: :class:`str` | :data:`None`
    ///     The place of an event that does not take place in a channel, up to 100 characters.
    /// entity_type: :class:`GuildScheduledEventEntityType` | :class:`int` | :data:`None`
    ///     Where the event takes place. This is only required for stage channels.
    /// image: :class:`str` | :data:`None`
    ///     The cover image, as a data URI.
    /// recurrence_rule: :class:`GuildScheduledEventRecurrenceRule` | Mapping[:class:`str`, Any] | :data:`None`
    ///     How often the event repeats.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the event failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEvent`
    ///     The created event.
    #[pyo3(name = "create_scheduled_event", signature = (name, scheduled_start_time, *, scheduled_end_time = None, description = None, channel_id = None, location = None, entity_type = None, image = None, recurrence_rule = None, reason = None))]
    fn py_create_scheduled_event<'py>(
        &self,
        py: Python<'py>,
        name: String,
        scheduled_start_time: TimestampArg,
        scheduled_end_time: Option<TimestampArg>,
        description: Option<String>,
        channel_id: Option<Snowflake>,
        location: Option<String>,
        entity_type: Option<GuildScheduledEventEntityType>,
        image: Option<String>,
        recurrence_rule: Option<Json<GuildScheduledEventRecurrenceRule>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .create_scheduled_event(name, scheduled_start_time.0)
                .maybe_scheduled_end_time(scheduled_end_time.map(|time| time.0))
                .maybe_description(description)
                .maybe_channel_id(channel_id)
                .maybe_location(location)
                .maybe_entity_type(entity_type)
                .maybe_image(image)
                .maybe_recurrence_rule(json(recurrence_rule))
                .maybe_reason(reason)
                .await
        })
    }
}

#[pymethods]
impl GuildScheduledEvent {
    /// :class:`str`: The URL of the event.
    #[getter(url)]
    fn py_url(&self) -> String {
        self.url()
    }

    /// :class:`str` | :data:`None`: The place of an event that does not take place in a channel.
    #[getter(location)]
    fn py_location(&self) -> Option<&str> {
        self.location()
    }

    /// |coro|
    ///
    /// Fetches the event again, including its number of subscribed users.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the event failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEvent`
    ///     The event with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.refresh().await })
    }

    /// |coro|
    ///
    /// Edits the event.
    ///
    /// Only the given parameters are changed. Giving a location moves the event out of its channel,
    /// which also requires an end.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The new name.
    /// scheduled_start_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     When the event starts.
    /// scheduled_end_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     When the event ends. This is required for events at a location.
    /// description: :class:`str` | :data:`None`
    ///     The description of the event.
    /// channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the voice or stage channel the event takes place in.
    /// location: :class:`str` | :data:`None`
    ///     The place of an event that does not take place in a channel, up to 100 characters.
    /// entity_type: :class:`GuildScheduledEventEntityType` | :class:`int` | :data:`None`
    ///     Where the event takes place.
    /// status: :class:`GuildScheduledEventStatus` | :class:`int` | :data:`None`
    ///     The new status.
    /// image: :class:`str` | :data:`None`
    ///     The cover image, as a data URI.
    /// recurrence_rule: :class:`GuildScheduledEventRecurrenceRule` | Mapping[:class:`str`, Any] | :data:`None`
    ///     How often the event repeats.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the event failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEvent`
    ///     The edited event.
    #[pyo3(name = "edit", signature = (*, name = None, scheduled_start_time = None, scheduled_end_time = None, description = None, channel_id = None, location = None, entity_type = None, status = None, image = None, recurrence_rule = None, reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Option<String>,
        scheduled_start_time: Option<TimestampArg>,
        scheduled_end_time: Option<TimestampArg>,
        description: Option<String>,
        channel_id: Option<Snowflake>,
        location: Option<String>,
        entity_type: Option<GuildScheduledEventEntityType>,
        status: Option<GuildScheduledEventStatus>,
        image: Option<String>,
        recurrence_rule: Option<Json<GuildScheduledEventRecurrenceRule>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .edit()
                .maybe_name(name)
                .maybe_scheduled_start_time(scheduled_start_time.map(|time| time.0))
                .maybe_scheduled_end_time(scheduled_end_time.map(|time| time.0))
                .maybe_description(description)
                .maybe_channel_id(channel_id)
                .maybe_location(location)
                .maybe_entity_type(entity_type)
                .maybe_status(status)
                .maybe_image(image)
                .maybe_recurrence_rule(json(recurrence_rule))
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Starts the event.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Starting the event failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEvent`
    ///     The edited event.
    #[pyo3(name = "start", signature = (*, reason = None))]
    fn py_start<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.start().maybe_reason(reason).await })
    }

    /// |coro|
    ///
    /// Ends the event, which must have started.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Ending the event failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEvent`
    ///     The edited event.
    #[pyo3(name = "end", signature = (*, reason = None))]
    fn py_end<'py>(&self, py: Python<'py>, reason: Option<String>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.end().maybe_reason(reason).await })
    }

    /// |coro|
    ///
    /// Cancels the event, which must not have started.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Cancelling the event failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEvent`
    ///     The edited event.
    #[pyo3(name = "cancel", signature = (*, reason = None))]
    fn py_cancel<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(
            py,
            async move { object.cancel().maybe_reason(reason).await },
        )
    }

    /// |coro|
    ///
    /// Deletes the event.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the event failed.
    #[pyo3(name = "delete")]
    fn py_delete<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.delete().await })
    }

    /// |coro|
    ///
    /// Fetches the users who are subscribed to the event, ordered by their ID.
    ///
    /// Parameters
    /// -----------
    /// limit: :class:`int` | :data:`None`
    ///     The maximum number of users to return, up to 100.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the users must come before.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the users must come after.
    /// with_member: :class:`bool` | :data:`None`
    ///     Whether to include the members of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the users failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`GuildScheduledEventSubscriber`]
    ///     The subscribed users.
    #[pyo3(name = "fetch_users", signature = (*, limit = None, before = None, after = None, with_member = None))]
    fn py_fetch_users<'py>(
        &self,
        py: Python<'py>,
        limit: Option<u8>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        with_member: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .users()
                .maybe_limit(limit)
                .maybe_before(before)
                .maybe_after(after)
                .maybe_with_member(with_member)
                .await
        })
    }
}

stubs! {
    "Guild" => r#"
    async def fetch_scheduled_events(self) -> list[GuildScheduledEvent]: ...
    async def fetch_scheduled_event(self, event_id: SnowflakeLike) -> GuildScheduledEvent: ...
    async def create_scheduled_event(self, name: str, scheduled_start_time: str | datetime.datetime, *, scheduled_end_time: str | datetime.datetime | None = None, description: str | None = None, channel_id: SnowflakeLike | None = None, location: str | None = None, entity_type: GuildScheduledEventEntityType | int | None = None, image: str | None = None, recurrence_rule: GuildScheduledEventRecurrenceRule | Mapping[str, Any] | None = None, reason: str | None = None) -> GuildScheduledEvent: ...
"#,
    "GuildScheduledEvent" => r#"
    @property
    def url(self) -> str: ...
    @property
    def location(self) -> str | None: ...
    async def refresh(self) -> GuildScheduledEvent: ...
    async def edit(self, *, name: str | None = None, scheduled_start_time: str | datetime.datetime | None = None, scheduled_end_time: str | datetime.datetime | None = None, description: str | None = None, channel_id: SnowflakeLike | None = None, location: str | None = None, entity_type: GuildScheduledEventEntityType | int | None = None, status: GuildScheduledEventStatus | int | None = None, image: str | None = None, recurrence_rule: GuildScheduledEventRecurrenceRule | Mapping[str, Any] | None = None, reason: str | None = None) -> GuildScheduledEvent: ...
    async def start(self, *, reason: str | None = None) -> GuildScheduledEvent: ...
    async def end(self, *, reason: str | None = None) -> GuildScheduledEvent: ...
    async def cancel(self, *, reason: str | None = None) -> GuildScheduledEvent: ...
    async def delete(self) -> None: ...
    async def fetch_users(self, *, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, with_member: bool | None = None) -> list[GuildScheduledEventSubscriber]: ...
"#,
}
