//! The pure-Rust Discord API wrapper. The PyO3 bindings in `src/` wrap these
//! types; nothing in here depends on Python.
//!
//! Layout:
//! * [`models`] — resource objects shared by REST and the gateway (always on).
//! * [`http`] — REST client, rate limiting and endpoints (`http` feature).
//! * [`gateway`] — shards, intents and dispatch events (`gateway` feature).
//! * [`voice`] — voice gateway, UDP transport and encryption (`voice` feature).
//! * [`client`] — ties the above together (`DiscordClient`).

pub(crate) mod macros;

pub mod error;
pub mod models;

#[cfg(feature = "http")]
pub mod commands;
#[cfg(feature = "http")]
pub mod http;

#[cfg(feature = "gateway")]
pub mod cache;
#[cfg(feature = "gateway")]
pub mod gateway;

#[cfg(feature = "voice")]
pub mod voice;

pub mod client;

pub use client::DiscordClient;
pub use error::{Error, Result};

/// The name of the library.
pub const LIBRARY_NAME: &str = "rcrd";
/// The version of the library.
pub const LIBRARY_VERSION: &str = env!("CARGO_PKG_VERSION");
/// The default version of the HTTP API and gateway.
pub const API_VERSION: u8 = 10;
