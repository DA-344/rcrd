//! Voice Resource endpoints (voice states and regions). Joining voice is done
//! over the gateway, see `DiscordClient::join_voice`.

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::models::{Snowflake, Timestamp, VoiceRegion, VoiceState};

/// The parameters used to edit the current user's voice state in a stage channel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyCurrentUserVoiceState {
    /// The ID of the channel.
    #[serde(skip_serializing_if = "is_none")]
    pub channel_id: Option<Snowflake>,
    /// Whether the user is not allowed to speak.
    #[serde(skip_serializing_if = "is_none")]
    pub suppress: Option<bool>,
    /// When the user requested to speak. ``Some(None)`` withdraws the request.
    #[serde(skip_serializing_if = "is_none")]
    pub request_to_speak_timestamp: Option<Option<Timestamp>>,
}

impl Http {
    /// Fetches the available voice regions.
    ///
    /// `GET /voice/regions`
    pub async fn list_voice_regions(&self) -> Result<Vec<VoiceRegion>> {
        self.request(Request::get("/voice/regions")).await
    }

    /// Fetches the voice state of the current user.
    ///
    /// `GET /guilds/{guild.id}/voice-states/@me`
    pub async fn get_current_user_voice_state(&self, guild_id: Snowflake) -> Result<VoiceState> {
        self.request(Request::get(format!("/guilds/{guild_id}/voice-states/@me")))
            .await
    }

    /// Fetches the voice state of a user.
    ///
    /// `GET /guilds/{guild.id}/voice-states/{user.id}`
    pub async fn get_user_voice_state(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
    ) -> Result<VoiceState> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/voice-states/{user_id}"
        )))
        .await
    }

    /// Edits the voice state of the current user.
    ///
    /// `PATCH /guilds/{guild.id}/voice-states/@me`
    pub async fn modify_current_user_voice_state(
        &self,
        guild_id: Snowflake,
        params: &ModifyCurrentUserVoiceState,
    ) -> Result<()> {
        self.request(Request::patch(format!("/guilds/{guild_id}/voice-states/@me")).json(params)?)
            .await
    }

    /// Edits the voice state of a user.
    ///
    /// `PATCH /guilds/{guild.id}/voice-states/{user.id}`
    pub async fn modify_user_voice_state(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        channel_id: Snowflake,
        suppress: Option<bool>,
    ) -> Result<()> {
        let mut body = crate::internal::macros::json_map!({ "channel_id": channel_id });
        if let Some(suppress) = suppress {
            body.insert("suppress".into(), suppress.into());
        }
        self.request(
            Request::patch(format!("/guilds/{guild_id}/voice-states/{user_id}")).json(&body)?,
        )
        .await
    }
}
