//! Message and modal components (Components > Component Reference), the
//! data apps can cache per component, and component embeds (Link Previews >
//! Component Embeds).
//!
//! Every component type is its own struct; [`Component`] is any of them and
//! (de)serializes by the `type` field. Unknown or malformed components
//! received from Discord are kept as [`Component::Unknown`] instead of failing
//! the whole message.
//!
//! Interactive message components ([`Button`], the select menus and
//! [`MenuActionItem`]) can carry a [`CacheData`] builder. When a message with
//! such a component is sent through the REST client, the builders run before
//! the request and their results are stored in the client's cache under
//! `(custom_id, message_id)` once Discord returned the message. Components
//! received on a message (or in an interaction) know their message, so
//! [`Interactive::cached_data`] reads that data back.
//!
//! ```
//! use rcrd::internal::models::component::*;
//! use serde_json::json;
//!
//! let row = ActionRow::new([
//!     Button::new(ButtonStyle::Danger, "ticket:close:42")
//!         .label("Close")
//!         .cache_data(CacheData::new(|| async { json!({ "opened_by": 1234 }) }))
//!         .into(),
//!     Button::link("https://discord.com").label("Docs").into(),
//! ]);
//! let json = serde_json::to_value(Component::from(row)).unwrap();
//! assert_eq!(json["type"], 1);
//! assert_eq!(json["components"][0]["custom_id"], "ticket:close:42");
//! ```

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use macro_rules_attribute::apply;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use super::{ChannelType, Snowflake};
use crate::internal::macros::{attachable, component_model, flags, int_enum, string_enum};

// ---- enums ---------------------------------------------------------------------------

int_enum! {
    /// The type of a component.
    pub enum ComponentType: u8 {
        /// A row that contains buttons or a single select menu.
        ActionRow = 1,
        /// A clickable button.
        Button = 2,
        /// A select menu with options defined by the app.
        StringSelect = 3,
        /// A field for entering text.
        TextInput = 4,
        /// A select menu for users.
        UserSelect = 5,
        /// A select menu for roles.
        RoleSelect = 6,
        /// A select menu for users and roles.
        MentionableSelect = 7,
        /// A select menu for channels.
        ChannelSelect = 8,
        /// A container that displays text next to an accessory.
        Section = 9,
        /// A block of markdown text.
        TextDisplay = 10,
        /// A small image used as an accessory.
        Thumbnail = 11,
        /// A gallery of images and other media.
        MediaGallery = 12,
        /// An attached file.
        File = 13,
        /// Vertical space between components, with an optional divider.
        Separator = 14,
        /// A container that visually groups a set of components.
        Container = 17,
        /// A container that adds a label and a description to a modal component.
        Label = 18,
        /// A field for uploading files.
        FileUpload = 19,
        /// A group of options from which one can be chosen.
        RadioGroup = 21,
        /// A group of options from which several can be chosen.
        CheckboxGroup = 22,
        /// A single checkbox.
        Checkbox = 23,
        /// A container whose contents can be collapsed.
        Collapsible = 24,
        /// A menu that contains additional actions.
        OverflowMenu = 25,
        /// An action inside an overflow menu.
        MenuActionItem = 26,
        /// A field for choosing a colour.
        ColorPicker = 28,
    }
}

int_enum! {
    /// The style of a button.
    pub enum ButtonStyle: u8 {
        /// A blurple button, used for the main action.
        Primary = 1,
        /// A grey button, used for alternative actions.
        Secondary = 2,
        /// A green button, used for confirming or completing an action.
        Success = 3,
        /// A red button, used for actions that cannot be undone.
        Danger = 4,
        /// A grey button that opens a URL. It does not send an interaction.
        Link = 5,
        /// A button that opens the purchase flow of an SKU. It does not send an interaction.
        Premium = 6,
    }
}

int_enum! {
    /// The style of a text input.
    pub enum TextInputStyle: u8 {
        /// A single-line input.
        Short = 1,
        /// A multi-line input.
        Paragraph = 2,
    }
}

int_enum! {
    /// The size at which a thumbnail is displayed.
    pub enum ThumbnailSize: u8 {
        /// A large thumbnail that adapts to the available space.
        LargeResponsive = 0,
        /// A large thumbnail.
        Large = 1,
        /// A medium thumbnail that adapts to the available space.
        MediumResponsive = 2,
        /// A medium thumbnail.
        Medium = 3,
        /// A small thumbnail.
        Small = 4,
    }
}

int_enum! {
    /// The amount of space a separator adds.
    pub enum SeparatorSpacing: u8 {
        /// A small amount of space.
        Small = 1,
        /// A large amount of space.
        Large = 2,
    }
}

int_enum! {
    /// The style of an action inside an overflow menu.
    pub enum MenuActionItemStyle: u8 {
        /// A regular action.
        Default = 1,
        /// An action that is destructive or cannot be undone.
        Danger = 2,
        /// An action that opens a URL. It does not send an interaction.
        Link = 3,
    }
}

string_enum! {
    /// The type of entity a select menu default value refers to.
    pub enum SelectDefaultValueType {
        /// The default value is a user.
        User = "user",
        /// The default value is a role.
        Role = "role",
        /// The default value is a channel.
        Channel = "channel",
    }
}

flags! {
    /// The flags of an unfurled media item.
    pub struct UnfurledMediaItemFlags: u64 as int {
        /// The media is animated.
        const IS_ANIMATED = 1 << 0;
    }
}

flags! {
    /// The results of Discord's content scan of a media item.
    pub struct ContentScanMetadataFlags: u64 as int {
        /// The media was detected as explicit content.
        const IS_EXPLICIT_CONTENT = 1 << 0;
        /// The media was detected as gore.
        const IS_GORE_CONTENT = 1 << 1;
        /// The media was detected as self-harm content.
        const IS_SELF_HARM_CONTENT = 1 << 2;
    }
}

/// Implements [`Default`] for enums.
macro_rules! default_variant {
    ($($ty:ident => $variant:expr),* $(,)?) => {
        $(
            impl Default for $ty {
                /// Returns the default variant.
                fn default() -> Self { $variant }
            }
        )*
    };
}

default_variant! {
    ComponentType => ComponentType::Unknown(0),
    ButtonStyle => ButtonStyle::Primary,
    TextInputStyle => TextInputStyle::Short,
    MenuActionItemStyle => MenuActionItemStyle::Default,
}

// ---- cached data ---------------------------------------------------------------------

/// Future returned by a [`CacheData`] builder.
pub type CacheDataFuture = Pin<Box<dyn Future<Output = crate::internal::Result<Value>> + Send>>;

/// Builds the data cached for an interactive component when a message with
/// it is sent (`Cache::set_component_data`). Cheap to clone.
#[derive(Clone)]
pub struct CacheData(Arc<dyn Fn() -> CacheDataFuture + Send + Sync>);

impl CacheData {
    /// Creates a builder from a function that returns the data.
    pub fn new<F, Fut>(build: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Value> + Send + 'static,
    {
        Self(Arc::new(move || {
            let future = build();
            Box::pin(async move { Ok(future.await) })
        }))
    }

    /// Creates a builder from a function that can fail. The message is not sent if it returns an
    /// error.
    pub fn try_new<F, Fut>(build: F) -> Self
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = crate::internal::Result<Value>> + Send + 'static,
    {
        Self(Arc::new(move || Box::pin(build())))
    }

    /// Creates a builder that always returns the same data.
    pub fn value(value: Value) -> Self {
        Self::new(move || std::future::ready(value.clone()))
    }

    /// Builds the data.
    pub fn build(&self) -> CacheDataFuture {
        (self.0)()
    }
}

impl std::fmt::Debug for CacheData {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CacheData(..)")
    }
}

/// Interactive message components: those with a `custom_id` that send an
/// interaction, and that can have cached data.
pub trait Interactive {
    /// Returns the custom ID, if there is one.
    fn custom_id(&self) -> Option<&str>;
    /// Returns the ID of the message the component is attached to.
    fn message_id(&self) -> Option<Snowflake>;
    /// Returns the function that builds the component's cached data.
    fn cache_data_builder(&self) -> Option<&CacheData>;
    /// Sets the ID of the message the component is attached to.
    #[doc(hidden)]
    fn set_message_id(&mut self, message_id: Snowflake);
    /// Sets the function that builds the component's cached data.
    #[doc(hidden)]
    fn set_cache_data_builder(&mut self, builder: Option<CacheData>);

    /// Returns the data that was cached for the component when its message was sent.
    #[cfg(all(feature = "http", feature = "gateway"))]
    fn cached_data(
        &self,
    ) -> crate::internal::cache::CacheResult<'_, crate::internal::Result<Option<Value>>>;
}

/// Implements [`Interactive`] for a component type.
macro_rules! interactive {
    ($($ty:ident),*) => {$(
        impl Interactive for $ty {
            /// Returns the custom ID, if there is one.
            fn custom_id(&self) -> Option<&str> {
                interactive!(@custom_id self $ty)
            }
            /// Returns the ID of the message the component is attached to.
            fn message_id(&self) -> Option<Snowflake> {
                self.message_id
            }
            /// Returns the function that builds the component's cached data.
            fn cache_data_builder(&self) -> Option<&CacheData> {
                self.cache_data.as_ref()
            }
            /// Sets the ID of the message the component is attached to.
            fn set_message_id(&mut self, message_id: Snowflake) {
                self.message_id = Some(message_id);
            }
            /// Sets the function that builds the component's cached data.
            fn set_cache_data_builder(&mut self, builder: Option<CacheData>) {
                self.cache_data = builder;
            }
            /// Returns the data that was cached for the component when its message was sent.
            #[cfg(all(feature = "http", feature = "gateway"))]
            fn cached_data(&self) -> crate::internal::cache::CacheResult<'_, crate::internal::Result<Option<Value>>> {
                crate::internal::cache::CacheResult::pending(async move {
                    let (Some(custom_id), Some(message_id)) = (Interactive::custom_id(self), self.message_id) else {
                        return Ok(None);
                    };
                    let Some(cache) = self.http()?.cache() else { return Ok(None) };
                    Ok(cache.component_data(custom_id, message_id).await)
                })
            }
        }

        impl $ty {
            /// Sets the function that builds the data to cache when the component is sent. See
            /// [`CacheData`].
            pub fn cache_data(mut self, builder: CacheData) -> Self {
                self.cache_data = Some(builder);
                self
            }

            /// Sets or removes the function that builds the component's cached data.
            pub fn set_cache_data(&mut self, builder: Option<CacheData>) {
                self.cache_data = builder;
            }
        }
    )*};
    (@custom_id $self:ident Button) => { $self.custom_id.as_deref() };
    (@custom_id $self:ident MenuActionItem) => { $self.custom_id.as_deref() };
    (@custom_id $self:ident $ty:ident) => { Some($self.custom_id.as_str()) };
}

/// Implements methods that set the optional fields of a component.
macro_rules! setters {
    ($ty:ident { $($field:ident : $fty:ident),* $(,)? }) => {
        impl $ty {
            $(setters!(@one $field $fty);)*
        }
    };
    (@one $field:ident String) => {
        #[doc = concat!("Sets the `", stringify!($field), "` field of the component.")]
        pub fn $field(mut self, value: impl Into<String>) -> Self {
            self.$field = Some(value.into());
            self
        }
    };
    (@one $field:ident PartialEmoji) => {
        /// `"🔥"`, `"<:name:id>"` or a [`PartialEmoji`].
        pub fn $field(mut self, value: impl Into<PartialEmoji>) -> Self {
            self.$field = Some(value.into());
            self
        }
    };
    (@one $field:ident $fty:ident) => {
        #[doc = concat!("Sets the `", stringify!($field), "` field of the component.")]
        pub fn $field(mut self, value: $fty) -> Self {
            self.$field = Some(value);
            self
        }
    };
}

// ---- shared parts --------------------------------------------------------------------

/// An emoji used in a component. Unicode emojis only have a name.
#[apply(attachable)]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartialEmoji {
    /// The emoji's ID. This is not set for Unicode emojis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Snowflake>,
    /// The emoji's name, or the Unicode character itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Whether the emoji is animated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animated: Option<bool>,
}

impl From<&str> for PartialEmoji {
    /// Parses a Unicode emoji, or a custom emoji string such as ``<:name:id>``.
    fn from(text: &str) -> Self {
        let inner = text.strip_prefix('<').and_then(|t| t.strip_suffix('>'));
        if let Some(inner) = inner {
            let (animated, rest) = match inner.strip_prefix("a:") {
                Some(rest) => (true, rest),
                None => (false, inner.strip_prefix(':').unwrap_or(inner)),
            };
            if let Some((name, id)) = rest.rsplit_once(':')
                && let Ok(id) = id.parse()
            {
                return Self {
                    id: Some(Snowflake(id)),
                    name: Some(name.to_owned()),
                    animated: Some(animated),
                };
            }
        }
        Self {
            name: Some(text.to_owned()),
            ..Default::default()
        }
    }
}

/// A piece of media referenced by URL, with the metadata Discord resolves for it.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UnfurledMediaItem {
    /// The URL of the media. Uploaded files are referenced with ``attachment://<filename>``.
    pub url: String,
    /// The proxied URL of the media.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy_url: Option<String>,
    /// The height of the media in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// The width of the media in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    /// The ThumbHash placeholder of the media.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The version of the placeholder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder_version: Option<u32>,
    /// The media type of the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// The flags of the media.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<UnfurledMediaItemFlags>,
    /// The result of Discord's content scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_scan_metadata: Option<ContentScanMetadata>,
    /// The ID of the uploaded attachment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachment_id: Option<Snowflake>,
}

impl UnfurledMediaItem {
    /// Creates an item from a URL.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Default::default()
        }
    }
}

impl From<&str> for UnfurledMediaItem {
    /// Converts the given value.
    fn from(url: &str) -> Self {
        Self::new(url)
    }
}

impl From<String> for UnfurledMediaItem {
    /// Converts the given value.
    fn from(url: String) -> Self {
        Self::new(url)
    }
}

/// The result of Discord's content scan of a media item.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContentScanMetadata {
    /// What was detected in the media.
    #[serde(default)]
    pub flags: ContentScanMetadataFlags,
}

// ---- layout --------------------------------------------------------------------------

/// A row that contains up to five buttons or overflow menus, or a single select menu.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActionRow {
    /// The type of the action row.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The action row's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The components in the row.
    #[serde(default)]
    pub components: Vec<Component>,
}

impl ActionRow {
    /// Creates the component from the components inside it.
    pub fn new(components: impl IntoIterator<Item = Component>) -> Self {
        Self {
            kind: ComponentType::ActionRow,
            components: components.into_iter().collect(),
            ..Default::default()
        }
    }
}

/// A component that displays one to three text displays next to an accessory.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Section {
    /// The type of the section.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The section's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The text displays in the section.
    #[serde(default)]
    pub components: Vec<Component>,
    /// The button, thumbnail or overflow menu shown next to the text.
    pub accessory: Box<Component>,
}

impl Section {
    /// Creates a section from its text and accessory.
    pub fn new(
        components: impl IntoIterator<Item = Component>,
        accessory: impl Into<Component>,
    ) -> Self {
        Self {
            kind: ComponentType::Section,
            id: None,
            components: components.into_iter().collect(),
            accessory: Box::new(accessory.into()),
        }
    }
}

/// A block of markdown text.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TextDisplay {
    /// The type of the text display.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The text display's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The markdown text.
    pub content: String,
}

impl TextDisplay {
    /// Creates a text display with the given text.
    pub fn new(content: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::TextDisplay,
            id: None,
            content: content.into(),
        }
    }
}

/// A small image used as the accessory of a section.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Thumbnail {
    /// The type of the thumbnail.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The thumbnail's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The media to display.
    pub media: UnfurledMediaItem,
    /// The alternative text of the media, up to 1024 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether the media is hidden behind a spoiler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
    /// The size at which the thumbnail is displayed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<ThumbnailSize>,
}

impl Thumbnail {
    /// Creates the component from its media.
    pub fn new(media: impl Into<UnfurledMediaItem>) -> Self {
        Self {
            kind: ComponentType::Thumbnail,
            media: media.into(),
            ..Default::default()
        }
    }
}

setters!(Thumbnail {
    description: String,
    spoiler: bool,
    size: ThumbnailSize
});

/// A gallery of one to ten images or videos.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaGallery {
    /// The type of the media gallery.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The media gallery's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The items in the gallery.
    #[serde(default)]
    pub items: Vec<MediaGalleryItem>,
}

impl MediaGallery {
    /// Creates a media gallery from its items.
    pub fn new(items: impl IntoIterator<Item = MediaGalleryItem>) -> Self {
        Self {
            kind: ComponentType::MediaGallery,
            id: None,
            items: items.into_iter().collect(),
        }
    }
}

/// An item in a media gallery.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaGalleryItem {
    /// The media to display.
    pub media: UnfurledMediaItem,
    /// The alternative text of the media, up to 1024 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether the media is hidden behind a spoiler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
}

impl MediaGalleryItem {
    /// Creates the component from its media.
    pub fn new(media: impl Into<UnfurledMediaItem>) -> Self {
        Self {
            media: media.into(),
            ..Default::default()
        }
    }
}

setters!(MediaGalleryItem {
    description: String,
    spoiler: bool
});

/// A component that displays an uploaded file.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileComponent {
    /// The type of the file component.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The file component's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The file to display. Only ``attachment://<filename>`` URLs are supported.
    pub file: UnfurledMediaItem,
    /// Whether the file is hidden behind a spoiler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
    /// The name of the file. This is filled in by Discord.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The size of the file in bytes. This is filled in by Discord.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

impl FileComponent {
    /// Creates a file component for a file that is uploaded with the message.
    pub fn new(filename: &str) -> Self {
        Self {
            kind: ComponentType::File,
            file: UnfurledMediaItem::new(format!("attachment://{filename}")),
            ..Default::default()
        }
    }
}

/// Vertical space between components, with an optional divider.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Separator {
    /// The type of the separator.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The separator's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// Whether a divider is displayed. Defaults to true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub divider: Option<bool>,
    /// The amount of space the separator adds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<SeparatorSpacing>,
}

impl Separator {
    /// Creates a separator with the default settings.
    pub fn new() -> Self {
        Self {
            kind: ComponentType::Separator,
            ..Default::default()
        }
    }
}

setters!(Separator {
    divider: bool,
    spacing: SeparatorSpacing
});

/// A component that visually groups other components.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Container {
    /// The type of the container.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The container's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The components in the container.
    #[serde(default)]
    pub components: Vec<Component>,
    /// The colour of the container's accent bar as an RGB integer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<u32>,
    /// Whether the container is hidden behind a spoiler.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
}

impl Container {
    /// Creates the component from the components inside it.
    pub fn new(components: impl IntoIterator<Item = Component>) -> Self {
        Self {
            kind: ComponentType::Container,
            components: components.into_iter().collect(),
            ..Default::default()
        }
    }
}

setters!(Container {
    accent_color: u32,
    spoiler: bool
});

/// A component with one to ten items that can be expanded.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Collapsible {
    /// The type of the collapsible.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The collapsible's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The items of the component.
    #[serde(default)]
    pub items: Vec<CollapsibleItem>,
}

impl Collapsible {
    /// Creates a collapsible from its items.
    pub fn new(items: impl IntoIterator<Item = CollapsibleItem>) -> Self {
        Self {
            kind: ComponentType::Collapsible,
            id: None,
            items: items.into_iter().collect(),
        }
    }
}

/// An item that can be expanded to show other components.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CollapsibleItem {
    /// The label of the item, between 1 and 100 characters.
    pub label: String,
    /// The description of the item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether the item is expanded when the message is first displayed. Defaults to false.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expanded: Option<bool>,
    /// The components shown when the item is expanded. These can be action rows, sections, text
    /// displays, media galleries, files and separators.
    #[serde(default)]
    pub components: Vec<Component>,
}

impl CollapsibleItem {
    /// Creates an item from its label and content.
    pub fn new(label: impl Into<String>, components: impl IntoIterator<Item = Component>) -> Self {
        Self {
            label: label.into(),
            components: components.into_iter().collect(),
            ..Default::default()
        }
    }
}

setters!(CollapsibleItem {
    description: String,
    expanded: bool
});

/// A component that adds a label and description to an input in a modal.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Label {
    /// The type of the label.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The label's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The label's text, up to 45 characters.
    pub label: String,
    /// The label's description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The labelled component.
    pub component: Box<Component>,
}

impl Label {
    /// Creates a label for a component.
    pub fn new(label: impl Into<String>, component: impl Into<Component>) -> Self {
        Self {
            kind: ComponentType::Label,
            id: None,
            label: label.into(),
            description: None,
            component: Box::new(component.into()),
        }
    }
}

setters!(Label {
    description: String
});

// ---- interactive (messages) ----------------------------------------------------------

/// A button that can be clicked.
#[apply(component_model)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Button {
    /// The type of the button.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The button's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The button's style.
    #[serde(default)]
    pub style: ButtonStyle,
    /// The text shown on the button, up to 80 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The emoji shown on the button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<PartialEmoji>,
    /// The custom ID of the button, between 1 and 100 characters. This is required unless the
    /// style is link or premium.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    /// The ID of the SKU to purchase. This is only used by premium buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sku_id: Option<Snowflake>,
    /// The URL to open. This is only used by link buttons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Whether the button is disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
}

impl Button {
    /// Creates a button that sends an interaction.
    pub fn new(style: ButtonStyle, custom_id: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::Button,
            style,
            custom_id: Some(custom_id.into()),
            ..Default::default()
        }
    }

    /// Creates a button that opens a URL.
    pub fn link(url: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::Button,
            style: ButtonStyle::Link,
            url: Some(url.into()),
            ..Default::default()
        }
    }

    /// Creates a button that opens the purchase screen of a SKU.
    pub fn premium(sku_id: Snowflake) -> Self {
        Self {
            kind: ComponentType::Button,
            style: ButtonStyle::Premium,
            sku_id: Some(sku_id),
            ..Default::default()
        }
    }
}

setters!(Button {
    id: u32,
    label: String,
    emoji: PartialEmoji,
    disabled: bool
});

/// An option of a string select menu.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SelectOption {
    /// The text shown for the option, up to 100 characters.
    pub label: String,
    /// The value sent when the option is selected, up to 100 characters.
    pub value: String,
    /// The description of the option.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The emoji shown with the option.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<PartialEmoji>,
    /// Whether the option is selected by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<bool>,
}

impl SelectOption {
    /// Creates an option with the given label and value.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            ..Default::default()
        }
    }
}

setters!(SelectOption {
    description: String,
    emoji: PartialEmoji,
    default: bool
});

/// A value that is selected by default in a user, role, mentionable or channel select menu.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectDefaultValue {
    /// The ID of the user, role or channel.
    pub id: Snowflake,
    /// The type of entity the ID refers to.
    #[serde(rename = "type")]
    pub kind: SelectDefaultValueType,
}

/// A select menu with options defined by the app.
#[apply(component_model)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StringSelect {
    /// The type of the select menu.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The select menu's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the select menu, between 1 and 100 characters.
    pub custom_id: String,
    /// The options to choose from, up to 25.
    #[serde(default)]
    pub options: Vec<SelectOption>,
    /// The text shown when nothing is selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    /// The minimum number of options that must be selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<u8>,
    /// The maximum number of options that can be selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<u8>,
    /// Whether a selection is required in a modal. Defaults to true.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Whether the select menu is disabled. This is not supported in modals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
}

impl StringSelect {
    /// Creates the component with the given custom ID and options.
    pub fn new(
        custom_id: impl Into<String>,
        options: impl IntoIterator<Item = SelectOption>,
    ) -> Self {
        Self {
            kind: ComponentType::StringSelect,
            custom_id: custom_id.into(),
            options: options.into_iter().collect(),
            ..Default::default()
        }
    }
}

setters!(StringSelect {
    placeholder: String,
    min_values: u8,
    max_values: u8,
    required: bool,
    disabled: bool
});

/// Declares the select menus whose options are chosen by Discord.
macro_rules! entity_select {
    ($($(#[$meta:meta])* $name:ident = $kind:ident $({ $($extra:tt)* })?;)*) => {$(
        $(#[$meta])*
        #[apply(component_model)]
        #[derive(Debug, Clone, Default, Serialize, Deserialize)]
        pub struct $name {
            /// The type of the select menu.
            #[serde(rename = "type", default)]
            pub kind: ComponentType,
            /// The select menu's ID.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub id: Option<u32>,
            /// The custom ID of the select menu, between 1 and 100 characters.
            pub custom_id: String,
            $($($extra)*)?
            /// The text shown when nothing is selected.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub placeholder: Option<String>,
            /// The values that are selected by default.
            #[serde(default, skip_serializing_if = "Vec::is_empty")]
            pub default_values: Vec<SelectDefaultValue>,
            /// The minimum number of values that must be selected.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub min_values: Option<u8>,
            /// The maximum number of values that can be selected.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub max_values: Option<u8>,
            /// Whether a selection is required in a modal. Defaults to true.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub required: Option<bool>,
            /// Whether the select menu is disabled. This is not supported in modals.
            #[serde(default, skip_serializing_if = "Option::is_none")]
            pub disabled: Option<bool>,
        }

        impl $name {
            /// Creates the component with the given custom ID.
            pub fn new(custom_id: impl Into<String>) -> Self {
                Self { kind: ComponentType::$kind, custom_id: custom_id.into(), ..Default::default() }
            }

            /// Adds a value that is selected by default.
            pub fn default_value(mut self, id: Snowflake, kind: SelectDefaultValueType) -> Self {
                self.default_values.push(SelectDefaultValue { id, kind });
                self
            }
        }

        setters!($name { placeholder: String, min_values: u8, max_values: u8, required: bool, disabled: bool });
    )*};
}

entity_select! {
    /// A select menu with the users of the guild.
    UserSelect = UserSelect;
    /// A select menu with the roles of the guild.
    RoleSelect = RoleSelect;
    /// A select menu with the users and roles of the guild.
    MentionableSelect = MentionableSelect;
    /// A select menu with the channels of the guild.
    ChannelSelect = ChannelSelect {
        /// The types of channels that can be selected. Every type is available if this is empty.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pub channel_types: Vec<ChannelType>,
    };
}

/// A button that opens a menu with additional actions. It can contain up to eight actions.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverflowMenu {
    /// The type of the overflow menu.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The overflow menu's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The groups of actions in the menu, up to eight.
    #[serde(default)]
    pub groups: Vec<OverflowMenuGroup>,
}

impl OverflowMenu {
    /// Creates an overflow menu from its groups.
    pub fn new(groups: impl IntoIterator<Item = OverflowMenuGroup>) -> Self {
        Self {
            kind: ComponentType::OverflowMenu,
            id: None,
            groups: groups.into_iter().collect(),
        }
    }

    /// Creates an overflow menu with a single group that has no label.
    pub fn items(items: impl IntoIterator<Item = MenuActionItem>) -> Self {
        Self::new([OverflowMenuGroup::new(items)])
    }
}

/// A group of actions in an overflow menu.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OverflowMenuGroup {
    /// The header shown above the group, between 1 and 80 characters.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The actions in the group.
    #[serde(default)]
    pub components: Vec<Component>,
}

impl OverflowMenuGroup {
    /// Creates a group from its actions.
    pub fn new(items: impl IntoIterator<Item = MenuActionItem>) -> Self {
        Self {
            label: None,
            components: items.into_iter().map(Component::from).collect(),
        }
    }
}

setters!(OverflowMenuGroup { label: String });

/// An action in an overflow menu.
#[apply(component_model)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MenuActionItem {
    /// The type of the menu action item.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The menu action item's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the action, between 1 and 100 characters. This is required unless the
    /// style is link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_id: Option<String>,
    /// The text shown for the action, between 1 and 80 characters.
    pub label: String,
    /// The action's style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<MenuActionItemStyle>,
    /// The action's description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The URL to open. This is only used by link actions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The emoji shown with the action.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emoji: Option<PartialEmoji>,
    /// Whether the action is disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<bool>,
}

impl MenuActionItem {
    /// Creates an action that sends an interaction.
    pub fn new(custom_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::MenuActionItem,
            custom_id: Some(custom_id.into()),
            label: label.into(),
            ..Default::default()
        }
    }

    /// Creates a button that opens a URL.
    pub fn link(url: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::MenuActionItem,
            style: Some(MenuActionItemStyle::Link),
            url: Some(url.into()),
            label: label.into(),
            ..Default::default()
        }
    }
}

setters!(MenuActionItem {
    id: u32,
    style: MenuActionItemStyle,
    description: String,
    emoji: PartialEmoji,
    disabled: bool
});

interactive!(
    Button,
    StringSelect,
    UserSelect,
    RoleSelect,
    MentionableSelect,
    ChannelSelect,
    MenuActionItem
);

// ---- modal inputs --------------------------------------------------------------------

/// A field for entering text in a modal.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TextInput {
    /// The type of the text input.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The text input's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the text input, between 1 and 100 characters.
    pub custom_id: String,
    /// Whether the input has a single line or multiple lines.
    #[serde(default)]
    pub style: TextInputStyle,
    /// The minimum length of the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u16>,
    /// The maximum length of the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u16>,
    /// Whether the input must be filled in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// The text the input is filled with beforehand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// The text shown when the input is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

impl TextInput {
    /// Creates a text input with the given custom ID and style.
    pub fn new(custom_id: impl Into<String>, style: TextInputStyle) -> Self {
        Self {
            kind: ComponentType::TextInput,
            custom_id: custom_id.into(),
            style,
            ..Default::default()
        }
    }
}

setters!(TextInput {
    min_length: u16,
    max_length: u16,
    required: bool,
    value: String,
    placeholder: String
});

/// A field for uploading files in a modal.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FileUpload {
    /// The type of the file upload.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The file upload's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the file upload, between 1 and 100 characters.
    pub custom_id: String,
    /// The minimum number of files that must be uploaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<u8>,
    /// The maximum number of files that can be uploaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<u8>,
    /// Whether a file must be uploaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// The accepted file types. These can be ``image``, ``video``, ``audio`` or file extensions
    /// that start with a dot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub file_types: Vec<String>,
}

impl FileUpload {
    /// Creates the component with the given custom ID.
    pub fn new(custom_id: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::FileUpload,
            custom_id: custom_id.into(),
            ..Default::default()
        }
    }
}

setters!(FileUpload {
    min_values: u8,
    max_values: u8,
    required: bool
});

/// An option of a radio group or checkbox group.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChoiceOption {
    /// The value sent when the option is selected.
    pub value: String,
    /// The text shown for the option.
    pub label: String,
    /// The description of the option.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether the option is selected by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<bool>,
}

impl ChoiceOption {
    /// Creates an option with the given label and value.
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            ..Default::default()
        }
    }
}

setters!(ChoiceOption {
    description: String,
    default: bool
});

/// A group of two to ten options from which one can be chosen.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RadioGroup {
    /// The type of the radio group.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The radio group's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the radio group, between 1 and 100 characters.
    pub custom_id: String,
    /// The options to choose from.
    #[serde(default)]
    pub options: Vec<ChoiceOption>,
    /// Whether an option must be selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

impl RadioGroup {
    /// Creates the component with the given custom ID and options.
    pub fn new(
        custom_id: impl Into<String>,
        options: impl IntoIterator<Item = ChoiceOption>,
    ) -> Self {
        Self {
            kind: ComponentType::RadioGroup,
            custom_id: custom_id.into(),
            options: options.into_iter().collect(),
            ..Default::default()
        }
    }
}

setters!(RadioGroup { required: bool });

/// A group of one to ten options from which several can be chosen.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CheckboxGroup {
    /// The type of the checkbox group.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The checkbox group's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the checkbox group, between 1 and 100 characters.
    pub custom_id: String,
    /// The options to choose from.
    #[serde(default)]
    pub options: Vec<ChoiceOption>,
    /// The minimum number of options that must be selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_values: Option<u8>,
    /// The maximum number of options that can be selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_values: Option<u8>,
    /// Whether an option must be selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
}

impl CheckboxGroup {
    /// Creates the component with the given custom ID and options.
    pub fn new(
        custom_id: impl Into<String>,
        options: impl IntoIterator<Item = ChoiceOption>,
    ) -> Self {
        Self {
            kind: ComponentType::CheckboxGroup,
            custom_id: custom_id.into(),
            options: options.into_iter().collect(),
            ..Default::default()
        }
    }
}

setters!(CheckboxGroup {
    min_values: u8,
    max_values: u8,
    required: bool
});

/// A single checkbox in a modal.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Checkbox {
    /// The type of the checkbox.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The checkbox's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the checkbox, between 1 and 100 characters.
    pub custom_id: String,
    /// Whether the checkbox is checked by default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<bool>,
}

impl Checkbox {
    /// Creates the component with the given custom ID.
    pub fn new(custom_id: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::Checkbox,
            custom_id: custom_id.into(),
            ..Default::default()
        }
    }
}

setters!(Checkbox { default: bool });

/// A field for choosing a colour in a modal.
#[apply(attachable)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ColorPicker {
    /// The type of the colour picker.
    #[serde(rename = "type", default)]
    pub kind: ComponentType,
    /// The colour picker's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    /// The custom ID of the colour picker, between 1 and 100 characters.
    pub custom_id: String,
    /// Whether a colour must be chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// The colour selected by default, as an RGB integer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<u32>,
}

impl ColorPicker {
    /// Creates the component with the given custom ID.
    pub fn new(custom_id: impl Into<String>) -> Self {
        Self {
            kind: ComponentType::ColorPicker,
            custom_id: custom_id.into(),
            ..Default::default()
        }
    }
}

setters!(ColorPicker {
    required: bool,
    default: u32
});

// ---- any component -------------------------------------------------------------------

/// Declares the [`Component`] enum, and the conversions between it and the component types.
macro_rules! components {
    ($($variant:ident($ty:ty) = $kind:ident),* $(,)?) => {
        /// Any component; (de)serialized by its `type`.
        #[derive(Debug, Clone)]
        pub enum Component {
            $(
                #[doc = concat!("A [`", stringify!($ty), "`] component.")]
                $variant($ty),
            )*
            /// A component type this library doesn't know, or one that
            /// didn't match its documented structure.
            Unknown(Value),
        }

        $(
            impl From<$ty> for Component {
                /// Wraps the component.
                fn from(component: $ty) -> Self {
                    Self::$variant(component)
                }
            }

            impl TryFrom<Component> for $ty {
                /// The component itself, which is returned if it has a different type.
                type Error = Component;

                /// Returns the component if it has the expected type.
                fn try_from(component: Component) -> Result<Self, Component> {
                    match component {
                        Component::$variant(inner) => Ok(inner),
                        other => Err(other),
                    }
                }
            }
        )*

        impl Component {
            /// Returns the type of the component.
            pub fn kind(&self) -> ComponentType {
                match self {
                    $(Self::$variant(_) => ComponentType::$kind,)*
                    Self::Unknown(value) => ComponentType::from_value(
                        value.get("type").and_then(Value::as_u64).and_then(|v| u8::try_from(v).ok()).unwrap_or(0),
                    ),
                }
            }

            /// Converts the component to JSON.
            fn to_json(&self) -> Result<Value, serde_json::Error> {
                let mut value = match self {
                    $(Self::$variant(component) => serde_json::to_value(component)?,)*
                    Self::Unknown(value) => return Ok(value.clone()),
                };
                if let Value::Object(map) = &mut value {
                    map.insert("type".into(), self.kind().value().into());
                }
                Ok(value)
            }

            /// Creates a component from JSON. Unrecognised components are kept as JSON.
            fn from_json(value: Value) -> Self {
                let kind = value.get("type").and_then(Value::as_u64).and_then(|v| u8::try_from(v).ok());
                let parsed = match kind.map(ComponentType::from_value) {
                    $(Some(ComponentType::$kind) => serde_json::from_value::<$ty>(value.clone()).map(|mut c| {
                        c.kind = ComponentType::$kind;
                        Self::$variant(c)
                    }),)*
                    _ => return Self::Unknown(value),
                };
                parsed.unwrap_or(Self::Unknown(value))
            }
        }

        #[cfg(feature = "http")]
        impl crate::internal::models::Attach for Component {
            /// Attaches the HTTP client to the value and everything inside it.
            fn attach(&mut self, http: &crate::internal::http::Http) {
                match self {
                    $(Self::$variant(component) => component.attach(http),)*
                    Self::Unknown(_) => {}
                }
            }
        }
    };
}

components! {
    ActionRow(ActionRow) = ActionRow,
    Button(Button) = Button,
    StringSelect(StringSelect) = StringSelect,
    TextInput(TextInput) = TextInput,
    UserSelect(UserSelect) = UserSelect,
    RoleSelect(RoleSelect) = RoleSelect,
    MentionableSelect(MentionableSelect) = MentionableSelect,
    ChannelSelect(ChannelSelect) = ChannelSelect,
    Section(Section) = Section,
    TextDisplay(TextDisplay) = TextDisplay,
    Thumbnail(Thumbnail) = Thumbnail,
    MediaGallery(MediaGallery) = MediaGallery,
    File(FileComponent) = File,
    Separator(Separator) = Separator,
    Container(Container) = Container,
    Label(Label) = Label,
    FileUpload(FileUpload) = FileUpload,
    RadioGroup(RadioGroup) = RadioGroup,
    CheckboxGroup(CheckboxGroup) = CheckboxGroup,
    Checkbox(Checkbox) = Checkbox,
    Collapsible(Collapsible) = Collapsible,
    OverflowMenu(OverflowMenu) = OverflowMenu,
    MenuActionItem(MenuActionItem) = MenuActionItem,
    ColorPicker(ColorPicker) = ColorPicker,
}

impl Serialize for Component {
    /// Serializes the value in the format used by Discord.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_json()
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Component {
    /// Deserializes the value from the format used by Discord.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Value::deserialize(deserializer).map(Self::from_json)
    }
}

impl From<&str> for Component {
    /// Creates a text display from a string.
    fn from(content: &str) -> Self {
        TextDisplay::new(content).into()
    }
}

/// Implements ``children`` for a component type.
macro_rules! component_children {
    ($model:ident, $this:ident => $children:expr) => {
        impl $model {
            /// Returns the components that are directly inside the component.
            pub fn children(&$this) -> Vec<&Component> {
                $children
            }
        }
    };
}

component_children!(ActionRow, self => self.components.iter().collect());
component_children!(Section, self => self.components.iter().chain([&*self.accessory]).collect());
component_children!(Container, self => self.components.iter().collect());
component_children!(Collapsible, self => self.items.iter().flat_map(|item| &item.components).collect());
component_children!(OverflowMenu, self => self.groups.iter().flat_map(|group| &group.components).collect());
component_children!(Label, self => vec![&*self.component]);
component_children!(CollapsibleItem, self => self.components.iter().collect());
component_children!(OverflowMenuGroup, self => self.components.iter().collect());

impl Component {
    /// Returns the components that are directly inside the component.
    pub fn children(&self) -> Vec<&Component> {
        match self {
            Self::ActionRow(row) => row.children(),
            Self::Section(section) => section.children(),
            Self::Container(container) => container.children(),
            Self::Collapsible(collapsible) => collapsible.children(),
            Self::OverflowMenu(menu) => menu.children(),
            Self::Label(label) => label.children(),
            _ => Vec::new(),
        }
    }

    /// Returns the components that are directly inside the component, for editing.
    #[cfg_attr(not(feature = "http"), allow(dead_code))]
    pub(crate) fn children_mut(&mut self) -> Vec<&mut Component> {
        match self {
            Self::ActionRow(row) => row.components.iter_mut().collect(),
            Self::Section(section) => section
                .components
                .iter_mut()
                .chain([&mut *section.accessory])
                .collect(),
            Self::Container(container) => container.components.iter_mut().collect(),
            Self::Collapsible(collapsible) => collapsible
                .items
                .iter_mut()
                .flat_map(|item| &mut item.components)
                .collect(),
            Self::OverflowMenu(menu) => menu
                .groups
                .iter_mut()
                .flat_map(|group| &mut group.components)
                .collect(),
            Self::Label(label) => vec![&mut *label.component],
            _ => Vec::new(),
        }
    }

    /// Returns the component and every component inside it.
    pub fn walk(&self) -> Vec<&Component> {
        let mut out = vec![self];
        for child in self.children() {
            out.extend(child.walk());
        }
        out
    }

    /// Returns the component as an interactive component, if it is one.
    pub fn as_interactive(&self) -> Option<&dyn Interactive> {
        match self {
            Self::Button(c) => Some(c),
            Self::StringSelect(c) => Some(c),
            Self::UserSelect(c) => Some(c),
            Self::RoleSelect(c) => Some(c),
            Self::MentionableSelect(c) => Some(c),
            Self::ChannelSelect(c) => Some(c),
            Self::MenuActionItem(c) => Some(c),
            _ => None,
        }
    }

    /// Returns the component as an interactive component for editing, if it is one.
    #[cfg_attr(not(feature = "http"), allow(dead_code))]
    pub(crate) fn as_interactive_mut(&mut self) -> Option<&mut dyn Interactive> {
        match self {
            Self::Button(c) => Some(c),
            Self::StringSelect(c) => Some(c),
            Self::UserSelect(c) => Some(c),
            Self::RoleSelect(c) => Some(c),
            Self::MentionableSelect(c) => Some(c),
            Self::ChannelSelect(c) => Some(c),
            Self::MenuActionItem(c) => Some(c),
            _ => None,
        }
    }

    /// Returns the custom ID of the component, if it has one.
    pub fn custom_id(&self) -> Option<&str> {
        match self {
            Self::TextInput(c) => Some(&c.custom_id),
            Self::FileUpload(c) => Some(&c.custom_id),
            Self::RadioGroup(c) => Some(&c.custom_id),
            Self::CheckboxGroup(c) => Some(&c.custom_id),
            Self::Checkbox(c) => Some(&c.custom_id),
            Self::ColorPicker(c) => Some(&c.custom_id),
            other => other.as_interactive().and_then(Interactive::custom_id),
        }
    }

    /// Sets the ID of the message the component is attached to.
    #[cfg_attr(not(feature = "http"), allow(dead_code))]
    pub(crate) fn set_message_id(&mut self, message_id: Snowflake) {
        if let Some(interactive) = self.as_interactive_mut() {
            interactive.set_message_id(message_id);
        }
        for child in self.children_mut() {
            child.set_message_id(message_id);
        }
    }
}

/// Finds the component with the given custom ID, including components inside others.
pub fn find_component<'a>(components: &'a [Component], custom_id: &str) -> Option<&'a Component> {
    components
        .iter()
        .flat_map(Component::walk)
        .find(|component| component.custom_id() == Some(custom_id))
}

/// Sets the ID of the message for every component, including components inside others.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
pub(crate) fn set_message_id(components: &mut [Component], message_id: Snowflake) {
    for component in components {
        component.set_message_id(message_id);
    }
}

/// Builds the cached data of every component. Returns the data along with the custom ID of its
/// component.
#[cfg_attr(not(feature = "http"), allow(dead_code))]
pub(crate) async fn build_cache_data(
    components: &[Component],
) -> crate::internal::Result<Vec<(String, Value)>> {
    let mut builders = Vec::new();
    for component in components.iter().flat_map(Component::walk) {
        if let Some(interactive) = component.as_interactive()
            && let (Some(custom_id), Some(builder)) =
                (interactive.custom_id(), interactive.cache_data_builder())
        {
            builders.push((custom_id.to_owned(), builder.build()));
        }
    }
    let mut data = Vec::with_capacity(builders.len());
    for (custom_id, future) in builders {
        data.push((custom_id, future.await?));
    }
    Ok(data)
}

// ---- component embeds ----------------------------------------------------------------

/// Link preview made of components (Link Previews > Component Embeds): the
/// JSON a website serves so Discord shows a component layout instead of the
/// usual embed when one of its links is posted. In the message API, Discord
/// returns the rendered layout in [`Embed::components`](super::Embed::components).
///
/// ```
/// use rcrd::internal::models::component::*;
///
/// let embed = ComponentEmbed::new(
///     Container::new([
///         "# Patch Notes".into(),
///         ActionRow::new([Button::link("https://example.com/notes").label("Read").into()]).into(),
///     ])
///     .accent_color(0x5865F2),
/// );
/// embed.validate().unwrap();
/// assert!(embed.to_script_tag().unwrap().starts_with("<script id=\"discord:component-embed\""));
/// ```
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentEmbed {
    /// The single top-level container.
    pub component: Container,
}

/// Why a [`ComponentEmbed`] would be rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentEmbedError(pub String);

impl std::fmt::Display for ComponentEmbedError {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ComponentEmbedError {}

impl ComponentEmbed {
    /// The maximum size of the embed as JSON, in bytes.
    pub const MAX_BYTES: usize = 3000;
    /// The maximum number of components, including the container.
    pub const MAX_COMPONENTS: usize = 40;
    /// The maximum number of items in all media galleries.
    pub const MAX_GALLERY_ITEMS: usize = 10;

    /// Creates an embed from a container.
    pub fn new(container: Container) -> Self {
        let mut component = container;
        component.kind = ComponentType::Container;
        Self { component }
    }

    /// Converts the embed to JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string(
            &serde_json::json!({ "component": Component::Container(self.component.clone()) }),
        )
        .unwrap_or_default()
    }

    /// Converts the embed to a ``<script>`` element that can be placed in the ``<head>`` of a web
    /// page. The embed is checked with [`validate`](Self::validate) first.
    pub fn to_script_tag(&self) -> Result<String, ComponentEmbedError> {
        self.validate()?;
        let json = self.to_json().replace('<', "\\u003c");
        if json.len() > Self::MAX_BYTES {
            return Err(ComponentEmbedError(format!(
                "payload is {} bytes once escaped; the limit is {}",
                json.len(),
                Self::MAX_BYTES
            )));
        }
        Ok(format!(
            "<script id=\"discord:component-embed\" type=\"application/json\">{json}</script>"
        ))
    }

    /// Checks whether Discord would accept the embed. This includes the types, the number of
    /// components and the size of the embed.
    pub fn validate(&self) -> Result<(), ComponentEmbedError> {
        let err = |message: String| Err(ComponentEmbedError(message));
        let root = Component::Container(self.component.clone());
        let all = root.walk();
        if all.len() > Self::MAX_COMPONENTS {
            return err(format!(
                "{} components; the limit is {}",
                all.len(),
                Self::MAX_COMPONENTS
            ));
        }
        let mut gallery_items = 0;
        for (index, component) in all.iter().enumerate() {
            match component {
                Component::Container(_) if index > 0 => {
                    return err("a container can't contain another container".into());
                }
                Component::Container(_)
                | Component::ActionRow(_)
                | Component::Section(_)
                | Component::TextDisplay(_)
                | Component::Thumbnail(_)
                | Component::Separator(_) => {}
                Component::MediaGallery(gallery) => gallery_items += gallery.items.len(),
                Component::Button(button) => {
                    if button.style != ButtonStyle::Link
                        || button.url.as_deref().is_none_or(str::is_empty)
                        || button.custom_id.is_some()
                        || button.sku_id.is_some()
                    {
                        return err(
                            "buttons must be link buttons (style 5, a url, no custom_id or sku_id)"
                                .into(),
                        );
                    }
                    if button.label.is_none() && button.emoji.is_none() {
                        return err("buttons need a label, an emoji or both".into());
                    }
                }
                other => {
                    return err(format!(
                        "{:?} components can't be used in component embeds",
                        other.kind()
                    ));
                }
            }
        }
        if gallery_items > Self::MAX_GALLERY_ITEMS {
            return err(format!(
                "{gallery_items} media gallery items; the limit is {} per embed",
                Self::MAX_GALLERY_ITEMS
            ));
        }
        let size = self.to_json().len();
        if size > Self::MAX_BYTES {
            return err(format!(
                "payload is {size} bytes; the limit is {}",
                Self::MAX_BYTES
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Checks round trip keeps types and unknowns.
    #[test]
    fn round_trip_keeps_types_and_unknowns() {
        let raw = json!([
            {"type": 1, "id": 1, "components": [
                {"type": 2, "style": 1, "custom_id": "a", "label": "A"},
                {"type": 25, "groups": [{"label": "More", "components": [
                    {"type": 26, "custom_id": "edit", "label": "Edit"},
                    {"type": 26, "style": 3, "url": "https://x.y", "label": "Open"}
                ]}]}
            ]},
            {"type": 24, "items": [{"label": "Details", "expanded": true, "components": [{"type": 10, "content": "hi"}]}]},
            {"type": 99, "whatever": true},
            {"type": 2, "style": "not a style"}
        ]);
        let components: Vec<Component> = serde_json::from_value(raw.clone()).unwrap();
        assert!(matches!(components[0], Component::ActionRow(_)));
        assert!(matches!(components[1], Component::Collapsible(_)));
        assert!(matches!(components[2], Component::Unknown(_)));
        assert!(
            matches!(components[3], Component::Unknown(_)),
            "malformed components don't fail the message"
        );
        assert_eq!(serde_json::to_value(&components).unwrap(), raw);

        let ids: Vec<_> = components
            .iter()
            .flat_map(Component::walk)
            .filter_map(Component::custom_id)
            .collect();
        assert_eq!(ids, ["a", "edit"]);
        assert!(matches!(
            find_component(&components, "edit"),
            Some(Component::MenuActionItem(_))
        ));
    }

    /// Checks builders serialize with type.
    #[test]
    fn builders_serialize_with_type() {
        let section = Section::new(
            ["Hello".into()],
            Thumbnail::new("https://x.y/a.png").size(ThumbnailSize::Small),
        );
        assert_eq!(
            serde_json::to_value(Component::from(section)).unwrap(),
            json!({"type": 9, "components": [{"type": 10, "content": "Hello"}],
                   "accessory": {"type": 11, "media": {"url": "https://x.y/a.png"}, "size": 4}})
        );
        assert_eq!(
            PartialEmoji::from("<a:wave:123>"),
            PartialEmoji {
                id: Some(Snowflake(123)),
                name: Some("wave".into()),
                animated: Some(true)
            }
        );
        assert_eq!(PartialEmoji::from("🔥").name.as_deref(), Some("🔥"));
    }

    /// Runs a future until it completes.
    fn block_on<F: Future>(future: F) -> F::Output {
        let mut future = std::pin::pin!(future);
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        loop {
            if let std::task::Poll::Ready(output) = future.as_mut().poll(&mut context) {
                return output;
            }
        }
    }

    /// Checks cache data builders run per custom ID.
    #[test]
    fn cache_data_builders_run_per_custom_id() {
        let row = ActionRow::new([
            Button::new(ButtonStyle::Primary, "a")
                .cache_data(CacheData::value(json!(1)))
                .into(),
            Button::new(ButtonStyle::Primary, "b").into(),
            OverflowMenu::items([MenuActionItem::new("c", "C")
                .cache_data(CacheData::new(|| async { json!({"x": 2}) }))])
            .into(),
        ]);
        let data = block_on(build_cache_data(&[row.into()])).unwrap();
        assert_eq!(
            data,
            vec![
                ("a".to_owned(), json!(1)),
                ("c".to_owned(), json!({"x": 2}))
            ]
        );
    }

    /// Checks component embed limits.
    #[test]
    fn component_embed_limits() {
        let ok = ComponentEmbed::new(Container::new([Section::new(
            ["# Title".into()],
            Button::link("https://x.y").label("Open"),
        )
        .into()]));
        ok.validate().unwrap();

        let bad = |container: Container| ComponentEmbed::new(container).validate().unwrap_err().0;
        assert!(
            bad(Container::new([ActionRow::new([Button::new(
                ButtonStyle::Primary,
                "x"
            )
            .label("x")
            .into()])
            .into()]))
            .contains("link")
        );
        assert!(bad(Container::new([Container::new([]).into()])).contains("container"));
        assert!(bad(Container::new([StringSelect::new("s", []).into()])).contains("can't be used"));
        let collapsible = Collapsible::new([CollapsibleItem::new("More", ["text".into()])]);
        assert!(bad(Container::new([collapsible.into()])).contains("Collapsible"));
        let menu = OverflowMenu::items([MenuActionItem::link("https://x.y", "Open")]);
        assert!(
            bad(Container::new([ActionRow::new([menu.into()]).into()])).contains("OverflowMenu")
        );
        let gallery = MediaGallery::new(
            (0..11).map(|i| MediaGalleryItem::new(format!("https://x.y/{i}.png"))),
        );
        assert!(bad(Container::new([gallery.into()])).contains("gallery"));
        assert!(bad(Container::new((0..40).map(|_| Component::from("x")))).contains("components"));
    }
}
