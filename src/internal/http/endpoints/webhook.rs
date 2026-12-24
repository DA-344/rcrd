//! Webhook Resource endpoints (channel webhooks).
//!
//! Routes that include the webhook token don't need a bot token, so they work
//! with `Http::without_token()` too:
//!
//! ```no_run
//! # async fn demo() -> rcrd::internal::Result<()> {
//! use rcrd::internal::http::{ExecuteWebhook, Http};
//! use rcrd::internal::models::parse_webhook_url;
//!
//! let (id, token) = parse_webhook_url("https://discord.com/api/webhooks/1/abc").unwrap();
//! let http = Http::without_token();
//! let sent = http
//!     .execute_webhook(id, &token, &ExecuteWebhook::new().content("hello"), true, None)
//!     .await?;
//! # Ok(()) }
//! ```

use serde::Serialize;
use serde_json::Value;

use super::is_none;
use super::message::attachments_for;
use crate::internal::error::Result;
use crate::internal::http::{FileUpload, Http, Request};
use crate::internal::models::{
    AllowedMentions, AttachmentRequest, Embed, Message, MessageFlags, Snowflake, Webhook,
};

/// The parameters used to create a webhook.
#[derive(Debug, Clone, Serialize)]
pub struct CreateWebhook {
    /// The name of the webhook, up to 80 characters. It cannot contain ``clyde`` or
    /// ``discord``.
    pub name: String,
    /// The avatar of the webhook, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub avatar: Option<String>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

impl CreateWebhook {
    /// Creates the parameters for a webhook with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            avatar: None,
            reason: None,
        }
    }
}

/// The parameters used to edit a webhook. The channel cannot be changed with the webhook's
/// token.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyWebhook {
    /// The name.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The avatar of the webhook, as a data URI. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub avatar: Option<Option<String>>,
    /// The ID of the channel.
    #[serde(skip_serializing_if = "is_none")]
    pub channel_id: Option<Snowflake>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to send a message with a webhook. At least one of the content, embeds,
/// components, files or poll is required.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ExecuteWebhook {
    /// The content of the message.
    #[serde(skip_serializing_if = "is_none")]
    pub content: Option<String>,
    /// The name to show instead of the webhook's name.
    #[serde(skip_serializing_if = "is_none")]
    pub username: Option<String>,
    /// The URL of the avatar to show instead of the webhook's avatar.
    #[serde(skip_serializing_if = "is_none")]
    pub avatar_url: Option<String>,
    /// Whether the message is sent using text-to-speech.
    #[serde(skip_serializing_if = "is_none")]
    pub tts: Option<bool>,
    /// The embeds to send with the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub embeds: Vec<Embed>,
    /// The mentions that are allowed to notify users.
    #[serde(skip_serializing_if = "is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    /// The components to send with the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<crate::internal::models::Component>,
    /// The attachments of the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentRequest>,
    /// Only `SUPPRESS_EMBEDS`, `SUPPRESS_NOTIFICATIONS` and `IS_COMPONENTS_V2`.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<MessageFlags>,
    /// The name of the thread to create. This is only used in forum and media channels.
    #[serde(skip_serializing_if = "is_none")]
    pub thread_name: Option<String>,
    /// The IDs of forum tags applied to this post.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub applied_tags: Vec<Snowflake>,
    /// The poll to send with the message, as JSON.
    #[serde(skip_serializing_if = "is_none")]
    pub poll: Option<serde_json::Value>,
    /// The files to upload.
    #[serde(skip)]
    pub files: Vec<FileUpload>,
}

impl ExecuteWebhook {
    /// Creates an empty message.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the content of the message.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Sets the name to show instead of the webhook's name.
    pub fn username(mut self, username: impl Into<String>) -> Self {
        self.username = Some(username.into());
        self
    }

    /// Sets the URL of the avatar to show instead of the webhook's avatar.
    pub fn avatar_url(mut self, url: impl Into<String>) -> Self {
        self.avatar_url = Some(url.into());
        self
    }

    /// Adds an embed to the message.
    pub fn embed(mut self, embed: Embed) -> Self {
        self.embeds.push(embed);
        self
    }

    /// Adds a file to the message.
    pub fn file(mut self, file: FileUpload) -> Self {
        self.files.push(file);
        self
    }
}

/// The parameters used to edit a message sent by a webhook.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EditWebhookMessage {
    /// The content of the message.
    #[serde(skip_serializing_if = "is_none")]
    pub content: Option<Option<String>>,
    /// The embeds to send with the message.
    #[serde(skip_serializing_if = "is_none")]
    pub embeds: Option<Vec<Embed>>,
    /// The flags to set.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<MessageFlags>,
    /// The mentions that are allowed to notify users.
    #[serde(skip_serializing_if = "is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    /// The components to send with the message.
    #[serde(skip_serializing_if = "is_none")]
    pub components: Option<Vec<crate::internal::models::Component>>,
    /// The attachments to keep on the message.
    #[serde(skip_serializing_if = "is_none")]
    pub attachments: Option<Vec<AttachmentRequest>>,
    /// The files to upload.
    #[serde(skip)]
    pub files: Vec<FileUpload>,
}

impl Http {
    /// Creates a webhook in a channel.
    ///
    /// `POST /channels/{channel.id}/webhooks` (`MANAGE_WEBHOOKS`).
    pub async fn create_webhook(
        &self,
        channel_id: Snowflake,
        params: &CreateWebhook,
    ) -> Result<Webhook> {
        let request = Request::post(format!("/channels/{channel_id}/webhooks"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Fetches the webhooks of a channel.
    ///
    /// `GET /channels/{channel.id}/webhooks`
    pub async fn get_channel_webhooks(&self, channel_id: Snowflake) -> Result<Vec<Webhook>> {
        self.request(Request::get(format!("/channels/{channel_id}/webhooks")))
            .await
    }

    /// Fetches the webhooks of a guild.
    ///
    /// `GET /guilds/{guild.id}/webhooks`
    pub async fn get_guild_webhooks(&self, guild_id: Snowflake) -> Result<Vec<Webhook>> {
        self.request(Request::get(format!("/guilds/{guild_id}/webhooks")))
            .await
    }

    /// Fetches a webhook.
    ///
    /// `GET /webhooks/{webhook.id}`
    pub async fn get_webhook(&self, webhook_id: Snowflake) -> Result<Webhook> {
        self.request(Request::get(format!("/webhooks/{webhook_id}")))
            .await
    }

    /// Fetches a webhook with its token.
    ///
    /// `GET /webhooks/{webhook.id}/{webhook.token}` (no bot token needed).
    pub async fn get_webhook_with_token(
        &self,
        webhook_id: Snowflake,
        token: &str,
    ) -> Result<Webhook> {
        self.request(Request::get(format!("/webhooks/{webhook_id}/{token}")).unauthenticated())
            .await
    }

    /// Edits a webhook.
    ///
    /// `PATCH /webhooks/{webhook.id}`
    pub async fn modify_webhook(
        &self,
        webhook_id: Snowflake,
        params: &ModifyWebhook,
    ) -> Result<Webhook> {
        let request = Request::patch(format!("/webhooks/{webhook_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Edits a webhook with its token.
    ///
    /// `PATCH /webhooks/{webhook.id}/{webhook.token}` (`channel_id` not allowed).
    pub async fn modify_webhook_with_token(
        &self,
        webhook_id: Snowflake,
        token: &str,
        params: &ModifyWebhook,
    ) -> Result<Webhook> {
        let body = ModifyWebhook {
            channel_id: None,
            ..params.clone()
        };
        let request = Request::patch(format!("/webhooks/{webhook_id}/{token}"))
            .json(&body)?
            .reason(params.reason.clone())
            .unauthenticated();
        self.request(request).await
    }

    /// Deletes a webhook.
    ///
    /// `DELETE /webhooks/{webhook.id}`
    pub async fn delete_webhook(&self, webhook_id: Snowflake, reason: Option<&str>) -> Result<()> {
        self.request(Request::delete(format!("/webhooks/{webhook_id}")).reason(reason))
            .await
    }

    /// Deletes a webhook with its token.
    ///
    /// `DELETE /webhooks/{webhook.id}/{webhook.token}`
    pub async fn delete_webhook_with_token(
        &self,
        webhook_id: Snowflake,
        token: &str,
    ) -> Result<()> {
        self.request(Request::delete(format!("/webhooks/{webhook_id}/{token}")).unauthenticated())
            .await
    }

    /// Sends a message with a webhook.
    ///
    /// `POST /webhooks/{webhook.id}/{webhook.token}`.
    ///
    /// With `wait = true` Discord confirms the send and the created message is
    /// returned; otherwise `None` (204). `thread_id` posts into a thread of
    /// the webhook's channel.
    pub async fn execute_webhook(
        &self,
        webhook_id: Snowflake,
        token: &str,
        params: &ExecuteWebhook,
        wait: bool,
        thread_id: Option<Snowflake>,
    ) -> Result<Option<Message>> {
        let mut body = params.clone();
        body.attachments = attachments_for(&params.attachments, &params.files);
        let data = self.build_component_data(&params.components).await?;
        // Component data is stored per message: wait for it.
        let wait = wait || !data.is_empty();
        let request = Request::post(format!("/webhooks/{webhook_id}/{token}"))
            .query_opt("wait", wait.then_some(true))
            .query_opt("thread_id", thread_id)
            .query_opt(
                "with_components",
                (!params.components.is_empty()).then_some(true),
            )
            .json_with_files(&body, params.files.clone())?
            .unauthenticated();
        let message: Option<Message> = self.request(request).await?;
        if let Some(message) = &message {
            self.store_component_data(data, message.id).await;
        }
        Ok(message)
    }

    /// Fetches a message sent by a webhook.
    ///
    /// `GET /webhooks/{webhook.id}/{webhook.token}/messages/{message.id}`
    pub async fn get_webhook_message(
        &self,
        webhook_id: Snowflake,
        token: &str,
        message_id: impl std::fmt::Display,
        thread_id: Option<Snowflake>,
    ) -> Result<Message> {
        let request = Request::get(format!(
            "/webhooks/{webhook_id}/{token}/messages/{message_id}"
        ))
        .query_opt("thread_id", thread_id)
        .unauthenticated();
        self.request(request).await
    }

    /// Edits a message sent by a webhook.
    ///
    /// `PATCH /webhooks/{webhook.id}/{webhook.token}/messages/{message.id}`
    pub async fn edit_webhook_message(
        &self,
        webhook_id: Snowflake,
        token: &str,
        message_id: impl std::fmt::Display,
        params: &EditWebhookMessage,
        thread_id: Option<Snowflake>,
    ) -> Result<Message> {
        let mut body = params.clone();
        if !params.files.is_empty() {
            body.attachments = Some(attachments_for(
                params.attachments.as_deref().unwrap_or_default(),
                &params.files,
            ));
        }
        let with_components = params.components.as_ref().is_some_and(|c| !c.is_empty());
        let data = self
            .build_component_data(params.components.as_deref().unwrap_or_default())
            .await?;
        let request = Request::patch(format!(
            "/webhooks/{webhook_id}/{token}/messages/{message_id}"
        ))
        .query_opt("thread_id", thread_id)
        .query_opt("with_components", with_components.then_some(true))
        .json_with_files(&body, params.files.clone())?
        .unauthenticated();
        let message: Message = self.request(request).await?;
        self.store_component_data(data, message.id).await;
        Ok(message)
    }

    /// Deletes a message sent by a webhook.
    ///
    /// `DELETE /webhooks/{webhook.id}/{webhook.token}/messages/{message.id}`
    pub async fn delete_webhook_message(
        &self,
        webhook_id: Snowflake,
        token: &str,
        message_id: impl std::fmt::Display,
        thread_id: Option<Snowflake>,
    ) -> Result<()> {
        let request = Request::delete(format!(
            "/webhooks/{webhook_id}/{token}/messages/{message_id}"
        ))
        .query_opt("thread_id", thread_id)
        .unauthenticated();
        self.request(request).await
    }

    /// Sends a message to a webhook with data in the format of Slack.
    ///
    /// `POST /webhooks/{webhook.id}/{webhook.token}/slack`
    pub async fn execute_slack_webhook(
        &self,
        webhook_id: Snowflake,
        token: &str,
        data: &Value,
        thread_id: Option<Snowflake>,
    ) -> Result<()> {
        let request = Request::post(format!("/webhooks/{webhook_id}/{token}/slack"))
            .query("wait", true)
            .query_opt("thread_id", thread_id)
            .json(data)?
            .unauthenticated(); // The response is the text "ok".
        self.request_bytes(request).await?;
        Ok(())
    }

    /// Sends a message to a webhook with an event of GitHub.
    ///
    /// `POST /webhooks/{webhook.id}/{webhook.token}/github`
    pub async fn execute_github_webhook(
        &self,
        webhook_id: Snowflake,
        token: &str,
        event: &str,
        data: &Value,
        thread_id: Option<Snowflake>,
    ) -> Result<()> {
        let request = Request::post(format!("/webhooks/{webhook_id}/{token}/github"))
            .query("wait", true)
            .query_opt("thread_id", thread_id)
            .header("x-github-event", event)
            .json(data)?
            .unauthenticated();
        self.request_bytes(request).await?;
        Ok(())
    }
}
