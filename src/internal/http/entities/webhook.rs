//! The methods of webhooks.

use bon::bon;

use serde_json::Value;

use crate::internal::error::{Error, Result};
use crate::internal::http::{EditWebhookMessage, ExecuteWebhook, FileUpload, Http, ModifyWebhook};
use crate::internal::models::{
    AllowedMentions, AttachmentRequest, Embed, Message, MessageFlags, Snowflake, Webhook,
    parse_webhook_url,
};

impl Http {
    /// Fetches a webhook by its URL. This does not require a bot token.
    pub async fn webhook_from_url(&self, url: &str) -> Result<Webhook> {
        let (id, token) = parse_webhook_url(url)
            .ok_or_else(|| Error::Other(format!("not a webhook URL: {url}")))?;
        self.get_webhook_with_token(id, &token).await
    }
}

impl Webhook {
    /// Sends a message with data in the format of Slack.
    pub async fn send_slack(&self, data: &Value, thread_id: Option<Snowflake>) -> Result<()> {
        self.http()?
            .execute_slack_webhook(self.id, self.token()?, data, thread_id)
            .await
    }

    /// Sends a message with an event of GitHub, such as ``push``.
    pub async fn send_github(
        &self,
        event: &str,
        data: &Value,
        thread_id: Option<Snowflake>,
    ) -> Result<()> {
        self.http()?
            .execute_github_webhook(self.id, self.token()?, event, data, thread_id)
            .await
    }

    fn token(&self) -> Result<&str> {
        self.token.as_deref().ok_or(Error::MissingField("token"))
    }

    /// Fetches a message sent by the webhook.
    pub async fn fetch_message(&self, message_id: Snowflake) -> Result<Message> {
        self.http()?
            .get_webhook_message(self.id, self.token()?, message_id, None)
            .await
    }
}

#[bon]
impl Webhook {
    /// Sends a message with the webhook. The message is returned if ``wait`` is true, which is the
    /// default.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn send(
        &self,
        #[builder(start_fn, into)] content: String,
        /// The name to show instead of the webhook's name.
        #[builder(into)]
        username: Option<String>,
        /// The URL of the avatar to show instead of the webhook's avatar.
        #[builder(into)]
        avatar_url: Option<String>,
        #[builder(default)] embeds: Vec<Embed>,
        #[builder(default)] files: Vec<FileUpload>,
        #[builder(default)] components: Vec<crate::internal::models::Component>,
        allowed_mentions: Option<AllowedMentions>,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
        /// Posts into this thread of the webhook's channel.
        thread_id: Option<Snowflake>,
        /// The name of the thread to create. This is only used in forum and media channels.
        #[builder(into)]
        thread_name: Option<String>,
        #[builder(default)] applied_tags: Vec<Snowflake>,
        #[builder(default = true)] wait: bool,
    ) -> Result<Option<Message>> {
        let params = ExecuteWebhook {
            content: (!content.is_empty()).then_some(content),
            username,
            avatar_url,
            tts,
            embeds,
            allowed_mentions,
            components,
            flags,
            thread_name,
            applied_tags,
            files,
            ..Default::default()
        };
        self.http()?
            .execute_webhook(self.id, self.token()?, &params, wait, thread_id)
            .await
    }

    /// Edits the webhook. The webhook's token is used if the client does not have a token, in which
    /// case the channel cannot be changed.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        /// The new avatar, as a data URI.
        #[builder(into)]
        avatar: Option<Option<String>>,
        channel_id: Option<Snowflake>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Webhook> {
        let http = self.http()?;
        let params = ModifyWebhook {
            name,
            avatar,
            channel_id,
            reason,
        };
        match (http.has_token(), self.token.as_deref()) {
            (false, Some(token)) => {
                http.modify_webhook_with_token(self.id, token, &params)
                    .await
            }
            _ => http.modify_webhook(self.id, &params).await,
        }
    }

    /// Deletes the webhook.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        let http = self.http()?;
        match (http.has_token(), self.token.as_deref()) {
            (false, Some(token)) => http.delete_webhook_with_token(self.id, token).await,
            _ => http.delete_webhook(self.id, reason.as_deref()).await,
        }
    }

    /// Edits a message sent by the webhook.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit_message(
        &self,
        #[builder(start_fn)] message_id: Snowflake,
        #[builder(into)] content: Option<Option<String>>,
        embeds: Option<Vec<Embed>>,
        components: Option<Vec<crate::internal::models::Component>>,
        attachments: Option<Vec<AttachmentRequest>>,
        #[builder(default)] files: Vec<FileUpload>,
        flags: Option<MessageFlags>,
        allowed_mentions: Option<AllowedMentions>,
        thread_id: Option<Snowflake>,
    ) -> Result<Message> {
        let params = EditWebhookMessage {
            content,
            embeds,
            flags,
            allowed_mentions,
            components,
            attachments,
            files,
        };
        self.http()?
            .edit_webhook_message(self.id, self.token()?, message_id, &params, thread_id)
            .await
    }

    /// Deletes a message sent by the webhook.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete_message(
        &self,
        #[builder(start_fn)] message_id: Snowflake,
        thread_id: Option<Snowflake>,
    ) -> Result<()> {
        self.http()?
            .delete_webhook_message(self.id, self.token()?, message_id, thread_id)
            .await
    }
}
