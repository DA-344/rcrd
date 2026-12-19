//! Attaching the REST client to deserialized models.
//!
//! Every value that comes out of `Http::request` or a gateway event goes
//! through [`Attach::attach`], which stores the client in each
//! `#[apply(api_model)]` object, recursively. Models built by hand can get one
//! with `with_client(&http)`.

use std::cell::Cell;
use std::collections::HashMap;

use crate::internal::http::Http;

/// Stores the client in a model and in every nested model.
pub trait Attach {
    /// Attaches the HTTP client to the value and everything inside it.
    fn attach(&mut self, http: &Http);
}

/// Optional hook run after a model was attached (e.g. to copy a guild ID into
/// nested members and roles).
pub trait AfterAttach {
    /// Copies IDs that Discord leaves out to the nested objects.
    fn after_attach(&mut self);
}

impl<T: Attach> Attach for Vec<T> {
    /// Attaches the HTTP client to the value and everything inside it.
    fn attach(&mut self, http: &Http) {
        self.iter_mut().for_each(|item| item.attach(http));
    }
}

impl<T: Attach> Attach for Option<T> {
    /// Attaches the HTTP client to the value and everything inside it.
    fn attach(&mut self, http: &Http) {
        if let Some(item) = self {
            item.attach(http);
        }
    }
}

impl<T: Attach + ?Sized> Attach for Box<T> {
    /// Attaches the HTTP client to the value and everything inside it.
    fn attach(&mut self, http: &Http) {
        (**self).attach(http);
    }
}

impl<K, V: Attach> Attach for HashMap<K, V> {
    /// Attaches the HTTP client to the value and everything inside it.
    fn attach(&mut self, http: &Http) {
        self.values_mut().for_each(|item| item.attach(http));
    }
}

/// Implements [`Attach`] for types that do not contain any models.
macro_rules! nothing_to_attach {
    ($($ty:ty),* $(,)?) => {
        $(
            impl Attach for $ty {
                /// Does nothing, as the type does not contain any models.
                fn attach(&mut self, _: &Http) {}
            }
        )*
    };
}

nothing_to_attach!(
    (),
    bool,
    u8,
    u16,
    u32,
    u64,
    i64,
    f64,
    String,
    serde_json::Value,
    super::Snowflake
);

// ---- scoping: copy IDs Discord leaves out into nested objects ----------

impl AfterAttach for super::Guild {
    /// Copies IDs that Discord leaves out to the nested objects.
    fn after_attach(&mut self) {
        for role in &mut self.roles {
            role.guild_id = Some(self.id);
        }
        for emoji in &mut self.emojis {
            emoji.guild_id = Some(self.id);
        }
    }
}

impl AfterAttach for super::Message {
    /// Copies IDs that Discord leaves out to the nested objects.
    fn after_attach(&mut self) {
        // Interactive components remember their message (for cached data).
        super::component::set_message_id(&mut self.components, self.id);
        // The partial member of MESSAGE_CREATE has neither guild ID nor user.
        if let Some(member) = &mut self.member {
            member.guild_id = member.guild_id.or(self.guild_id);
            if member.user.is_none() {
                member.user = Some(self.author.clone());
            }
        }
    }
}

impl AfterAttach for super::ThreadMember {
    /// Copies IDs that Discord leaves out to the nested objects.
    fn after_attach(&mut self) {
        if let Some(member) = &mut self.member {
            member.guild_id = member.guild_id.or(self.guild_id);
        }
    }
}

impl AfterAttach for super::VoiceState {
    /// Copies IDs that Discord leaves out to the nested objects.
    fn after_attach(&mut self) {
        if let Some(member) = &mut self.member {
            member.guild_id = member.guild_id.or(self.guild_id);
        }
    }
}

// ---- autoref specialization used by the macros --------------------------
//
// `(&Probe::new(&mut field)).probe_attach(http)` resolves to `ProbeAttach`
// when the field type implements `Attach` and to the no-op fallback
// otherwise, so the macros can call it on every field without knowing which
// ones hold models.

/// A probe for model values with optional conversion or attachment support.
#[doc(hidden)]
pub struct Probe<'a, T>(Cell<Option<&'a mut T>>);

impl<'a, T> Probe<'a, T> {
    /// Creates a probe for a value.
    pub fn new(value: &'a mut T) -> Self {
        Self(Cell::new(Some(value)))
    }
}

/// The attachment operation for fields that hold models.
#[doc(hidden)]
pub trait ProbeAttach {
    /// Attaches the HTTP client if the type supports it.
    fn probe_attach(&self, http: &Http);
}

impl<T: Attach> ProbeAttach for Probe<'_, T> {
    /// Attaches the HTTP client if the type supports it.
    fn probe_attach(&self, http: &Http) {
        if let Some(value) = self.0.take() {
            value.attach(http);
        }
    }
}

/// The fallback for fields without attachment support.
#[doc(hidden)]
pub trait AttachFallback {
    /// Attaches the HTTP client if the type supports it.
    fn probe_attach(&self, _http: &Http) {}
}

impl<T> AttachFallback for &Probe<'_, T> {}

/// The post-attachment operation for models that define it.
#[doc(hidden)]
pub trait ProbeAfterAttach {
    /// Calls ``after_attach`` if the type implements it.
    fn probe_after_attach(&self);
}

impl<T: AfterAttach> ProbeAfterAttach for Probe<'_, T> {
    /// Calls ``after_attach`` if the type implements it.
    fn probe_after_attach(&self) {
        if let Some(value) = self.0.take() {
            value.after_attach();
        }
    }
}

/// The fallback for models without a post-attachment hook.
#[doc(hidden)]
pub trait AfterAttachFallback {
    /// Calls ``after_attach`` if the type implements it.
    fn probe_after_attach(&self) {}
}

impl<T> AfterAttachFallback for &Probe<'_, T> {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::internal::models::{Message, Snowflake};

    /// The message used by the tests.
    const MESSAGE: &str = r#"{
        "id": "10", "channel_id": "20", "guild_id": "30", "type": 0,
        "author": {"id": "40", "username": "a", "discriminator": "0", "global_name": null, "avatar": null},
        "member": {"roles": [], "joined_at": "2020-01-01T00:00:00Z", "deaf": false, "mute": false, "flags": 0},
        "content": "hi", "timestamp": "2020-01-01T00:00:00Z", "edited_timestamp": null,
        "tts": false, "mention_everyone": false, "mentions": [], "mention_roles": [],
        "attachments": [], "embeds": [], "pinned": false
    }"#;

    /// Checks attaches recursively and scopes.
    #[test]
    fn attaches_recursively_and_scopes() {
        let mut message: Message = serde_json::from_str(MESSAGE).unwrap();
        assert!(matches!(
            message.http(),
            Err(crate::internal::Error::NoClient)
        ));

        message.attach(&Http::without_token());
        assert!(message.http().is_ok());
        assert!(message.author.http().is_ok());
        let member = message.member.as_ref().unwrap();
        assert!(member.http().is_ok());
        assert_eq!(member.guild_id, Some(Snowflake(30)));
        assert_eq!(member.user_id(), Some(Snowflake(40)));

        let json = serde_json::to_value(&message).unwrap();
        assert!(json.get("http").is_none());
        assert!(json["author"].get("http").is_none());
    }

    /// Checks detached objects fail cleanly.
    #[tokio::test]
    async fn detached_objects_fail_cleanly() {
        let message: Message = serde_json::from_str(MESSAGE).unwrap();
        assert!(matches!(
            message.react("👍").await,
            Err(crate::internal::Error::NoClient)
        ));
    }
}
