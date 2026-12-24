//! The methods of messages.

use bon::bon;
use serde_json::Value;

use crate::internal::error::Result;
use crate::internal::http::{CreateMessage, EditMessage, FileUpload, StartThread};
use crate::internal::models::{
    AllowedMentions, AttachmentRequest, Channel, Embed, Message, MessageFlags, MessageReference,
    ReactionEmoji, ReactionType, Snowflake, User,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn new_message(
    content: String,
    embeds: Vec<Embed>,
    files: Vec<FileUpload>,
    components: Vec<crate::internal::models::Component>,
    sticker_ids: Vec<Snowflake>,
    allowed_mentions: Option<AllowedMentions>,
    message_reference: Option<MessageReference>,
    flags: Option<MessageFlags>,
    tts: Option<bool>,
    poll: Option<Value>,
) -> CreateMessage {
    CreateMessage {
        content: (!content.is_empty()).then_some(content),
        embeds,
        files,
        components,
        sticker_ids,
        allowed_mentions,
        message_reference,
        flags,
        tts,
        poll,
        ..Default::default()
    }
}

impl Message {
    /// Fetches the users who voted for an answer of the message's poll. Up to 100 can be fetched at
    /// once.
    pub async fn poll_voters(
        &self,
        answer_id: u64,
        after: Option<Snowflake>,
        limit: Option<u8>,
    ) -> Result<Vec<User>> {
        self.http()?
            .get_answer_voters(self.channel_id, self.id, answer_id, after, limit)
            .await
    }

    /// Ends the message's poll. The message must have been sent by the client.
    pub async fn end_poll(&self) -> Result<Message> {
        self.http()?.end_poll(self.channel_id, self.id).await
    }
}

impl Message {
    /// Fetches the channel the message was sent in.
    pub async fn fetch_channel(&self) -> Result<Channel> {
        self.http()?.get_channel(self.channel_id).await
    }

    /// Fetches the message again.
    pub async fn refresh(&self) -> Result<Message> {
        self.http()?
            .get_channel_message(self.channel_id, self.id)
            .await
    }

    /// Adds a reaction to the message. Both Unicode and custom emojis are supported.
    pub async fn react(&self, emoji: impl Into<ReactionEmoji>) -> Result<()> {
        self.http()?
            .create_reaction(self.channel_id, self.id, &emoji.into())
            .await
    }

    /// Removes the client's own reaction from the message.
    pub async fn unreact(&self, emoji: impl Into<ReactionEmoji>) -> Result<()> {
        self.http()?
            .delete_own_reaction(self.channel_id, self.id, &emoji.into())
            .await
    }

    /// Removes a reaction of a user from the message.
    pub async fn remove_reaction(
        &self,
        emoji: impl Into<ReactionEmoji>,
        user_id: Snowflake,
    ) -> Result<()> {
        self.http()?
            .delete_user_reaction(self.channel_id, self.id, &emoji.into(), user_id)
            .await
    }

    /// Removes every reaction from the message.
    pub async fn clear_reactions(&self) -> Result<()> {
        self.http()?
            .delete_all_reactions(self.channel_id, self.id)
            .await
    }

    /// Removes every reaction for an emoji from the message.
    pub async fn clear_reaction(&self, emoji: impl Into<ReactionEmoji>) -> Result<()> {
        self.http()?
            .delete_all_reactions_for_emoji(self.channel_id, self.id, &emoji.into())
            .await
    }

    /// Publishes the message to the channels that follow its announcement channel.
    pub async fn crosspost(&self) -> Result<Message> {
        self.http()?
            .crosspost_message(self.channel_id, self.id)
            .await
    }
}

#[bon]
impl Message {
    /// Sends a reply to the message.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn reply(
        &self,
        #[builder(start_fn, into)] content: String,
        #[builder(default)] embeds: Vec<Embed>,
        #[builder(default)] files: Vec<FileUpload>,
        #[builder(default)] components: Vec<crate::internal::models::Component>,
        #[builder(default)] sticker_ids: Vec<Snowflake>,
        allowed_mentions: Option<AllowedMentions>,
        /// Whether to mention the author of the message being replied to.
        mention_author: Option<bool>,
        flags: Option<MessageFlags>,
        tts: Option<bool>,
    ) -> Result<Message> {
        let mut allowed_mentions = allowed_mentions;
        if let Some(mention) = mention_author {
            allowed_mentions
                .get_or_insert_with(AllowedMentions::all)
                .replied_user = Some(mention);
        }
        let reference = MessageReference {
            channel_id: Some(self.channel_id),
            ..MessageReference::reply(self.id)
        };
        let params = new_message(
            content,
            embeds,
            files,
            components,
            sticker_ids,
            allowed_mentions,
            Some(reference),
            flags,
            tts,
            None,
        );
        self.http()?.create_message(self.channel_id, &params).await
    }

    /// Edits the message.
    ///
    /// Only the given parameters are changed. New files are added to the existing attachments.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] content: Option<Option<String>>,
        embeds: Option<Vec<Embed>>,
        components: Option<Vec<crate::internal::models::Component>>,
        /// The attachments to keep on the message. Every attachment is kept if this is not set.
        attachments: Option<Vec<AttachmentRequest>>,
        #[builder(default)] files: Vec<FileUpload>,
        flags: Option<MessageFlags>,
        allowed_mentions: Option<AllowedMentions>,
    ) -> Result<Message> {
        let params = EditMessage {
            content,
            embeds,
            components,
            attachments,
            files,
            flags,
            allowed_mentions,
        };
        self.http()?
            .edit_message(self.channel_id, self.id, &params)
            .await
    }

    /// Deletes the message.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        self.http()?
            .delete_message(self.channel_id, self.id, reason.as_deref())
            .await
    }

    /// Pins the message.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn pin(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        self.http()?
            .pin_message(self.channel_id, self.id, reason.as_deref())
            .await
    }

    /// Unpins the message.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn unpin(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        self.http()?
            .unpin_message(self.channel_id, self.id, reason.as_deref())
            .await
    }

    /// Fetches up to 100 users who reacted to the message with an emoji.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn reaction_users(
        &self,
        #[builder(start_fn, into)] emoji: ReactionEmoji,
        kind: Option<ReactionType>,
        after: Option<Snowflake>,
        limit: Option<u8>,
    ) -> Result<Vec<User>> {
        self.http()?
            .get_reactions(self.channel_id, self.id, &emoji, kind, after, limit)
            .await
    }

    /// Creates a thread from the message.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn create_thread(
        &self,
        #[builder(start_fn, into)] name: String,
        /// The number of minutes of inactivity after which the thread is archived, which is 60,
        /// 1440, 4320 or 10080.
        auto_archive_duration: Option<u32>,
        rate_limit_per_user: Option<u32>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Channel> {
        let params = StartThread {
            auto_archive_duration,
            rate_limit_per_user: rate_limit_per_user.map(Some),
            reason,
            ..StartThread::new(name)
        };
        self.http()?
            .start_thread_from_message(self.channel_id, self.id, &params)
            .await
    }
}
