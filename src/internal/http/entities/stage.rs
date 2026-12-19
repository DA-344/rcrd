//! The methods of stages.

use bon::bon;

use crate::internal::error::Result;
use crate::internal::models::{StageInstance, StagePrivacyLevel};

#[bon]
impl StageInstance {
    /// Edits the stage. Only the given parameters are changed.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] topic: Option<String>,
        privacy_level: Option<StagePrivacyLevel>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<StageInstance> {
        self.http()?
            .modify_stage_instance(
                self.channel_id,
                topic.as_deref(),
                privacy_level,
                reason.as_deref(),
            )
            .await
    }

    /// Ends the stage.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        self.http()?
            .delete_stage_instance(self.channel_id, reason.as_deref())
            .await
    }
}
