//! The methods of auto moderation rules.

use bon::bon;

use crate::internal::error::Result;
use crate::internal::http::ModifyAutoModerationRule;
use crate::internal::models::{
    AutoModerationAction, AutoModerationEventType, AutoModerationRule,
    AutoModerationTriggerMetadata, Snowflake,
};

impl AutoModerationRule {
    /// Fetches the rule again.
    pub async fn refresh(&self) -> Result<AutoModerationRule> {
        self.http()?
            .get_auto_moderation_rule(self.guild_id, self.id)
            .await
    }
}

#[bon]
impl AutoModerationRule {
    /// Edits the rule. Only the given parameters are changed. The type of the trigger can not be
    /// changed.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        event_type: Option<AutoModerationEventType>,
        trigger_metadata: Option<AutoModerationTriggerMetadata>,
        actions: Option<Vec<AutoModerationAction>>,
        enabled: Option<bool>,
        exempt_roles: Option<Vec<Snowflake>>,
        exempt_channels: Option<Vec<Snowflake>>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<AutoModerationRule> {
        let params = ModifyAutoModerationRule {
            name,
            event_type,
            trigger_metadata,
            actions,
            enabled,
            exempt_roles,
            exempt_channels,
            reason,
        };
        self.http()?
            .modify_auto_moderation_rule(self.guild_id, self.id, &params)
            .await
    }

    /// Deletes the rule.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        self.http()?
            .delete_auto_moderation_rule(self.guild_id, self.id, reason.as_deref())
            .await
    }
}
