//! Endpoint methods on [`super::Http`], grouped by API resource.
//!
//! Conventions:
//! * Methods are named after the route in the API reference (`get_guild`,
//!   `list_guild_members`, `execute_webhook`, ...).
//! * Routes with many optional parameters take a params struct implementing
//!   `Default`; set what you need with struct update syntax.
//! * `Option<Option<T>>` fields: `None` leaves the field out, `Some(None)`
//!   sends `null` (to clear a value), `Some(Some(v))` sends `v`.
//! * `reason` is sent as the `X-Audit-Log-Reason` header.

pub mod application;
pub mod channel;
pub mod command;
pub mod emoji;
pub mod gateway;
pub mod guild;
pub mod interaction;
pub mod message;
pub mod stage;
pub mod sticker;
pub mod user;
pub mod voice;
pub mod webhook;

pub use application::*;
pub use channel::*;
pub use command::*;
pub use gateway::*;
pub use guild::*;
pub use message::*;
pub use stage::*;
pub use user::*;
pub use voice::*;
pub use webhook::*;

/// Whether an optional field has no value, in which case it is not serialized.
pub(crate) fn is_none<T>(value: &Option<T>) -> bool {
    value.is_none()
}
