//! The requests to join a guild.

use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Snowflake, Timestamp, User};
use crate::internal::macros::{api_model, attachable, string_enum};

/// A request to join a guild, which members of the guild approve or reject.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildJoinRequest {
    /// The request's ID.
    pub id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The ID of the user who wants to join.
    pub user_id: Snowflake,
    /// The user who wants to join.
    pub user: Option<User>,
    /// The status of the request.
    #[serde(rename = "application_status")]
    pub status: Option<GuildJoinRequestStatus>,
    /// When the request was created.
    pub created_at: Option<Timestamp>,
    /// When the request was approved or rejected.
    pub reviewed_at: Option<Timestamp>,
    /// The user who approved or rejected the request.
    pub actioned_by_user: Option<User>,
    /// The reason why the request was rejected.
    pub rejection_reason: Option<String>,
    /// The answers of the user to the questions of the guild.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub form_responses: Vec<GuildJoinRequestAnswer>,
}

string_enum! {
    /// The status of a request to join a guild.
    pub enum GuildJoinRequestStatus {
        /// The user has not answered the questions yet.
        Started = "STARTED",
        /// The request waits for a decision.
        Submitted = "SUBMITTED",
        /// The request was rejected.
        Rejected = "REJECTED",
        /// The request was approved.
        Approved = "APPROVED",
    }
}

/// A question of a guild and the answer in a request to join it.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildJoinRequestAnswer {
    /// The type of the question.
    pub field_type: GuildJoinRequestFieldType,
    /// The text of the question.
    pub label: Option<String>,
    /// The description of the question.
    pub description: Option<String>,
    /// Whether the question must be answered.
    #[serde(default)]
    pub required: bool,
    /// The text shown while there is no answer.
    pub placeholder: Option<String>,
    /// The options of a multiple choice question.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub choices: Vec<String>,
    /// The rules that must be accepted.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub values: Vec<String>,
    /// The answer, which is a text, the index of the chosen option, or whether the rules were accepted.
    pub response: Option<Value>,
}

string_enum! {
    /// The type of a question in a request to join a guild.
    pub enum GuildJoinRequestFieldType {
        /// The user accepts the rules.
        Terms = "TERMS",
        /// The user writes a short text.
        TextInput = "TEXT_INPUT",
        /// The user writes a long text.
        Paragraph = "PARAGRAPH",
        /// The user chooses an option.
        MultipleChoice = "MULTIPLE_CHOICE",
    }
}

/// The requests to join a guild that were found.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildJoinRequests {
    /// The total number of requests with the status.
    #[serde(default, deserialize_with = "super::message::null_as_default")]
    pub total: u64,
    /// The requests.
    #[serde(
        rename = "guild_join_requests",
        default,
        deserialize_with = "super::message::null_as_default"
    )]
    pub requests: Vec<GuildJoinRequest>,
}
