//! Auto Moderation Resource endpoints.

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::models::{
    AutoModerationAction, AutoModerationEventType, AutoModerationRule,
    AutoModerationTriggerMetadata, AutoModerationTriggerType, Snowflake,
};

/// The parameters used to create an auto moderation rule.
#[derive(Debug, Clone, Serialize)]
pub struct CreateAutoModerationRule {
    /// The name of the rule.
    pub name: String,
    /// What the rule checks.
    pub event_type: AutoModerationEventType,
    /// The type of content that triggers the rule.
    pub trigger_type: AutoModerationTriggerType,
    /// The settings of the trigger. Spam triggers do not have any.
    #[serde(skip_serializing_if = "is_none")]
    pub trigger_metadata: Option<AutoModerationTriggerMetadata>,
    /// The actions that are taken when the rule is triggered.
    pub actions: Vec<AutoModerationAction>,
    /// Whether the rule is enabled. It is disabled by default.
    #[serde(skip_serializing_if = "is_none")]
    pub enabled: Option<bool>,
    /// The IDs of the roles that are not affected by the rule, up to 20.
    #[serde(skip_serializing_if = "is_none")]
    pub exempt_roles: Option<Vec<Snowflake>>,
    /// The IDs of the channels that are not affected by the rule, up to 50.
    #[serde(skip_serializing_if = "is_none")]
    pub exempt_channels: Option<Vec<Snowflake>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to edit an auto moderation rule.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyAutoModerationRule {
    /// The name of the rule.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// What the rule checks.
    #[serde(skip_serializing_if = "is_none")]
    pub event_type: Option<AutoModerationEventType>,
    /// The settings of the trigger. The type of the trigger can not be changed.
    #[serde(skip_serializing_if = "is_none")]
    pub trigger_metadata: Option<AutoModerationTriggerMetadata>,
    /// The actions that are taken when the rule is triggered.
    #[serde(skip_serializing_if = "is_none")]
    pub actions: Option<Vec<AutoModerationAction>>,
    /// Whether the rule is enabled.
    #[serde(skip_serializing_if = "is_none")]
    pub enabled: Option<bool>,
    /// The IDs of the roles that are not affected by the rule, up to 20.
    #[serde(skip_serializing_if = "is_none")]
    pub exempt_roles: Option<Vec<Snowflake>>,
    /// The IDs of the channels that are not affected by the rule, up to 50.
    #[serde(skip_serializing_if = "is_none")]
    pub exempt_channels: Option<Vec<Snowflake>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

impl Http {
    /// Fetches the auto moderation rules of a guild.
    ///
    /// `GET /guilds/{guild.id}/auto-moderation/rules`
    pub async fn list_auto_moderation_rules(
        &self,
        guild_id: Snowflake,
    ) -> Result<Vec<AutoModerationRule>> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/auto-moderation/rules"
        )))
        .await
    }

    /// Fetches an auto moderation rule of a guild.
    ///
    /// `GET /guilds/{guild.id}/auto-moderation/rules/{auto_moderation_rule.id}`
    pub async fn get_auto_moderation_rule(
        &self,
        guild_id: Snowflake,
        rule_id: Snowflake,
    ) -> Result<AutoModerationRule> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/auto-moderation/rules/{rule_id}"
        )))
        .await
    }

    /// Creates an auto moderation rule in a guild.
    ///
    /// `POST /guilds/{guild.id}/auto-moderation/rules`
    pub async fn create_auto_moderation_rule(
        &self,
        guild_id: Snowflake,
        params: &CreateAutoModerationRule,
    ) -> Result<AutoModerationRule> {
        let request = Request::post(format!("/guilds/{guild_id}/auto-moderation/rules"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Edits an auto moderation rule.
    ///
    /// `PATCH /guilds/{guild.id}/auto-moderation/rules/{auto_moderation_rule.id}`
    pub async fn modify_auto_moderation_rule(
        &self,
        guild_id: Snowflake,
        rule_id: Snowflake,
        params: &ModifyAutoModerationRule,
    ) -> Result<AutoModerationRule> {
        let request = Request::patch(format!(
            "/guilds/{guild_id}/auto-moderation/rules/{rule_id}"
        ))
        .json(params)?
        .reason(params.reason.clone());
        self.request(request).await
    }

    /// Deletes an auto moderation rule.
    ///
    /// `DELETE /guilds/{guild.id}/auto-moderation/rules/{auto_moderation_rule.id}`
    pub async fn delete_auto_moderation_rule(
        &self,
        guild_id: Snowflake,
        rule_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!(
            "/guilds/{guild_id}/auto-moderation/rules/{rule_id}"
        ))
        .reason(reason);
        self.request(request).await
    }
}
