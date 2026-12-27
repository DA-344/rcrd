//! Interactions (Interactions > Receiving and Responding).

use std::collections::HashMap;

use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::command::ApplicationCommandType;
use super::component::{CacheData, Component, ComponentType, find_component};
use super::{
    AllowedMentions, Attachment, AttachmentRequest, Channel, Embed, Entitlement, Member, Message,
    MessageFlags, Permissions, Role, Snowflake, User,
};
use crate::internal::macros::{api_model, attachable, int_enum, received_model};

int_enum! {
    /// The type of an interaction.
    pub enum InteractionType: u8 {
        /// A request to check that the interactions endpoint is reachable.
        Ping = 1,
        /// An application command was used.
        ApplicationCommand = 2,
        /// A component of a message was used.
        MessageComponent = 3,
        /// Suggestions were requested for a command option.
        ApplicationCommandAutocomplete = 4,
        /// A modal was submitted.
        ModalSubmit = 5,
    }
}

int_enum! {
    /// The context in which an interaction can be used.
    pub enum InteractionContextType: u8 {
        /// The interaction can be used in guilds.
        Guild = 0,
        /// The interaction can be used in direct messages with the app's bot.
        BotDm = 1,
        /// The interaction can be used in group direct messages, and in direct messages with
        /// users other than the app's bot.
        PrivateChannel = 2,
    }
}

int_enum! {
    /// The type of response sent to an interaction.
    pub enum InteractionCallbackType: u8 {
        /// Acknowledges a ping.
        Pong = 1,
        /// Responds with a message.
        ChannelMessageWithSource = 4,
        /// Acknowledges the interaction and sends a message later. The user sees a loading
        /// state.
        DeferredChannelMessageWithSource = 5,
        /// Acknowledges a component interaction and edits its message later. The user does not
        /// see a loading state.
        DeferredUpdateMessage = 6,
        /// Edits the message the component is attached to.
        UpdateMessage = 7,
        /// Responds to an autocomplete interaction with suggested choices.
        ApplicationCommandAutocompleteResult = 8,
        /// Responds by opening a modal.
        Modal = 9,
        /// Responds with an upgrade button. This type is deprecated in favour of premium
        /// buttons.
        PremiumRequired = 10,
        /// Launches the activity associated with the app.
        LaunchActivity = 12,
    }
}

/// An interaction with the app, such as a used command, a clicked component or a submitted
/// modal.
///
/// An initial response must be sent within three seconds. Follow-up messages can be sent for 15
/// minutes.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interaction {
    /// The interaction's ID.
    pub id: Snowflake,
    /// The ID of the application the interaction is for.
    pub application_id: Snowflake,
    /// The type of the interaction.
    #[serde(rename = "type")]
    pub kind: InteractionType,
    /// The data of the interaction.
    pub data: Option<InteractionData>,
    /// The partial guild the interaction was sent from.
    pub guild: Option<Value>,
    /// The ID of the guild the interaction was sent from.
    pub guild_id: Option<Snowflake>,
    /// The partial channel the interaction was sent from.
    pub channel: Option<Box<Channel>>,
    /// The ID of the channel the interaction was sent from.
    pub channel_id: Option<Snowflake>,
    /// The member who triggered the interaction, if it was sent from a guild.
    pub member: Option<Box<Member>>,
    /// The user who triggered the interaction, if it was sent from a direct message.
    pub user: Option<User>,
    /// The token used to respond to the interaction. It is valid for 15 minutes.
    pub token: String,
    /// The version of the interaction, which is always 1.
    #[serde(default)]
    pub version: u8,
    /// The message the component is attached to. This is also set for modals opened from a
    /// component.
    pub message: Option<Box<Message>>,
    /// The app's permissions in the channel the interaction was sent from.
    pub app_permissions: Option<Permissions>,
    /// The selected language of the invoking user.
    pub locale: Option<String>,
    /// The guild's preferred locale.
    pub guild_locale: Option<String>,
    /// The entitlements of the invoking user, for apps with premium features.
    #[serde(default)]
    pub entitlements: Vec<Entitlement>,
    /// The installation contexts the interaction was authorised for, mapped to the related user
    /// or guild IDs.
    #[serde(default)]
    pub authorizing_integration_owners: HashMap<String, Snowflake>,
    /// The context the interaction was triggered from.
    pub context: Option<InteractionContextType>,
    /// The maximum size of an attachment, in bytes.
    pub attachment_size_limit: Option<u64>,
}

/// The data of an interaction. Which fields are set depends on the type of the interaction.
#[apply(received_model)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InteractionData {
    /// The ID of the invoked command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Snowflake>,
    /// The name of the invoked command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The type of the invoked command.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ApplicationCommandType>,
    /// The entities referenced by the interaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved: Option<ResolvedData>,
    /// The options of the command, as sent by Discord.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<Value>,
    /// The ID of the guild the command is registered to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guild_id: Option<Snowflake>,
    /// The ID of the user or message targeted by a context menu command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_id: Option<Snowflake>,
    /// The custom ID of the component or modal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    /// The type of the component.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub component_type: Option<ComponentType>,
    /// The values selected in a select menu.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
    /// The values submitted in a modal, as sent by Discord.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Value>,
}

/// The entities referenced by an interaction, mapped by their IDs.
#[apply(received_model)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResolvedData {
    /// The resolved users.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub users: HashMap<Snowflake, User>,
    /// The resolved members, without their voice status.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub members: HashMap<Snowflake, Member>,
    /// The resolved roles.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub roles: HashMap<Snowflake, Role>,
    /// The resolved partial channels.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub channels: HashMap<Snowflake, Value>,
    /// The resolved partial messages.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub messages: HashMap<Snowflake, Value>,
    /// The resolved attachments.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub attachments: HashMap<Snowflake, Attachment>,
}

impl Interaction {
    /// Returns the user who triggered the interaction.
    pub fn author(&self) -> Option<&User> {
        self.member
            .as_ref()
            .and_then(|member| member.user.as_ref())
            .or(self.user.as_ref())
    }

    /// Returns the custom ID of the component or modal.
    pub fn custom_id(&self) -> Option<&str> {
        self.data.as_ref()?.custom_id.as_deref()
    }

    /// Returns the values selected in a select menu.
    pub fn values(&self) -> &[String] {
        self.data.as_ref().map_or(&[], |data| &data.values)
    }

    /// Returns the component that was used, if the message includes it.
    pub fn component(&self) -> Option<&Component> {
        find_component(&self.message.as_ref()?.components, self.custom_id()?)
    }

    /// Returns the values submitted in a modal, mapped by custom ID.
    pub fn modal_values(&self) -> HashMap<String, Value> {
        fn collect(components: &[Value], out: &mut HashMap<String, Value>) {
            for component in components {
                if let Some(inner) = component.get("component") {
                    collect(std::slice::from_ref(inner), out);
                }
                if let Some(children) = component.get("components").and_then(Value::as_array) {
                    collect(children, out);
                }
                let Some(custom_id) = component.get("custom_id").and_then(Value::as_str) else {
                    continue;
                };
                let value = component
                    .get("value")
                    .or_else(|| component.get("values"))
                    .cloned()
                    .unwrap_or(Value::Null);
                out.insert(custom_id.to_owned(), value);
            }
        }
        let mut out = HashMap::new();
        if let Some(data) = &self.data {
            collect(&data.components, &mut out);
        }
        out
    }
}

#[cfg(feature = "http")]
impl crate::internal::models::AfterAttach for Interaction {
    fn after_attach(&mut self) {
        if let Some(member) = &mut self.member {
            member.guild_id = member.guild_id.or(self.guild_id);
        }
        if let Some(resolved) = self.data.as_mut().and_then(|data| data.resolved.as_mut()) {
            for (id, member) in &mut resolved.members {
                member.guild_id = member.guild_id.or(self.guild_id);
                if member.user.is_none() {
                    member.user = resolved.users.get(id).cloned();
                }
            }
            for role in resolved.roles.values_mut() {
                role.guild_id = role.guild_id.or(self.guild_id);
            }
        }
    }
}

// ---- responses -----------------------------------------------------------------------

/// The message sent as a response or follow-up to an interaction.
///
/// The only flags that can be set are ``SUPPRESS_EMBEDS``, ``EPHEMERAL``, ``IS_COMPONENTS_V2``,
/// ``IS_VOICE_MESSAGE`` and ``SUPPRESS_NOTIFICATIONS``.
#[derive(Debug, Clone, Default, Serialize)]
pub struct InteractionMessage {
    /// Whether the message is read aloud.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tts: Option<bool>,
    /// The message's content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    /// The message's embeds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embeds: Option<Vec<Embed>>,
    /// The mentions allowed in the message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_mentions: Option<AllowedMentions>,
    /// The message's flags.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<MessageFlags>,
    /// The message's components.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub components: Option<Vec<Component>>,
    /// The metadata of the uploaded files.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AttachmentRequest>,
    /// The message's poll.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poll: Option<Value>,
}

/// A form that is displayed to the user. It can have up to five top-level components.
#[derive(Debug, Clone, Serialize)]
pub struct Modal {
    /// The custom ID sent with the interaction when the modal is submitted.
    pub custom_id: String,
    /// The modal's title, up to 45 characters.
    pub title: String,
    /// The components shown in the modal.
    pub components: Vec<Component>,
    #[serde(skip)]
    #[cfg_attr(not(feature = "gateway"), allow(dead_code))]
    pub(crate) cache_data: Option<CacheData>,
}

impl Modal {
    /// Creates a modal from its custom ID, title and components.
    pub fn new(
        custom_id: impl Into<String>,
        title: impl Into<String>,
        components: impl IntoIterator<Item = Component>,
    ) -> Self {
        Self {
            custom_id: custom_id.into(),
            title: title.into(),
            components: components.into_iter().collect(),
            cache_data: None,
        }
    }

    /// Sets the function that builds the data to cache when the modal is opened. It is returned by
    /// [`Interaction::cached_data`] when the modal is submitted.
    pub fn cache_data(mut self, builder: CacheData) -> Self {
        self.cache_data = Some(builder);
        self
    }
}

/// The data of an interaction response.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
pub enum InteractionCallbackData {
    /// A message to send or edit.
    Message(Box<InteractionMessage>),
    /// A modal to open.
    Modal(Modal),
    /// The choices suggested for a command option.
    Autocomplete(Value),
}

/// A response to an interaction.
#[derive(Debug, Clone, Serialize)]
pub struct InteractionResponse {
    /// The type of the response.
    #[serde(rename = "type")]
    pub kind: InteractionCallbackType,
    /// The data of the response.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<InteractionCallbackData>,
}

impl InteractionResponse {
    /// Creates a response from its type and data.
    pub fn new(kind: InteractionCallbackType, data: Option<InteractionCallbackData>) -> Self {
        Self { kind, data }
    }

    /// Creates a response that contains a message.
    pub fn message(kind: InteractionCallbackType, message: InteractionMessage) -> Self {
        Self::new(
            kind,
            Some(InteractionCallbackData::Message(Box::new(message))),
        )
    }

    #[cfg_attr(not(feature = "http"), allow(dead_code))]
    pub(crate) fn components(&self) -> &[Component] {
        match &self.data {
            Some(InteractionCallbackData::Message(message)) => {
                message.components.as_deref().unwrap_or_default()
            }
            _ => &[],
        }
    }
}

/// The result of responding to an interaction.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractionCallbackResponse {
    /// The interaction that was responded to.
    pub interaction: InteractionCallback,
    /// The resource created by the response.
    pub resource: Option<InteractionCallbackResource>,
}

/// The interaction information returned after responding.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractionCallback {
    /// The interaction's ID.
    pub id: Snowflake,
    /// The type of the interaction.
    #[serde(rename = "type")]
    pub kind: InteractionType,
    /// The ID of the activity instance that was launched or joined.
    pub activity_instance_id: Option<String>,
    /// The ID of the message created by the interaction.
    pub response_message_id: Option<Snowflake>,
    /// Whether the created message is in a loading state.
    pub response_message_loading: Option<bool>,
    /// Whether the created message is ephemeral.
    pub response_message_ephemeral: Option<bool>,
}

/// The resource created by an interaction response.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InteractionCallbackResource {
    /// The type of the response.
    #[serde(rename = "type")]
    pub kind: InteractionCallbackType,
    /// The activity instance that was launched.
    pub activity_instance: Option<Value>,
    /// The message that was created or edited.
    pub message: Option<Box<Message>>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn component_interaction_finds_its_component() {
        let interaction: Interaction = serde_json::from_value(json!({
            "id": "1", "application_id": "2", "type": 3, "token": "t", "version": 1,
            "guild_id": "3", "channel_id": "4",
            "member": {"user": {"id": "5", "username": "u", "discriminator": "0", "global_name": null, "avatar": null},
                       "roles": [], "joined_at": "2024-01-01T00:00:00+00:00", "deaf": false, "mute": false, "flags": 0},
            "data": {"custom_id": "pick", "component_type": 3, "values": ["a"]},
            "message": {"id": "6", "channel_id": "4", "content": "", "timestamp": "2024-01-01T00:00:00+00:00",
                        "edited_timestamp": null, "tts": false, "mention_everyone": false, "mentions": [],
                        "mention_roles": [], "attachments": [], "embeds": [], "pinned": false, "type": 0, "flags": 0,
                        "author": {"id": "7", "username": "bot", "discriminator": "0", "global_name": null, "avatar": null},
                        "components": [{"type": 1, "components": [{"type": 3, "custom_id": "pick", "options": [{"label": "A", "value": "a"}]}]}]},
            "authorizing_integration_owners": {"0": "3"},
            "context": 0, "attachment_size_limit": 1024, "app_permissions": "8", "entitlements": [], "locale": "en-US"
        }))
        .unwrap();
        assert_eq!(interaction.author().unwrap().id, Snowflake(5));
        assert_eq!(interaction.values(), ["a"]);
        assert!(
            matches!(interaction.component(), Some(Component::StringSelect(select)) if select.options.len() == 1)
        );
    }

    #[test]
    fn modal_values_unwrap_labels() {
        let interaction: Interaction = serde_json::from_value(json!({
            "id": "1", "application_id": "2", "type": 5, "token": "t", "version": 1,
            "user": {"id": "5", "username": "u", "discriminator": "0", "global_name": null, "avatar": null},
            "data": {"custom_id": "form", "components": [
                {"type": 18, "id": 1, "component": {"type": 4, "id": 2, "custom_id": "name", "value": "Ferris"}},
                {"type": 18, "id": 3, "component": {"type": 23, "id": 4, "custom_id": "agree", "value": true}},
                {"type": 18, "id": 5, "component": {"type": 22, "id": 6, "custom_id": "langs", "values": ["rust"]}},
                {"type": 10, "id": 7}
            ]}
        }))
        .unwrap();
        let values = interaction.modal_values();
        assert_eq!(values["name"], "Ferris");
        assert_eq!(values["agree"], true);
        assert_eq!(values["langs"], json!(["rust"]));
        assert_eq!(values.len(), 3);
    }
}
