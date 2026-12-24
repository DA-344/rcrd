//! Python methods of the generated model classes.
//!
//! Pattern:
//!
//! * a `#[pymethods] impl Model` block (generated attributes aren't
//!   repeated);
//! * the Rust function gets a `py_` prefix plus `#[pyo3(name = "...")]`,
//!   because the Rust method of the same name already exists on the type;
//! * a Python method never takes a field's name (it would hide the field):
//!   list fetches are `fetch_roles()` etc., `guild.roles` stays the list;
//! * clone `self` (the client is an `Arc`), call the Rust method inside
//!   [`awaitable`](super::convert::awaitable), which returns a Python
//!   awaitable, converts the result and maps errors to rcrd exceptions;
//! * the stub of every method goes in the `stubs!` block of the same file
//!   (the stub test checks names and parameters against the real methods).

// Python keyword arguments map to parameters one to one.
#![allow(clippy::too_many_arguments)]

mod application;
mod asset;
mod attachment;
pub(super) mod audit_log;
mod auto_moderation;
mod channel;
mod command;
mod embed;
mod emoji;
mod guild;
mod integration;
mod interaction;
mod invite;
mod join_request;
mod member;
mod message;
mod monetization;
mod parents;
mod references;
mod role;
mod scheduled_event;
mod soundboard;
mod stage;
mod sticker;
mod template;
mod user;
mod webhook;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::internal::models::{Emoji, ReactionEmoji};

pub(crate) struct EmojiArg(pub ReactionEmoji);

impl<'a, 'py> FromPyObject<'a, 'py> for EmojiArg {
    type Error = PyErr;

    fn extract(obj: pyo3::Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        if let Ok(text) = obj.cast::<PyString>() {
            return Ok(Self(ReactionEmoji::from(text.to_str()?)));
        }
        let emoji: Emoji = obj.extract()?;
        let name = emoji.name.unwrap_or_default();
        Ok(Self(match emoji.id {
            Some(id) => ReactionEmoji::from(format!("{name}:{id}")),
            None => ReactionEmoji::from(name),
        }))
    }
}

// Shared stub aliases for method parameters.
super::stubs::stubs! {
    "" => r#"
type EmojiLike = str | Emoji | PartialEmoji | Mapping[str, Any]
"""A Unicode emoji, a custom emoji string such as ``<:name:id>``, an :class:`Emoji`, a :class:`PartialEmoji` or the data of an emoji."""
"#
}
