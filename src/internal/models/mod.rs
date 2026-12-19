//! Discord resource objects.
//!
//! These are plain data types that appear both in REST responses and in
//! gateway events (a `Message` is returned by `POST /channels/{id}/messages`
//! *and* dispatched in `MESSAGE_CREATE`). They are therefore always compiled,
//! independent of the `http`, `gateway` and `voice` features. Feature-specific
//! types (request payloads, gateway commands, voice packets) live in their own
//! modules.
//!
//! Conventions (from the API reference):
//! * `field?` (optional) and `?type` (nullable) both map to `Option<T>`.
//! * Snowflakes are [`Snowflake`]: serialized as strings, accepted as strings or
//!   integers.
//! * ISO8601 timestamps are kept as [`Timestamp`] strings.

use std::fmt;
use std::str::FromStr;

use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub mod application;
#[cfg(feature = "http")]
pub mod attach;
pub mod channel;
pub mod command;
pub mod component;
pub mod emoji;
pub mod guild;
pub mod interaction;
pub mod invite;
pub mod message;
pub mod permissions;
pub mod presence;
pub mod stage;
pub mod sticker;
pub mod user;
pub mod voice;
pub mod webhook;

pub use application::*;
#[cfg(feature = "http")]
pub use attach::{AfterAttach, Attach};
pub use channel::*;
pub use command::*;
pub use component::*;
pub use emoji::*;
pub use guild::*;
pub use interaction::*;
pub use invite::*;
pub use message::*;
pub use permissions::*;
pub use presence::*;
pub use stage::*;
pub use sticker::*;
pub use user::*;
pub use voice::*;
pub use webhook::*;

/// An ISO8601 timestamp exactly as Discord sent it.
pub type Timestamp = String;

/// A Discord snowflake ID.
///
/// Serialized as a string (as the HTTP API does) and deserialized from either a
/// string or an integer (the gateway can echo integer IDs, see "ID
/// Serialization" in the API reference).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Snowflake(pub u64);

impl Snowflake {
    /// The Discord epoch, which is 1 January 2015, in Unix milliseconds.
    pub const DISCORD_EPOCH: u64 = 1_420_070_400_000;

    /// Creates a snowflake from an integer.
    pub const fn new(id: u64) -> Self {
        Self(id)
    }

    /// Returns the snowflake as an integer.
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Returns when the snowflake was created, in Unix milliseconds.
    pub const fn timestamp_ms(self) -> u64 {
        (self.0 >> 22) + Self::DISCORD_EPOCH
    }

    /// Returns the lowest snowflake for a time in Unix milliseconds. This can be used to fetch
    /// objects created before or after a time.
    pub const fn from_timestamp_ms(timestamp_ms: u64) -> Self {
        Self(timestamp_ms.saturating_sub(Self::DISCORD_EPOCH) << 22)
    }

    /// Returns the ID of the worker that created the snowflake.
    pub const fn worker_id(self) -> u8 {
        ((self.0 & 0x3E_0000) >> 17) as u8
    }

    /// Returns the ID of the process that created the snowflake.
    pub const fn process_id(self) -> u8 {
        ((self.0 & 0x1F000) >> 12) as u8
    }

    /// Returns the number of snowflakes the process had created before, which overflows at 4096.
    pub const fn increment(self) -> u16 {
        (self.0 & 0xFFF) as u16
    }
}

impl fmt::Display for Snowflake {
    /// Formats the value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl fmt::Debug for Snowflake {
    /// Formats the value.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Snowflake({})", self.0)
    }
}

impl FromStr for Snowflake {
    /// The error returned for an invalid input.
    type Err = std::num::ParseIntError;

    /// Parses a snowflake from a string.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse().map(Self)
    }
}

impl From<u64> for Snowflake {
    /// Converts the given value.
    fn from(id: u64) -> Self {
        Self(id)
    }
}

impl From<Snowflake> for u64 {
    /// Converts the given value.
    fn from(id: Snowflake) -> Self {
        id.0
    }
}

impl Serialize for Snowflake {
    /// Serializes the value in the format used by Discord.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // A string on the wire; the newtype name lets other serializers
        // (e.g. the Python one) recognise IDs. JSON output is unchanged.
        serializer.serialize_newtype_struct("Snowflake", &self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for Snowflake {
    /// Deserializes the value from the format used by Discord.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        de_u64_lenient(deserializer).map(Self)
    }
}

/// Deserializes an integer that is sent as a number or as a string.
pub(crate) fn de_u64_lenient<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    /// Accepts Discord integer values and decimal integer strings.
    struct U64Visitor;

    impl Visitor<'_> for U64Visitor {
        /// The value decoded by this visitor.
        type Value = u64;

        /// Describes the expected value.
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("an unsigned integer or a string containing one")
        }

        /// Accepts an unsigned integer.
        fn visit_u64<E: de::Error>(self, v: u64) -> Result<u64, E> {
            Ok(v)
        }

        /// Accepts a signed integer.
        fn visit_i64<E: de::Error>(self, v: i64) -> Result<u64, E> {
            u64::try_from(v).map_err(|_| E::custom("negative value"))
        }

        /// Accepts a floating point number that holds an integer.
        fn visit_f64<E: de::Error>(self, v: f64) -> Result<u64, E> {
            if v >= 0.0 && v.fract() == 0.0 && v <= u64::MAX as f64 {
                Ok(v as u64)
            } else {
                Err(E::custom("not an unsigned integer"))
            }
        }

        /// Accepts a string that contains an integer.
        fn visit_str<E: de::Error>(self, v: &str) -> Result<u64, E> {
            v.parse().map_err(E::custom)
        }
    }

    deserializer.deserialize_any(U64Visitor)
}

/// Deserializes a field that is true whenever it is present, even if it is null.
pub(crate) fn de_present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<bool, D::Error> {
    de::IgnoredAny::deserialize(deserializer)?;
    Ok(true)
}

/// Serializes a field that is true as null. This is the counterpart of [`de_present`].
pub(crate) fn ser_present<S: Serializer>(_: &bool, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_unit()
}

/// Whether a field is false, in which case it is not serialized.
pub(crate) fn is_false(value: &bool) -> bool {
    !*value
}

/// Converts an image to the data URI expected by Discord. The media type must match the image, such
/// as ``image/png``.
pub fn image_data(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64_encode(bytes))
}

/// Encodes bytes as Base64.
pub fn base64_encode(bytes: &[u8]) -> String {
    /// The characters used by Base64.
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks snowflake parses string and int.
    #[test]
    fn snowflake_parses_string_and_int() {
        let a: Snowflake = serde_json::from_str("\"175928847299117063\"").unwrap();
        let b: Snowflake = serde_json::from_str("175928847299117063").unwrap();
        assert_eq!(a, b);
        assert_eq!(serde_json::to_string(&a).unwrap(), "\"175928847299117063\"");
    }

    /// Checks snowflake timestamp.
    #[test]
    fn snowflake_timestamp() {
        // Example from the API reference: 175928847299117063 -> 2016-04-30 11:18:25.796 UTC
        let id = Snowflake(175928847299117063);
        assert_eq!(id.timestamp_ms(), 1462015105796);
        assert_eq!(id.worker_id(), 1);
        assert_eq!(id.process_id(), 0);
        assert_eq!(id.increment(), 7);
        assert_eq!(
            Snowflake::from_timestamp_ms(1462015105796).0 >> 22,
            id.0 >> 22
        );
    }

    /// Checks base64.
    #[test]
    fn base64() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }
}
