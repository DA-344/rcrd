//! Guild Scheduled Event Resource.

use std::collections::HashMap;

use crate::internal::macros::{attachable, child_model, int_enum};
use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};

use super::{Member, Snowflake, Timestamp, User};

/// An event that is planned in a guild.
#[apply(child_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildScheduledEvent {
    /// The scheduled event's ID.
    pub id: Snowflake,
    /// The ID of the guild the scheduled event belongs to.
    pub guild_id: Snowflake,
    /// The ID of the channel the event takes place in. External events do not have one.
    pub channel_id: Option<Snowflake>,
    /// The ID of the user who created the event. This is not set for events created before 25
    /// October 2021.
    pub creator_id: Option<Snowflake>,
    /// The event's name.
    pub name: String,
    /// The event's description.
    pub description: Option<String>,
    /// When the event starts.
    pub scheduled_start_time: Timestamp,
    /// When the event ends. This is always set for external events.
    pub scheduled_end_time: Option<Timestamp>,
    /// The event's privacy level.
    pub privacy_level: GuildScheduledEventPrivacyLevel,
    /// The event's status.
    pub status: GuildScheduledEventStatus,
    /// Where the event takes place.
    pub entity_type: GuildScheduledEventEntityType,
    /// The ID of the entity of the event, such as a stage.
    pub entity_id: Option<Snowflake>,
    /// Additional data about where the event takes place.
    pub entity_metadata: Option<GuildScheduledEventEntityMetadata>,
    /// The user who created the event.
    pub creator: Option<User>,
    /// The number of users subscribed to the event. This is only sent when it is requested.
    pub user_count: Option<u64>,
    /// The hash of the event's cover image.
    #[serde(rename = "image")]
    pub image_hash: Option<String>,
    /// How often the event repeats.
    pub recurrence_rule: Option<GuildScheduledEventRecurrenceRule>,
    /// The dates of a repeating event that were changed or cancelled.
    #[serde(
        default,
        rename = "guild_scheduled_event_exceptions",
        deserialize_with = "super::message::null_as_default"
    )]
    pub exceptions: Vec<GuildScheduledEventException>,
}

impl GuildScheduledEvent {
    /// Returns the URL of the event.
    pub fn url(&self) -> String {
        format!("https://discord.com/events/{}/{}", self.guild_id, self.id)
    }

    /// Returns the place of an external event.
    pub fn location(&self) -> Option<&str> {
        self.entity_metadata.as_ref()?.location.as_deref()
    }
}

int_enum! {
    /// The privacy level of a scheduled event.
    pub enum GuildScheduledEventPrivacyLevel: u8 {
        /// The event is only visible to guild members.
        GuildOnly = 2,
    }
}

int_enum! {
    /// The place of a scheduled event.
    pub enum GuildScheduledEventEntityType: u8 {
        /// The event takes place in a stage channel.
        StageInstance = 1,
        /// The event takes place in a voice channel.
        Voice = 2,
        /// The event takes place outside of Discord.
        External = 3,
    }
}

int_enum! {
    /// The status of a scheduled event. Events that are completed or cancelled can not be changed
    /// anymore.
    pub enum GuildScheduledEventStatus: u8 {
        /// The event has not started yet.
        Scheduled = 1,
        /// The event has started.
        Active = 2,
        /// The event is over.
        Completed = 3,
        /// The event was cancelled.
        Canceled = 4,
    }
}

/// Additional data about where a scheduled event takes place.
#[apply(attachable)]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GuildScheduledEventEntityMetadata {
    /// The place of an external event, up to 100 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

/// How often a scheduled event repeats. Discord only accepts some combinations of the fields.
#[apply(attachable)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuildScheduledEventRecurrenceRule {
    /// When the first event starts.
    pub start: Timestamp,
    /// When the event stops repeating. This can not be set by apps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Timestamp>,
    /// The unit of the interval.
    pub frequency: RecurrenceFrequency,
    /// The number of units between two events. A weekly event with an interval of 2 takes place
    /// every other week.
    pub interval: u32,
    /// The days of the week the event takes place on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_weekday: Option<Vec<RecurrenceWeekday>>,
    /// The days in specific weeks of the month the event takes place on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_n_weekday: Option<Vec<RecurrenceNWeekday>>,
    /// The months the event takes place in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_month: Option<Vec<RecurrenceMonth>>,
    /// The days of the month the event takes place on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_month_day: Option<Vec<u32>>,
    /// The days of the year the event takes place on, from 1 to 364. This can not be set by apps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_year_day: Option<Vec<u32>>,
    /// The number of times the event takes place. This can not be set by apps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

int_enum! {
    /// The unit of the interval of an event that repeats.
    pub enum RecurrenceFrequency: u8 {
        /// The event repeats every few years.
        Yearly = 0,
        /// The event repeats every few months.
        Monthly = 1,
        /// The event repeats every few weeks.
        Weekly = 2,
        /// The event repeats every few days.
        Daily = 3,
    }
}

int_enum! {
    /// A day of the week.
    pub enum RecurrenceWeekday: u8 {
        /// Monday.
        Monday = 0,
        /// Tuesday.
        Tuesday = 1,
        /// Wednesday.
        Wednesday = 2,
        /// Thursday.
        Thursday = 3,
        /// Friday.
        Friday = 4,
        /// Saturday.
        Saturday = 5,
        /// Sunday.
        Sunday = 6,
    }
}

/// A day in a specific week of the month.
#[apply(attachable)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecurrenceNWeekday {
    /// The week of the month, from 1 to 5.
    pub n: u8,
    /// The day of the week.
    pub day: RecurrenceWeekday,
}

int_enum! {
    /// A month.
    pub enum RecurrenceMonth: u8 {
        /// January.
        January = 1,
        /// February.
        February = 2,
        /// March.
        March = 3,
        /// April.
        April = 4,
        /// May.
        May = 5,
        /// June.
        June = 6,
        /// July.
        July = 7,
        /// August.
        August = 8,
        /// September.
        September = 9,
        /// October.
        October = 10,
        /// November.
        November = 11,
        /// December.
        December = 12,
    }
}

/// A user who is subscribed to a scheduled event, as returned when fetching them.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildScheduledEventSubscriber {
    /// The ID of the scheduled event.
    pub guild_scheduled_event_id: Snowflake,
    /// The ID of the exception the user is subscribed to, if it is only one date of the event.
    pub guild_scheduled_event_exception_id: Option<Snowflake>,
    /// The user.
    pub user: User,
    /// The member of the guild, if it was requested and the user is still in the guild.
    pub member: Option<Member>,
}

/// A single date of a repeating event that was changed or cancelled.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildScheduledEventException {
    /// The ID of the scheduled event.
    pub event_id: Snowflake,
    /// The exception's ID, which contains the original date.
    pub event_exception_id: Snowflake,
    /// The new start, or ``None`` if it was not changed.
    pub scheduled_start_time: Option<Timestamp>,
    /// The new end, or ``None`` if it was not changed.
    pub scheduled_end_time: Option<Timestamp>,
    /// Whether the event does not take place on this date.
    #[serde(default)]
    pub is_canceled: bool,
}

/// The numbers of users who are subscribed to a scheduled event.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildScheduledEventUserCounts {
    /// The number of users who are subscribed to the whole event.
    #[serde(rename = "guild_scheduled_event_count")]
    pub event_count: u64,
    /// The number of users who are subscribed to each exception, by its ID.
    #[serde(default, rename = "guild_scheduled_event_exception_counts")]
    pub exception_counts: HashMap<Snowflake, u64>,
}
