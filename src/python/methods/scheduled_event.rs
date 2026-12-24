//! The Python methods of scheduled events.

use pyo3::prelude::*;

use super::member::TimestampArg;
use crate::internal::http::{
    CreateGuildScheduledEventException, GetGuildScheduledEventUsers,
    ModifyGuildScheduledEventException,
};
use crate::internal::models::{
    Guild, GuildScheduledEvent, GuildScheduledEventEntityType, GuildScheduledEventRecurrenceRule,
    GuildScheduledEventStatus, Snowflake,
};
use crate::python::convert::{Json, Maybe, awaitable, json, json_null};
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
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    /// Giving a location moves the event out of its channel,
    /// which also requires an end.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name.
    /// scheduled_start_time: :class:`str` | :class:`datetime.datetime`
    ///     When the event starts.
    /// scheduled_end_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     When the event ends. This is required for events at a location.
    /// description: :class:`str` | :data:`None`
    ///     The description of the event.
    /// channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the voice or stage channel the event takes place in.
    /// location: :class:`str`
    ///     The place of an event that does not take place in a channel, up to 100 characters.
    /// entity_type: :class:`GuildScheduledEventEntityType` | :class:`int`
    ///     Where the event takes place.
    /// status: :class:`GuildScheduledEventStatus` | :class:`int`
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
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), scheduled_start_time = Maybe(None), scheduled_end_time = Maybe(None), description = Maybe(None), channel_id = Maybe(None), location = Maybe(None), entity_type = Maybe(None), status = Maybe(None), image = Maybe(None), recurrence_rule = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        scheduled_start_time: Maybe<TimestampArg>,
        scheduled_end_time: Maybe<Option<TimestampArg>>,
        description: Maybe<Option<String>>,
        channel_id: Maybe<Option<Snowflake>>,
        location: Maybe<String>,
        entity_type: Maybe<GuildScheduledEventEntityType>,
        status: Maybe<GuildScheduledEventStatus>,
        image: Maybe<Option<String>>,
        recurrence_rule: Maybe<Option<Json<GuildScheduledEventRecurrenceRule>>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .edit()
                .maybe_name(name.0)
                .maybe_scheduled_start_time(scheduled_start_time.0.map(|time| time.0))
                .maybe_scheduled_end_time(scheduled_end_time.0.map(|time| time.map(|time| time.0)))
                .maybe_description(description.0)
                .maybe_channel_id(channel_id.0)
                .maybe_location(location.0)
                .maybe_entity_type(entity_type.0)
                .maybe_status(status.0)
                .maybe_image(image.0)
                .maybe_recurrence_rule(json_null(recurrence_rule))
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

#[pymethods]
impl GuildScheduledEvent {
    /// |coro|
    ///
    /// Changes or cancels one date of the event, which must repeat.
    ///
    /// Parameters
    /// -----------
    /// original_start_time: :class:`str` | :class:`datetime.datetime`
    ///     When the event would start on this date.
    /// start_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     The new start.
    /// end_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     The new end.
    /// is_canceled: :class:`bool` | :data:`None`
    ///     Whether the event does not take place on this date.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the exception failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEventException`
    ///     The created exception.
    #[pyo3(name = "create_exception", signature = (original_start_time, *, start_time = None, end_time = None, is_canceled = None))]
    fn py_create_exception<'py>(
        &self,
        py: Python<'py>,
        original_start_time: TimestampArg,
        start_time: Option<TimestampArg>,
        end_time: Option<TimestampArg>,
        is_canceled: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let event = self.clone();
        let params = CreateGuildScheduledEventException {
            original_scheduled_start_time: original_start_time.0,
            scheduled_start_time: start_time.map(|time| time.0),
            scheduled_end_time: end_time.map(|time| time.0),
            is_canceled,
        };
        awaitable(py, async move { event.create_exception(&params).await })
    }

    /// |coro|
    ///
    /// Edits an exception of the event.
    ///
    /// Only the given parameters are changed. :data:`None` uses the original time again.
    ///
    /// Parameters
    /// -----------
    /// exception_id: :class:`SnowflakeLike`
    ///     The ID of the exception, see :attr:`GuildScheduledEventException.event_exception_id`.
    /// start_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     The new start.
    /// end_time: :class:`str` | :class:`datetime.datetime` | :data:`None`
    ///     The new end.
    /// is_canceled: :class:`bool`
    ///     Whether the event does not take place on this date.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the exception failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEventException`
    ///     The edited exception.
    #[pyo3(name = "edit_exception", signature = (exception_id, *, start_time = Maybe(None), end_time = Maybe(None), is_canceled = Maybe(None)))]
    fn py_edit_exception<'py>(
        &self,
        py: Python<'py>,
        exception_id: Snowflake,
        start_time: Maybe<Option<TimestampArg>>,
        end_time: Maybe<Option<TimestampArg>>,
        is_canceled: Maybe<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let event = self.clone();
        let params = ModifyGuildScheduledEventException {
            scheduled_start_time: start_time.0.map(|time| time.map(|time| time.0)),
            scheduled_end_time: end_time.0.map(|time| time.map(|time| time.0)),
            is_canceled: is_canceled.0,
        };
        awaitable(py, async move {
            event.edit_exception(exception_id, &params).await
        })
    }

    /// |coro|
    ///
    /// Deletes an exception of the event, so that its date is not changed anymore.
    ///
    /// Parameters
    /// -----------
    /// exception_id: :class:`SnowflakeLike`
    ///     The ID of the exception, see :attr:`GuildScheduledEventException.event_exception_id`.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the exception failed.
    #[pyo3(name = "delete_exception")]
    fn py_delete_exception<'py>(
        &self,
        py: Python<'py>,
        exception_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let event = self.clone();

        awaitable(
            py,
            async move { event.delete_exception(exception_id).await },
        )
    }

    /// |coro|
    ///
    /// Fetches the users who are subscribed to an exception of the event, ordered by their ID.
    ///
    /// Parameters
    /// -----------
    /// exception_id: :class:`SnowflakeLike`
    ///     The ID of the exception, see :attr:`GuildScheduledEventException.event_exception_id`.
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
    #[pyo3(name = "fetch_exception_users", signature = (exception_id, *, limit = None, before = None, after = None, with_member = None))]
    fn py_fetch_exception_users<'py>(
        &self,
        py: Python<'py>,
        exception_id: Snowflake,
        limit: Option<u8>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        with_member: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let event = self.clone();
        let params = GetGuildScheduledEventUsers {
            limit,
            with_member,
            before,
            after,
        };
        awaitable(py, async move {
            event.exception_users(exception_id, &params).await
        })
    }

    /// |coro|
    ///
    /// Counts the users who are subscribed to the event, and to some of its exceptions.
    ///
    /// Parameters
    /// -----------
    /// exception_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the exceptions.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the numbers failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildScheduledEventUserCounts`
    ///     The numbers of users.
    #[pyo3(name = "fetch_user_counts", signature = (exception_ids = Vec::new()))]
    fn py_fetch_user_counts<'py>(
        &self,
        py: Python<'py>,
        exception_ids: Vec<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let event = self.clone();

        awaitable(py, async move { event.user_counts(&exception_ids).await })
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
    async def edit(self, *, name: str | Unset = UNSET, scheduled_start_time: str | datetime.datetime | Unset = UNSET, scheduled_end_time: str | datetime.datetime | None | Unset = UNSET, description: str | None | Unset = UNSET, channel_id: SnowflakeLike | None | Unset = UNSET, location: str | Unset = UNSET, entity_type: GuildScheduledEventEntityType | int | Unset = UNSET, status: GuildScheduledEventStatus | int | Unset = UNSET, image: str | None | Unset = UNSET, recurrence_rule: GuildScheduledEventRecurrenceRule | Mapping[str, Any] | None | Unset = UNSET, reason: str | None = None) -> GuildScheduledEvent: ...
    async def start(self, *, reason: str | None = None) -> GuildScheduledEvent: ...
    async def end(self, *, reason: str | None = None) -> GuildScheduledEvent: ...
    async def cancel(self, *, reason: str | None = None) -> GuildScheduledEvent: ...
    async def delete(self) -> None: ...
    async def fetch_users(self, *, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, with_member: bool | None = None) -> list[GuildScheduledEventSubscriber]: ...
    async def create_exception(self, original_start_time: str | datetime.datetime, *, start_time: str | datetime.datetime | None = None, end_time: str | datetime.datetime | None = None, is_canceled: bool | None = None) -> GuildScheduledEventException: ...
    async def edit_exception(self, exception_id: SnowflakeLike, *, start_time: str | datetime.datetime | None | Unset = UNSET, end_time: str | datetime.datetime | None | Unset = UNSET, is_canceled: bool | Unset = UNSET) -> GuildScheduledEventException: ...
    async def delete_exception(self, exception_id: SnowflakeLike) -> None: ...
    async def fetch_exception_users(self, exception_id: SnowflakeLike, *, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, with_member: bool | None = None) -> list[GuildScheduledEventSubscriber]: ...
    async def fetch_user_counts(self, exception_ids: Sequence[SnowflakeLike] = ()) -> GuildScheduledEventUserCounts: ...
"#,
}
