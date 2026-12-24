//! Message Resource endpoints.

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{FileUpload, Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{
    AllowedMentions, Attach, AttachmentRequest, ChannelPins, Embed, Message, MessageFlags,
    MessageReference, Nonce, ReactionEmoji, ReactionType, SharedClientTheme, Snowflake, User,
};

/// The parameters used to fetch messages. Only one of ``around``, ``before`` and ``after`` can
/// be used.
#[derive(Debug, Clone, Default)]
pub struct GetChannelMessages {
    /// Fetch messages sent around this message.
    pub around: Option<Snowflake>,
    /// Fetch messages sent before this message.
    pub before: Option<Snowflake>,
    /// Fetch messages sent after this message.
    pub after: Option<Snowflake>,
    /// The number of messages to fetch, up to 100. The default is 50.
    pub limit: Option<u8>,
}

/// The parameters used to send a message. At least one of the content, embeds, stickers,
/// components, files, poll or shared client theme is required, unless the message is a forward.
#[derive(Debug, Clone, Default, Serialize)]
pub struct CreateMessage {
    /// The content of the message.
    #[serde(skip_serializing_if = "is_none")]
    pub content: Option<String>,
    /// The nonce used to identify the message.
    #[serde(skip_serializing_if = "is_none")]
    pub nonce: Option<Nonce>,
    /// Whether the message is sent using text-to-speech.
    #[serde(skip_serializing_if = "is_none")]
    pub tts: Option<bool>,
    /// The embeds to send with the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub embeds: Vec<Embed>,
    /// The mentions that are allowed to notify users.
    #[serde(skip_serializing_if = "is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    /// The reference to another message, such as a reply target.
    #[serde(skip_serializing_if = "is_none")]
    pub message_reference: Option<MessageReference>,
    /// The components to send with the message.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<crate::internal::models::Component>,
    /// The IDs of the stickers to send.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sticker_ids: Vec<Snowflake>,
    /// Metadata for `files`; filled in automatically when left empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentRequest>,
    /// Only `SUPPRESS_EMBEDS`, `SUPPRESS_NOTIFICATIONS`, `IS_VOICE_MESSAGE` and
    /// `IS_COMPONENTS_V2` can be set.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<MessageFlags>,
    /// Whether Discord returns the existing message if the nonce was used recently, instead of
    /// sending another one.
    #[serde(skip_serializing_if = "is_none")]
    pub enforce_nonce: Option<bool>,
    /// The poll to send with the message, as JSON.
    #[serde(skip_serializing_if = "is_none")]
    pub poll: Option<serde_json::Value>,
    /// The Discord client theme shared by the message.
    #[serde(skip_serializing_if = "is_none")]
    pub shared_client_theme: Option<SharedClientTheme>,
    /// The files to upload.
    #[serde(skip)]
    pub files: Vec<FileUpload>,
}

impl CreateMessage {
    /// Creates an empty message.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the content of the message.
    pub fn content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    /// Adds an embed to the message.
    pub fn embed(mut self, embed: Embed) -> Self {
        self.embeds.push(embed);
        self
    }

    /// Sets the ID of the message to reply to.
    pub fn reply_to(mut self, message_id: Snowflake) -> Self {
        self.message_reference = Some(MessageReference::reply(message_id));
        self
    }

    /// Sets the mentions that are allowed to notify users.
    pub fn allowed_mentions(mut self, allowed: AllowedMentions) -> Self {
        self.allowed_mentions = Some(allowed);
        self
    }

    /// Adds a file to the message.
    pub fn file(mut self, file: FileUpload) -> Self {
        self.files.push(file);
        self
    }

    /// Sets the flags of the message.
    pub fn flags(mut self, flags: MessageFlags) -> Self {
        self.flags = Some(flags);
        self
    }
}

/// The parameters used to edit a message. New files are added to the existing attachments.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EditMessage {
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

pub(crate) fn attachments_for(
    existing: &[AttachmentRequest],
    files: &[FileUpload],
) -> Vec<AttachmentRequest> {
    if !existing.is_empty() || files.is_empty() {
        return existing.to_vec();
    }
    files
        .iter()
        .enumerate()
        .map(|(index, file)| AttachmentRequest {
            filename: Some(file.filename.clone()),
            ..AttachmentRequest::new_file(index as u64)
        })
        .collect()
}

fn random_nonce() -> Nonce {
    use std::hash::BuildHasher;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNT: AtomicU64 = AtomicU64::new(0);
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let hash = std::hash::RandomState::new().hash_one(count);
    Nonce::Str(format!("{hash:016x}"))
}

impl Http {
    /// Fetches the message history of a channel.
    ///
    /// `GET /channels/{channel.id}/messages` (newest first).
    pub async fn get_channel_messages(
        &self,
        channel_id: Snowflake,
        params: &GetChannelMessages,
    ) -> Result<Vec<Message>> {
        let request = Request::get(format!("/channels/{channel_id}/messages"))
            .query_opt("around", params.around)
            .query_opt("before", params.before)
            .query_opt("after", params.after)
            .query_opt("limit", params.limit);
        self.request(request).await
    }

    /// Fetches a message.
    ///
    /// `GET /channels/{channel.id}/messages/{message.id}`
    pub async fn get_channel_message(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
    ) -> Result<Message> {
        self.request(Request::get(format!(
            "/channels/{channel_id}/messages/{message_id}"
        )))
        .await
    }

    /// Sends a message to a channel. A nonce is added if there is none, so that the message is not
    /// sent twice if the request has to be sent again.
    ///
    /// `POST /channels/{channel.id}/messages`
    pub async fn create_message(
        &self,
        channel_id: Snowflake,
        params: &CreateMessage,
    ) -> Result<Message> {
        let mut body = params.clone();
        body.attachments = attachments_for(&params.attachments, &params.files);
        if body.nonce.is_none() {
            body.nonce = Some(random_nonce());
            body.enforce_nonce = Some(true);
        }
        let data = self.build_component_data(&params.components).await?;
        let request = Request::post(format!("/channels/{channel_id}/messages"))
            .json_with_files(&body, params.files.clone())?
            .retry(body.enforce_nonce == Some(true));
        let message: Message = self.request(request).await?;
        self.store_component_data(data, message.id).await;
        Ok(message)
    }

    /// Fetches the users who voted for an answer of a poll.
    ///
    /// `GET /channels/{channel.id}/polls/{message.id}/answers/{answer_id}`
    pub async fn get_answer_voters(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        answer_id: u64,
        after: Option<Snowflake>,
        limit: Option<u8>,
    ) -> Result<Vec<User>> {
        #[derive(serde::Deserialize)]
        struct Voters {
            users: Vec<User>,
        }
        impl Attach for Voters {
            fn attach(&mut self, http: &Http) {
                self.users.attach(http);
            }
        }
        let path = format!("/channels/{channel_id}/polls/{message_id}/answers/{answer_id}");
        let request = Request::get(path)
            .query_opt("after", after)
            .query_opt("limit", limit);
        Ok(self.request::<Voters>(request).await?.users)
    }

    /// Ends a poll of the current user.
    ///
    /// `POST /channels/{channel.id}/polls/{message.id}/expire`
    pub async fn end_poll(&self, channel_id: Snowflake, message_id: Snowflake) -> Result<Message> {
        let path = format!("/channels/{channel_id}/polls/{message_id}/expire");
        self.request(Request::post(path)).await
    }

    /// Sends a message that only has text to a channel.
    pub async fn send_message(
        &self,
        channel_id: Snowflake,
        content: impl Into<String>,
    ) -> Result<Message> {
        self.create_message(channel_id, &CreateMessage::new().content(content))
            .await
    }

    /// Publishes a message of an announcement channel.
    ///
    /// `POST /channels/{channel.id}/messages/{message.id}/crosspost`
    pub async fn crosspost_message(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
    ) -> Result<Message> {
        self.request(Request::post(format!(
            "/channels/{channel_id}/messages/{message_id}/crosspost"
        )))
        .await
    }

    /// Edits a message.
    ///
    /// `PATCH /channels/{channel.id}/messages/{message.id}`
    pub async fn edit_message(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        params: &EditMessage,
    ) -> Result<Message> {
        let mut body = params.clone();
        if !params.files.is_empty() {
            body.attachments = Some(attachments_for(
                params.attachments.as_deref().unwrap_or_default(),
                &params.files,
            ));
        }
        let data = self
            .build_component_data(params.components.as_deref().unwrap_or_default())
            .await?;
        let request = Request::patch(format!("/channels/{channel_id}/messages/{message_id}"))
            .json_with_files(&body, params.files.clone())?;
        let message: Message = self.request(request).await?;
        self.store_component_data(data, message.id).await;
        Ok(message)
    }

    /// Deletes a message.
    ///
    /// `DELETE /channels/{channel.id}/messages/{message.id}`
    pub async fn delete_message(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request =
            Request::delete(format!("/channels/{channel_id}/messages/{message_id}")).reason(reason);
        self.request(request).await
    }

    /// Deletes multiple messages at once.
    ///
    /// `POST /channels/{channel.id}/messages/bulk-delete`: 2-100 message IDs
    /// (`MANAGE_MESSAGES`).
    pub async fn bulk_delete_messages(
        &self,
        channel_id: Snowflake,
        message_ids: &[Snowflake],
        reason: Option<&str>,
    ) -> Result<()> {
        let body = json_map!({ "messages": message_ids });
        let request = Request::post(format!("/channels/{channel_id}/messages/bulk-delete"))
            .json(&body)?
            .reason(reason);
        self.request(request).await
    }

    /// Adds a reaction to a message.
    ///
    /// `PUT /channels/{channel.id}/messages/{message.id}/reactions/{emoji}/@me`
    pub async fn create_reaction(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        emoji: &ReactionEmoji,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/@me",
            emoji.to_path_segment()
        );
        self.request(Request::put(path)).await
    }

    /// Removes the client's own reaction from a message.
    ///
    /// `DELETE .../reactions/{emoji}/@me`
    pub async fn delete_own_reaction(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        emoji: &ReactionEmoji,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/@me",
            emoji.to_path_segment()
        );
        self.request(Request::delete(path)).await
    }

    /// Removes a reaction of a user from a message.
    ///
    /// `DELETE .../reactions/{emoji}/{user.id}` (`MANAGE_MESSAGES`).
    pub async fn delete_user_reaction(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        emoji: &ReactionEmoji,
        user_id: Snowflake,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}/{user_id}",
            emoji.to_path_segment()
        );
        self.request(Request::delete(path)).await
    }

    /// Fetches the users who reacted to a message with an emoji.
    ///
    /// `GET .../reactions/{emoji}`: users who reacted (`limit` 1-100).
    pub async fn get_reactions(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        emoji: &ReactionEmoji,
        kind: Option<ReactionType>,
        after: Option<Snowflake>,
        limit: Option<u8>,
    ) -> Result<Vec<User>> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}",
            emoji.to_path_segment()
        );
        let request = Request::get(path)
            .query_opt("type", kind.map(ReactionType::value))
            .query_opt("after", after)
            .query_opt("limit", limit);
        self.request(request).await
    }

    /// Removes every reaction from a message.
    ///
    /// `DELETE /channels/{channel.id}/messages/{message.id}/reactions`
    pub async fn delete_all_reactions(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
    ) -> Result<()> {
        self.request(Request::delete(format!(
            "/channels/{channel_id}/messages/{message_id}/reactions"
        )))
        .await
    }

    /// Removes every reaction for an emoji from a message.
    ///
    /// `DELETE .../reactions/{emoji}`
    pub async fn delete_all_reactions_for_emoji(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        emoji: &ReactionEmoji,
    ) -> Result<()> {
        let path = format!(
            "/channels/{channel_id}/messages/{message_id}/reactions/{}",
            emoji.to_path_segment()
        );
        self.request(Request::delete(path)).await
    }

    /// Fetches the pinned messages of a channel.
    ///
    /// `GET /channels/{channel.id}/messages/pins`; `before` is an ISO8601
    /// timestamp (`limit` 1-50).
    pub async fn get_channel_pins(
        &self,
        channel_id: Snowflake,
        before: Option<&str>,
        limit: Option<u8>,
    ) -> Result<ChannelPins> {
        let request = Request::get(format!("/channels/{channel_id}/messages/pins"))
            .query_opt("before", before)
            .query_opt("limit", limit);
        self.request(request).await
    }

    /// Pins a message.
    ///
    /// `PUT /channels/{channel.id}/messages/pins/{message.id}` (`PIN_MESSAGES`).
    pub async fn pin_message(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::put(format!("/channels/{channel_id}/messages/pins/{message_id}"))
            .reason(reason);
        self.request(request).await
    }

    /// Unpins a message.
    ///
    /// `DELETE /channels/{channel.id}/messages/pins/{message.id}`
    pub async fn unpin_message(
        &self,
        channel_id: Snowflake,
        message_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!("/channels/{channel_id}/messages/pins/{message_id}"))
            .reason(reason);
        self.request(request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_message_body() {
        let msg = CreateMessage::new()
            .content("hi")
            .reply_to(Snowflake(9))
            .file(FileUpload::new("a.txt", b"x".to_vec()));
        let mut body = msg.clone();
        body.attachments = attachments_for(&msg.attachments, &msg.files);
        let json = serde_json::to_value(&body).unwrap();
        assert_eq!(json["content"], "hi");
        assert_eq!(json["message_reference"]["message_id"], "9");
        assert_eq!(json["attachments"][0]["id"], 0);
        assert_eq!(json["attachments"][0]["filename"], "a.txt");
        assert!(json.get("files").is_none());
    }
}
