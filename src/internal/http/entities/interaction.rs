//! The methods of interactions.

use bon::bon;
use serde_json::Value;

use crate::internal::error::Result;
use crate::internal::http::{EditWebhookMessage, ExecuteWebhook, FileUpload};
use crate::internal::models::{
    AllowedMentions, Component, Embed, Interaction, InteractionCallbackData,
    InteractionCallbackResponse, InteractionCallbackType, InteractionMessage, InteractionResponse,
    InteractionType, Message, MessageFlags, Modal, Snowflake,
};

fn with_ephemeral(flags: Option<MessageFlags>, ephemeral: bool) -> Option<MessageFlags> {
    if ephemeral {
        Some(flags.unwrap_or_default() | MessageFlags::EPHEMERAL)
    } else {
        flags
    }
}

#[cfg(feature = "gateway")]
pub(crate) enum CacheKey<'a> {
    Component(&'a str, Snowflake),
    Modal(&'a str, Snowflake),
}

fn created_message(callback: Option<InteractionCallbackResponse>) -> Option<Message> {
    callback
        .and_then(|c| c.resource)
        .and_then(|r| r.message)
        .map(|m| *m)
}

impl Interaction {
    async fn callback(
        &self,
        response: InteractionResponse,
        files: Vec<FileUpload>,
    ) -> Result<Option<InteractionCallbackResponse>> {
        self.http()?
            .create_interaction_response(self.id, &self.token, &response, files, true)
            .await
    }

    #[cfg(feature = "gateway")]
    pub(crate) fn cache_key(&self) -> Option<CacheKey<'_>> {
        let custom_id = self.custom_id()?;
        match self.kind {
            InteractionType::MessageComponent => Some(CacheKey::Component(
                custom_id,
                self.message.as_ref().map(|message| message.id)?,
            )),
            InteractionType::ModalSubmit => Some(CacheKey::Modal(custom_id, self.author()?.id)),
            _ => None,
        }
    }

    /// Returns the data that was cached for the component that was used, or for the modal that was
    /// submitted.
    #[cfg(feature = "gateway")]
    pub async fn cached_data(&self) -> Result<Option<Value>> {
        let (Some(key), Some(cache)) = (self.cache_key(), self.http()?.cache()) else {
            return Ok(None);
        };
        Ok(match key {
            CacheKey::Component(custom_id, message_id) => {
                cache.component_data(custom_id, message_id).await
            }
            CacheKey::Modal(custom_id, user_id) => cache.modal_data(custom_id, user_id).await,
        })
    }

    /// Replaces the data that is cached for the component that was used, or for the modal that was
    /// submitted. Nothing happens for other interactions.
    #[cfg(feature = "gateway")]
    pub async fn set_cached_data(&self, data: Value) -> Result<()> {
        if let (Some(key), Some(cache)) = (self.cache_key(), self.http()?.cache()) {
            match key {
                CacheKey::Component(custom_id, message_id) => {
                    cache.set_component_data(custom_id, message_id, data).await;
                }
                CacheKey::Modal(custom_id, user_id) => {
                    cache.set_modal_data(custom_id, user_id, data).await;
                }
            }
        }
        Ok(())
    }

    /// Responds to the interaction by opening a modal. This is not possible after the interaction
    /// was deferred.
    pub async fn send_modal(&self, modal: Modal) -> Result<()> {
        // The data is stored first, so it is available as soon as the modal can be submitted.
        #[cfg(feature = "gateway")]
        if let (Some(builder), Some(user), Some(cache)) =
            (&modal.cache_data, self.author(), self.http()?.cache())
        {
            let data = builder.build().await?;
            cache.set_modal_data(&modal.custom_id, user.id, data).await;
        }
        let response = InteractionResponse::new(
            InteractionCallbackType::Modal,
            Some(InteractionCallbackData::Modal(modal)),
        );
        self.http()?
            .create_interaction_response(self.id, &self.token, &response, Vec::new(), false)
            .await
            .map(drop)
    }

    /// Responds to the autocomplete interaction with up to 25 choices. Each choice has a ``name``
    /// and a ``value``.
    pub async fn autocomplete(&self, choices: Vec<Value>) -> Result<()> {
        let response = InteractionResponse::new(
            InteractionCallbackType::ApplicationCommandAutocompleteResult,
            Some(InteractionCallbackData::Autocomplete(
                serde_json::json!({ "choices": choices }),
            )),
        );
        self.http()?
            .create_interaction_response(self.id, &self.token, &response, Vec::new(), false)
            .await
            .map(drop)
    }

    /// Fetches the original response to the interaction.
    pub async fn original_response(&self) -> Result<Message> {
        self.http()?
            .get_original_interaction_response(self.application_id, &self.token)
            .await
    }

    /// Deletes the original response to the interaction.
    pub async fn delete_original_response(&self) -> Result<()> {
        self.http()?
            .delete_original_interaction_response(self.application_id, &self.token)
            .await
    }

    /// Deletes a follow-up message of the interaction.
    pub async fn delete_followup(&self, message_id: Snowflake) -> Result<()> {
        self.http()?
            .delete_followup_message(self.application_id, &self.token, message_id)
            .await
    }
}

#[bon]
impl Interaction {
    /// Responds to the interaction with a message, and returns the message.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn respond(
        &self,
        #[builder(start_fn, into)] content: String,
        #[builder(default)] embeds: Vec<Embed>,
        #[builder(default)] files: Vec<FileUpload>,
        components: Option<Vec<Component>>,
        allowed_mentions: Option<AllowedMentions>,
        /// Only the invoking user sees the message.
        #[builder(default)]
        ephemeral: bool,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
        /// Raw poll request object.
        poll: Option<Value>,
    ) -> Result<Option<Message>> {
        let message = InteractionMessage {
            content: (!content.is_empty()).then_some(content),
            embeds: (!embeds.is_empty()).then_some(embeds),
            components,
            allowed_mentions,
            flags: with_ephemeral(flags, ephemeral),
            tts,
            poll,
            ..Default::default()
        };
        let response = InteractionResponse::message(
            InteractionCallbackType::ChannelMessageWithSource,
            message,
        );
        self.callback(response, files).await.map(created_message)
    }

    /// Acknowledges the interaction, so that a response can be sent within 15 minutes.
    ///
    /// For component interactions, the message of the component is edited later unless ``thinking``
    /// is set.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn defer(
        &self,
        #[builder(default)] ephemeral: bool,
        #[builder(default)] thinking: bool,
    ) -> Result<()> {
        let update = matches!(
            self.kind,
            InteractionType::MessageComponent | InteractionType::ModalSubmit
        ) && !thinking;
        let response = if update {
            InteractionResponse::new(InteractionCallbackType::DeferredUpdateMessage, None)
        } else {
            let message = InteractionMessage {
                flags: with_ephemeral(None, ephemeral),
                ..Default::default()
            };
            InteractionResponse::message(
                InteractionCallbackType::DeferredChannelMessageWithSource,
                message,
            )
        };
        self.http()?
            .create_interaction_response(self.id, &self.token, &response, Vec::new(), false)
            .await
            .map(drop)
    }

    /// Responds to the component interaction by editing the message the component is attached to.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn update(
        &self,
        #[builder(into)] content: Option<Option<String>>,
        embeds: Option<Vec<Embed>>,
        #[builder(default)] files: Vec<FileUpload>,
        components: Option<Vec<Component>>,
        allowed_mentions: Option<AllowedMentions>,
        flags: Option<MessageFlags>,
    ) -> Result<Option<Message>> {
        let message = InteractionMessage {
            // Discord removes the content if it is empty.
            content: content.map(Option::unwrap_or_default),
            embeds,
            components,
            allowed_mentions,
            flags,
            ..Default::default()
        };
        let response =
            InteractionResponse::message(InteractionCallbackType::UpdateMessage, message);
        self.callback(response, files).await.map(created_message)
    }

    /// Sends a follow-up message to the interaction.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn followup(
        &self,
        #[builder(start_fn, into)] content: String,
        #[builder(default)] embeds: Vec<Embed>,
        #[builder(default)] files: Vec<FileUpload>,
        #[builder(default)] components: Vec<Component>,
        allowed_mentions: Option<AllowedMentions>,
        #[builder(default)] ephemeral: bool,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
    ) -> Result<Message> {
        let params = ExecuteWebhook {
            content: (!content.is_empty()).then_some(content),
            embeds,
            files,
            components,
            allowed_mentions,
            flags: with_ephemeral(flags, ephemeral),
            tts,
            ..Default::default()
        };
        self.http()?
            .create_followup_message(self.application_id, &self.token, &params)
            .await
    }

    /// Edits a follow-up message of the interaction.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit_followup(
        &self,
        #[builder(start_fn)] message_id: Snowflake,
        #[builder(into)] content: Option<Option<String>>,
        embeds: Option<Vec<Embed>>,
        #[builder(default)] files: Vec<FileUpload>,
        components: Option<Vec<Component>>,
        allowed_mentions: Option<AllowedMentions>,
        flags: Option<MessageFlags>,
    ) -> Result<Message> {
        let params = EditWebhookMessage {
            content,
            embeds,
            flags,
            allowed_mentions,
            components,
            attachments: None,
            files,
        };
        self.http()?
            .edit_followup_message(self.application_id, &self.token, message_id, &params)
            .await
    }

    /// Edits the original response to the interaction. This also sends the response of a deferred
    /// interaction.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit_original_response(
        &self,
        #[builder(into)] content: Option<Option<String>>,
        embeds: Option<Vec<Embed>>,
        #[builder(default)] files: Vec<FileUpload>,
        components: Option<Vec<Component>>,
        allowed_mentions: Option<AllowedMentions>,
        flags: Option<MessageFlags>,
    ) -> Result<Message> {
        let params = EditWebhookMessage {
            content,
            embeds,
            flags,
            allowed_mentions,
            components,
            attachments: None,
            files,
        };
        self.http()?
            .edit_original_interaction_response(self.application_id, &self.token, &params)
            .await
    }
}
