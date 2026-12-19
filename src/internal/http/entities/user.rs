//! The methods of users.

use bon::bon;

use super::message::new_message;
use crate::internal::error::Result;
use crate::internal::http::FileUpload;
use crate::internal::models::{AllowedMentions, Channel, Embed, Message, MessageFlags, User};

impl User {
    /// Opens a direct message with the user, or returns the existing one.
    pub async fn create_dm(&self) -> Result<Channel> {
        self.http()?.create_dm(self.id).await
    }

    /// Fetches the user again.
    pub async fn refresh(&self) -> Result<User> {
        self.http()?.get_user(self.id).await
    }
}

#[bon]
impl User {
    /// Sends a direct message to the user.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn send(
        &self,
        #[builder(start_fn, into)] content: String,
        #[builder(default)] embeds: Vec<Embed>,
        #[builder(default)] files: Vec<FileUpload>,
        #[builder(default)] components: Vec<crate::internal::models::Component>,
        allowed_mentions: Option<AllowedMentions>,
        flags: Option<MessageFlags>,
    ) -> Result<Message> {
        let http = self.http()?;
        let channel = http.create_dm(self.id).await?;
        let params = new_message(
            content,
            embeds,
            files,
            components,
            Vec::new(),
            allowed_mentions,
            None,
            flags,
            None,
            None,
        );
        http.create_message(channel.id, &params).await
    }
}
