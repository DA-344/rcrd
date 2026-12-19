//! Interaction responses and follow-ups (Interactions > Receiving and
//! Responding). The original response and follow-ups are webhook messages of
//! the application, so they reuse the webhook routes with `@original` or a
//! message ID.

use super::message::attachments_for;
use super::webhook::{EditWebhookMessage, ExecuteWebhook};
use crate::internal::error::{Error, Result};
use crate::internal::http::{FileUpload, Http, Request};
use crate::internal::models::{
    InteractionCallbackData, InteractionCallbackResponse, InteractionResponse, Message, Snowflake,
};

impl Http {
    /// Responds to an interaction.
    ///
    /// `POST /interactions/{interaction.id}/{interaction.token}/callback`
    ///
    /// `files` are uploaded with a message response. With `with_response`
    /// (forced when components have cached data to store) the created
    /// message is returned in the callback resource.
    pub async fn create_interaction_response(
        &self,
        interaction_id: Snowflake,
        token: &str,
        response: &InteractionResponse,
        files: Vec<FileUpload>,
        with_response: bool,
    ) -> Result<Option<InteractionCallbackResponse>> {
        let mut body = response.clone();
        if let Some(InteractionCallbackData::Message(message)) = &mut body.data {
            message.attachments = attachments_for(&message.attachments, &files);
        }
        let data = self.build_component_data(response.components()).await?;
        let with_response = with_response || !data.is_empty();
        let request = Request::post(format!("/interactions/{interaction_id}/{token}/callback"))
            .query_opt("with_response", with_response.then_some(true))
            .json_with_files(&body, files)?
            .unauthenticated();
        let callback: Option<InteractionCallbackResponse> = self.request(request).await?;
        if let Some(message) = callback
            .as_ref()
            .and_then(|c| c.resource.as_ref())
            .and_then(|r| r.message.as_ref())
        {
            self.store_component_data(data, message.id).await;
        }
        Ok(callback)
    }

    /// Fetches the original response to an interaction.
    ///
    /// `GET /webhooks/{application.id}/{interaction.token}/messages/@original`
    pub async fn get_original_interaction_response(
        &self,
        application_id: Snowflake,
        token: &str,
    ) -> Result<Message> {
        self.get_webhook_message(application_id, token, "@original", None)
            .await
    }

    /// Edits the original response to an interaction.
    ///
    /// `PATCH /webhooks/{application.id}/{interaction.token}/messages/@original`
    pub async fn edit_original_interaction_response(
        &self,
        application_id: Snowflake,
        token: &str,
        params: &EditWebhookMessage,
    ) -> Result<Message> {
        self.edit_webhook_message(application_id, token, "@original", params, None)
            .await
    }

    /// Deletes the original response to an interaction.
    ///
    /// `DELETE /webhooks/{application.id}/{interaction.token}/messages/@original`
    pub async fn delete_original_interaction_response(
        &self,
        application_id: Snowflake,
        token: &str,
    ) -> Result<()> {
        self.delete_webhook_message(application_id, token, "@original", None)
            .await
    }

    /// Sends a follow-up message to an interaction.
    ///
    /// `POST /webhooks/{application.id}/{interaction.token}`
    pub async fn create_followup_message(
        &self,
        application_id: Snowflake,
        token: &str,
        params: &ExecuteWebhook,
    ) -> Result<Message> {
        self.execute_webhook(application_id, token, params, true, None)
            .await?
            .ok_or_else(|| Error::Other("Discord returned no follow-up message".into()))
    }

    /// Edits a follow-up message of an interaction.
    ///
    /// `PATCH /webhooks/{application.id}/{interaction.token}/messages/{message.id}`
    pub async fn edit_followup_message(
        &self,
        application_id: Snowflake,
        token: &str,
        message_id: Snowflake,
        params: &EditWebhookMessage,
    ) -> Result<Message> {
        self.edit_webhook_message(application_id, token, message_id, params, None)
            .await
    }

    /// Deletes a follow-up message of an interaction.
    ///
    /// `DELETE /webhooks/{application.id}/{interaction.token}/messages/{message.id}`
    pub async fn delete_followup_message(
        &self,
        application_id: Snowflake,
        token: &str,
        message_id: Snowflake,
    ) -> Result<()> {
        self.delete_webhook_message(application_id, token, message_id, None)
            .await
    }
}
