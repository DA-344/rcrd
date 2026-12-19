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
mod channel;
mod command;
mod embed;
mod emoji;
mod guild;
mod interaction;
mod member;
mod message;
mod references;
mod role;
mod stage;
mod user;
mod webhook;

use pyo3::prelude::*;
use pyo3::types::PyString;

use crate::internal::models::{Emoji, ReactionEmoji};

/// An emoji given as a string or an ``Emoji``.
pub(crate) struct EmojiArg(pub ReactionEmoji);

impl<'a, 'py> FromPyObject<'a, 'py> for EmojiArg {
    /// The error returned when the operation fails.
    type Error = PyErr;

    /// Converts a Python argument to the Rust type.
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
