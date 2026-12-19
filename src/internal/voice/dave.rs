//! DAVE (audio/video end-to-end encryption) plumbing.
//!
//! Discord requires DAVE for voice channels since March 1, 2026: without it
//! the voice gateway closes with 4017. This module has the wire-level pieces
//! (binary message framing, ULEB128, the protocol frame trailer) and the
//! [`DaveSession`] trait a voice connection drives. The default
//! implementation is [`DaveySession`](super::DaveySession), built on the
//! `davey` crate (MLS group handling and frame encryption).

use serde_json::Value;

use crate::internal::models::Snowflake;

/// A message the DAVE session wants to send to the voice server.
#[derive(Debug, Clone)]
pub enum DaveOutgoing {
    /// A JSON message.
    Json { op: u8, data: Value },
    /// A binary message.
    Binary { op: u8, payload: Vec<u8> },
}

/// An error raised by a DAVE session.
#[derive(Debug, Clone)]
pub struct DaveError(pub String);

impl std::fmt::Display for DaveError {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DaveError {}

/// Hooks a DAVE implementation into a voice connection.
///
/// All methods are called from the connection's tasks; they must not block
/// for long.
pub trait DaveSession: Send + 'static {
    /// Returns the highest supported version of the protocol.
    fn max_protocol_version(&self) -> u16;

    /// Prepares the session for a user and channel. This is called before identifying.
    fn init(&mut self, _user_id: Snowflake, _channel_id: Option<Snowflake>) {}

    /// Handles the protocol version chosen by the server. A value of 0 means end-to-end encryption
    /// is not used.
    fn on_session_description(&mut self, protocol_version: u16) -> Vec<DaveOutgoing>;

    /// Handles users who joined the voice channel.
    fn on_clients_connect(&mut self, _user_ids: &[Snowflake]) {}
    /// Handles a user who left the voice channel.
    fn on_client_disconnect(&mut self, _user_id: Snowflake) {}

    /// Handles a JSON message with the opcode 21, 22 or 24.
    fn handle_json(&mut self, op: u8, data: &Value) -> Vec<DaveOutgoing>;

    /// Handles a binary message with the opcode 25, 27, 29 or 30. The sequence number and opcode
    /// are not part of the payload.
    fn handle_binary(&mut self, op: u8, payload: &[u8]) -> Vec<DaveOutgoing>;

    /// Whether audio must be end-to-end encrypted.
    fn is_active(&self) -> bool;

    /// Encrypts an Opus frame.
    fn encrypt_opus(&mut self, frame: &[u8]) -> Result<Vec<u8>, DaveError>;

    /// Decrypts an Opus frame received from a user.
    fn decrypt_opus(&mut self, user_id: Snowflake, frame: &[u8]) -> Result<Vec<u8>, DaveError>;
}

/// The bytes at the end of every DAVE frame.
pub const MAGIC_MARKER: [u8; 2] = [0xFA, 0xFA];
/// The size of the shortened authentication tag, in bytes.
pub const TRUNCATED_TAG_SIZE: usize = 8;

/// Whether the data looks like a DAVE frame.
pub fn is_protocol_frame(frame: &[u8]) -> bool {
    frame.len() > TRUNCATED_TAG_SIZE + 3 && frame.ends_with(&MAGIC_MARKER)
}

/// Returns the key generation of a nonce, which is stored in its most significant byte.
pub const fn nonce_generation(nonce: u32) -> u8 {
    (nonce >> 24) as u8
}

/// Writes an integer in the ULEB128 format.
pub fn uleb128_encode(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7F) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// Reads an integer in the ULEB128 format. Returns the value and the number of bytes read.
pub fn uleb128_decode(bytes: &[u8]) -> Option<(u64, usize)> {
    let mut value = 0u64;
    for (index, &byte) in bytes.iter().enumerate().take(10) {
        value |= u64::from(byte & 0x7F) << (7 * index);
        if byte & 0x80 == 0 {
            return Some((value, index + 1));
        }
    }
    None
}

/// The parts of a DAVE frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolFrame<'a> {
    /// The encrypted audio.
    pub ciphertext: &'a [u8],
    /// The shortened authentication tag.
    pub tag: [u8; TRUNCATED_TAG_SIZE],
    /// The shortened nonce.
    pub nonce: u32,
    /// The position and length of the parts that are not encrypted. This is empty for Opus
    /// frames.
    pub unencrypted_ranges: Vec<(u64, u64)>,
}

impl<'a> ProtocolFrame<'a> {
    /// Parses the value from its raw form.
    pub fn parse(frame: &'a [u8]) -> Option<Self> {
        if !is_protocol_frame(frame) {
            return None;
        }
        let supplemental = usize::from(frame[frame.len() - 3]);
        if supplemental < TRUNCATED_TAG_SIZE + 4 || supplemental > frame.len() {
            return None;
        }
        let start = frame.len() - supplemental;
        let tag: [u8; TRUNCATED_TAG_SIZE] =
            frame[start..start + TRUNCATED_TAG_SIZE].try_into().ok()?;
        let mut rest = &frame[start + TRUNCATED_TAG_SIZE..frame.len() - 3];
        let (nonce, used) = uleb128_decode(rest)?;
        rest = &rest[used..];
        let mut unencrypted_ranges = Vec::new();
        while !rest.is_empty() {
            let (offset, a) = uleb128_decode(rest)?;
            let (length, b) = uleb128_decode(&rest[a..])?;
            unencrypted_ranges.push((offset, length));
            rest = &rest[a + b..];
        }
        Some(Self {
            ciphertext: &frame[..start],
            tag,
            nonce: u32::try_from(nonce).ok()?,
            unencrypted_ranges,
        })
    }

    /// Converts the frame to bytes.
    pub fn serialize(&self) -> Vec<u8> {
        let mut trailer = Vec::with_capacity(16);
        trailer.extend_from_slice(&self.tag);
        uleb128_encode(u64::from(self.nonce), &mut trailer);
        for &(offset, length) in &self.unencrypted_ranges {
            uleb128_encode(offset, &mut trailer);
            uleb128_encode(length, &mut trailer);
        }
        let supplemental = trailer.len() + 1 + MAGIC_MARKER.len();
        let mut out = Vec::with_capacity(self.ciphertext.len() + supplemental);
        out.extend_from_slice(self.ciphertext);
        out.extend_from_slice(&trailer);
        out.push(supplemental as u8);
        out.extend_from_slice(&MAGIC_MARKER);
        out
    }
}

/// Splits a binary message of the server into its sequence number, opcode and payload.
pub fn parse_server_binary(message: &[u8]) -> Option<(u16, u8, &[u8])> {
    if message.len() < 3 {
        return None;
    }
    Some((
        u16::from_be_bytes([message[0], message[1]]),
        message[2],
        &message[3..],
    ))
}

/// Creates a binary message from an opcode and a payload.
pub fn client_binary(op: u8, payload: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(payload.len() + 1);
    message.push(op);
    message.extend_from_slice(payload);
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that integers can be written and read.
    #[test]
    fn uleb128() {
        for value in [0u64, 1, 127, 128, 300, 0xFFFF_FFFF, u64::MAX] {
            let mut out = Vec::new();
            uleb128_encode(value, &mut out);
            assert_eq!(uleb128_decode(&out), Some((value, out.len())));
        }
        let mut out = Vec::new();
        uleb128_encode(624485, &mut out);
        assert_eq!(out, [0xE5, 0x8E, 0x26]);
    }

    /// Checks protocol frame round trip.
    #[test]
    fn protocol_frame_round_trip() {
        let frame = ProtocolFrame {
            ciphertext: b"ciphertext",
            tag: [1; 8],
            nonce: 0x0100_0005,
            unencrypted_ranges: vec![],
        };
        let bytes = frame.serialize();
        assert!(bytes.ends_with(&MAGIC_MARKER));
        assert_eq!(ProtocolFrame::parse(&bytes), Some(frame));
        assert_eq!(nonce_generation(0x0100_0005), 1);
    }

    /// Checks binary framing.
    #[test]
    fn binary_framing() {
        assert_eq!(
            parse_server_binary(&[0, 5, 25, 9, 9]),
            Some((5, 25, &[9u8, 9][..]))
        );
        assert_eq!(client_binary(26, &[1, 2]), vec![26, 1, 2]);
    }
}
