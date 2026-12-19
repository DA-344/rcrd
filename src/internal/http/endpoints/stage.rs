//! Stage Instance Resource endpoints.

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::models::{Snowflake, StageInstance, StagePrivacyLevel};

/// The parameters used to start a stage.
#[derive(Debug, Clone, Serialize)]
pub struct CreateStageInstance {
    /// The ID of the channel.
    pub channel_id: Snowflake,
    /// The topic of the stage, up to 120 characters.
    pub topic: String,
    /// The privacy level of the stage.
    #[serde(skip_serializing_if = "is_none")]
    pub privacy_level: Option<StagePrivacyLevel>,
    /// Whether to notify everyone in the guild that the stage has started.
    #[serde(skip_serializing_if = "is_none")]
    pub send_start_notification: Option<bool>,
    /// The ID of the guild scheduled event.
    #[serde(skip_serializing_if = "is_none")]
    pub guild_scheduled_event_id: Option<Snowflake>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

impl Http {
    /// Starts a stage in a stage channel.
    ///
    /// `POST /stage-instances`
    pub async fn create_stage_instance(
        &self,
        params: &CreateStageInstance,
    ) -> Result<StageInstance> {
        self.request(
            Request::post("/stage-instances")
                .json(params)?
                .reason(params.reason.clone()),
        )
        .await
    }

    /// Fetches the stage of a stage channel.
    ///
    /// `GET /stage-instances/{channel.id}`
    pub async fn get_stage_instance(&self, channel_id: Snowflake) -> Result<StageInstance> {
        self.request(Request::get(format!("/stage-instances/{channel_id}")))
            .await
    }

    /// Edits the stage of a stage channel.
    ///
    /// `PATCH /stage-instances/{channel.id}`
    pub async fn modify_stage_instance(
        &self,
        channel_id: Snowflake,
        topic: Option<&str>,
        privacy_level: Option<StagePrivacyLevel>,
        reason: Option<&str>,
    ) -> Result<StageInstance> {
        let mut body = serde_json::Map::new();
        if let Some(topic) = topic {
            body.insert("topic".into(), topic.into());
        }
        if let Some(level) = privacy_level {
            body.insert("privacy_level".into(), level.value().into());
        }
        let request = Request::patch(format!("/stage-instances/{channel_id}"))
            .json(&body)?
            .reason(reason);
        self.request(request).await
    }

    /// Ends the stage of a stage channel.
    ///
    /// `DELETE /stage-instances/{channel.id}`
    pub async fn delete_stage_instance(
        &self,
        channel_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        self.request(Request::delete(format!("/stage-instances/{channel_id}")).reason(reason))
            .await
    }
}
