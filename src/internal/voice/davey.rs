//! [`DaveSession`] implemented with the [`davey`] crate (MLS group handling
//! and frame encryption of Discord's DAVE protocol). Used by default for
//! every voice connection.
//!
//! Message flow (DAVE whitepaper, "Voice Gateway Opcodes"):
//!
//! * Session Description / Prepare Epoch (epoch 1) with a non-zero version:
//!   (re)create the local group and send a key package (26).
//! * External Sender (25): set the gateway's external sender.
//! * Proposals (27, `[operation_type][proposals<V>]`): process them, answer
//!   with Commit Welcome (28, `[commit][welcome?]`).
//! * Announce Commit (29) / Welcome (30), `[transition_id u16][message]`:
//!   apply, prepare the transition, report Transition Ready (23). On failure
//!   report Invalid Commit Welcome (31), reset and send a new key package.
//! * Prepare Transition (21) / Execute Transition (22): switch the media
//!   keys (or to passthrough for version 0). Transition ID 0 executes at once.
//!
//! Proposals and welcomes are only accepted for users the voice gateway
//! announced through Clients Connect (11) and our own user.

use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroU16;

use serde_json::{Value, json};

use super::dave::{DaveError, DaveOutgoing, DaveSession};
use crate::internal::models::Snowflake;

/// The opcode that tells the server the client is ready for a transition.
const TRANSITION_READY: u8 = 23;
/// The opcode that sends the client's key package.
const KEY_PACKAGE: u8 = 26;
/// The opcode that sends a commit and welcome message.
const COMMIT_WELCOME: u8 = 28;
/// The opcode that reports an invalid commit or welcome message.
const INVALID_COMMIT_WELCOME: u8 = 31;

/// A DAVE session that uses the ``davey`` library. Each voice connection needs its own session.
#[derive(Default)]
pub struct DaveySession {
    /// The ID of the client's user.
    user_id: u64,
    /// The ID of the voice channel.
    channel_id: u64,
    /// The session of the library, once it has been created.
    session: Option<davey::DaveSession>,
    /// The version of the protocol used for sent audio. A value of 0 means end-to-end
    /// encryption is not used.
    protocol_version: u16,
    /// The prepared transitions and the protocol version each of them changes to.
    pending: HashMap<u16, u16>,
    /// The IDs of the users who are expected in the call.
    recognized: BTreeSet<u64>,
    /// The last error, if there was one.
    last_error: Option<String>,
}

impl std::fmt::Debug for DaveySession {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DaveySession")
            .field("protocol_version", &self.protocol_version)
            .field(
                "ready",
                &self
                    .session
                    .as_ref()
                    .is_some_and(davey::DaveSession::is_ready),
            )
            .field("privacy_code", &self.voice_privacy_code())
            .finish_non_exhaustive()
    }
}

impl DaveySession {
    /// Creates a session that is not part of a group yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the voice privacy code of the call, which users can compare with each other. This is
    /// ``None`` until the group is established.
    pub fn voice_privacy_code(&self) -> Option<&str> {
        self.session
            .as_ref()
            .and_then(davey::DaveSession::voice_privacy_code)
    }

    /// Returns the verification code of another user in the call.
    pub fn verification_code(&self, user_id: Snowflake) -> Option<String> {
        self.session.as_ref()?.get_verification_code(user_id.0).ok()
    }

    /// Returns the last error, if there was one.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Stores the last error.
    fn fail(&mut self, what: &str, error: impl std::fmt::Display) {
        self.last_error = Some(format!("{what}: {error}"));
    }

    /// Returns the IDs of the users who are expected in the group.
    fn recognized(&self) -> Vec<u64> {
        self.recognized
            .iter()
            .copied()
            .chain(std::iter::once(self.user_id))
            .collect()
    }

    /// Creates a new group for a protocol version and returns the key package to send.
    fn reset_group(&mut self, version: u16) -> Vec<DaveOutgoing> {
        let Some(version) = NonZeroU16::new(version) else {
            return Vec::new();
        };
        let result = match &mut self.session {
            Some(session) => session
                .reinit(version, self.user_id, self.channel_id, None)
                .map_err(|e| e.to_string()),
            None => davey::DaveSession::new(version, self.user_id, self.channel_id, None)
                .map(|session| self.session = Some(session))
                .map_err(|e| e.to_string()),
        };
        if let Err(error) = result {
            self.fail("creating the MLS group", error);
            return Vec::new();
        }
        self.key_package()
    }

    /// Returns the message with the client's key package.
    fn key_package(&mut self) -> Vec<DaveOutgoing> {
        let Some(session) = &mut self.session else {
            return Vec::new();
        };
        match session.create_key_package() {
            Ok(payload) => vec![DaveOutgoing::Binary {
                op: KEY_PACKAGE,
                payload,
            }],
            Err(error) => {
                self.fail("creating a key package", error);
                Vec::new()
            }
        }
    }

    /// Returns the message that tells the server the client is ready for a transition.
    fn ready(transition_id: u16) -> Vec<DaveOutgoing> {
        if transition_id == 0 {
            return Vec::new();
        }
        vec![DaveOutgoing::Json {
            op: TRANSITION_READY,
            data: json!({ "transition_id": transition_id }),
        }]
    }

    /// Prepares a transition. A transition with the ID 0 is executed immediately.
    fn prepare(&mut self, transition_id: u16, version: u16) -> Vec<DaveOutgoing> {
        let Some(session) = &mut self.session else {
            return Self::ready(transition_id);
        };
        if version == 0 {
            // Downgrade: accept unencrypted frames from now on.
            session.set_passthrough_mode(true, None);
        }
        if let Err(error) = session.prepare_transition(transition_id, version) {
            self.fail("preparing a transition", error);
            return Vec::new();
        }
        if transition_id == 0 {
            self.protocol_version = version;
        } else {
            self.pending.insert(transition_id, version);
        }
        Self::ready(transition_id)
    }

    /// Reports an invalid message and creates a new group.
    fn invalid(&mut self, transition_id: u16) -> Vec<DaveOutgoing> {
        let mut out = vec![DaveOutgoing::Json {
            op: INVALID_COMMIT_WELCOME,
            data: json!({ "transition_id": transition_id }),
        }];
        let version = self
            .session
            .as_ref()
            .map_or(self.protocol_version, |s| s.protocol_version().get());
        out.extend(self.reset_group(version));
        out
    }
}

/// Splits a payload into the transition ID and the remaining data.
fn split_transition(payload: &[u8]) -> Option<(u16, &[u8])> {
    let (id, rest) = payload.split_first_chunk::<2>()?;
    Some((u16::from_be_bytes(*id), rest))
}

/// Reads an integer from a field of a JSON object.
fn json_u16(data: &Value, key: &str) -> Option<u16> {
    data.get(key)?.as_u64().and_then(|v| u16::try_from(v).ok())
}

impl DaveSession for DaveySession {
    /// Returns the highest supported version of the protocol.
    fn max_protocol_version(&self) -> u16 {
        davey::DAVE_PROTOCOL_VERSION
    }

    /// Sets the user and channel of the session.
    fn init(&mut self, user_id: Snowflake, channel_id: Option<Snowflake>) {
        self.user_id = user_id.0;
        self.channel_id = channel_id.map_or(0, |id| id.0);
    }

    /// Updates the DAVE session from the voice server's session description.
    fn on_session_description(&mut self, protocol_version: u16) -> Vec<DaveOutgoing> {
        self.protocol_version = protocol_version;
        self.reset_group(protocol_version)
    }

    /// Adds users who joined the voice channel.
    fn on_clients_connect(&mut self, user_ids: &[Snowflake]) {
        self.recognized.extend(user_ids.iter().map(|id| id.0));
    }

    /// Removes a user who left the voice channel.
    fn on_client_disconnect(&mut self, user_id: Snowflake) {
        self.recognized.remove(&user_id.0);
    }

    /// Handles a JSON message.
    fn handle_json(&mut self, op: u8, data: &Value) -> Vec<DaveOutgoing> {
        match op {
            // Prepare Transition
            21 => {
                let (Some(id), Some(version)) = (
                    json_u16(data, "transition_id"),
                    json_u16(data, "protocol_version"),
                ) else {
                    return Vec::new();
                };
                self.prepare(id, version)
            }
            // Execute Transition
            22 => {
                let Some(id) = json_u16(data, "transition_id") else {
                    return Vec::new();
                };
                if let Some(session) = &mut self.session {
                    match session.execute_transition(id) {
                        Ok(_) => {
                            if let Some(version) = self.pending.remove(&id) {
                                self.protocol_version = version;
                                if version != 0 {
                                    session.set_passthrough_mode(false, None);
                                }
                            }
                        }
                        Err(error) => self.fail("executing a transition", error),
                    }
                }
                Vec::new()
            }
            // Prepare Epoch: epoch 1 means a new group for the given version.
            24 => {
                let version = json_u16(data, "protocol_version").unwrap_or(self.protocol_version);
                if data.get("epoch").and_then(Value::as_u64) == Some(1) {
                    return self.reset_group(version);
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Handles a binary message.
    fn handle_binary(&mut self, op: u8, payload: &[u8]) -> Vec<DaveOutgoing> {
        match op {
            // External Sender
            25 => {
                if let Some(session) = &mut self.session
                    && let Err(error) = session.set_external_sender(payload)
                {
                    self.fail("setting the external sender", error);
                }
                Vec::new()
            }
            // Proposals: [operation_type][proposals<V>]
            27 => {
                let recognized = self.recognized();
                let Some(session) = &mut self.session else {
                    return Vec::new();
                };
                let Some((&kind, proposals)) = payload.split_first() else {
                    return Vec::new();
                };
                let kind = match kind {
                    0 => davey::ProposalsOperationType::APPEND,
                    1 => davey::ProposalsOperationType::REVOKE,
                    _ => return Vec::new(),
                };
                match session.process_proposals(kind, proposals, Some(&recognized)) {
                    Ok(Some(commit)) => {
                        let mut payload = commit.commit;
                        payload.extend(commit.welcome.unwrap_or_default());
                        vec![DaveOutgoing::Binary {
                            op: COMMIT_WELCOME,
                            payload,
                        }]
                    }
                    Ok(None) => Vec::new(),
                    Err(error) => {
                        self.fail("processing proposals", error);
                        Vec::new()
                    }
                }
            }
            // Announce Commit Transition: [transition_id u16][commit]
            29 => {
                let Some((id, commit)) = split_transition(payload) else {
                    return Vec::new();
                };
                let Some(session) = &mut self.session else {
                    return Vec::new();
                };
                match session.process_commit(commit) {
                    Ok(true) => {
                        let version = session.protocol_version().get();
                        self.prepare(id, version)
                    }
                    Ok(false) => Vec::new(),
                    Err(error) => {
                        self.fail("processing a commit", error);
                        self.invalid(id)
                    }
                }
            }
            // Welcome: [transition_id u16][welcome]
            30 => {
                let Some((id, welcome)) = split_transition(payload) else {
                    return Vec::new();
                };
                let recognized = self.recognized();
                let Some(session) = &mut self.session else {
                    return Vec::new();
                };
                match session.process_welcome(welcome, Some(&recognized)) {
                    Ok(()) => {
                        let version = session.protocol_version().get();
                        self.prepare(id, version)
                    }
                    Err(error) => {
                        self.fail("processing a welcome", error);
                        self.invalid(id)
                    }
                }
            }
            _ => Vec::new(),
        }
    }

    /// Whether audio must be end-to-end encrypted.
    fn is_active(&self) -> bool {
        self.protocol_version != 0
            && self
                .session
                .as_ref()
                .is_some_and(davey::DaveSession::can_encrypt)
    }

    /// Encrypts an Opus frame.
    fn encrypt_opus(&mut self, frame: &[u8]) -> Result<Vec<u8>, DaveError> {
        let session = self
            .session
            .as_mut()
            .ok_or_else(|| DaveError("no DAVE session".into()))?;
        session
            .encrypt_opus(frame)
            .map(|frame| frame.into_owned())
            .map_err(|e| DaveError(e.to_string()))
    }

    /// Decrypts an Opus frame received from a user.
    fn decrypt_opus(&mut self, user_id: Snowflake, frame: &[u8]) -> Result<Vec<u8>, DaveError> {
        let session = self
            .session
            .as_mut()
            .ok_or_else(|| DaveError("no DAVE session".into()))?;
        session
            .decrypt(user_id.0, davey::MediaType::AUDIO, frame)
            .map_err(|e| DaveError(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks session description creates group and key package.
    #[test]
    fn session_description_creates_group_and_key_package() {
        let mut dave = DaveySession::new();
        dave.init(Snowflake(1), Some(Snowflake(2)));
        assert_eq!(dave.max_protocol_version(), davey::DAVE_PROTOCOL_VERSION);

        // Transport-only call: nothing to send, frames not encrypted.
        assert!(dave.on_session_description(0).is_empty());
        assert!(!dave.is_active());

        let out = dave.on_session_description(1);
        assert!(
            matches!(out.as_slice(), [DaveOutgoing::Binary { op: KEY_PACKAGE, payload }] if !payload.is_empty())
        );
        assert!(!dave.is_active(), "no group keys before the commit/welcome");

        // Prepare Epoch 1 re-creates the group with a fresh key package.
        let out = dave.handle_json(24, &json!({ "protocol_version": 1, "epoch": 1 }));
        assert!(matches!(
            out.as_slice(),
            [DaveOutgoing::Binary {
                op: KEY_PACKAGE,
                ..
            }]
        ));

        // Prepared transitions are acknowledged; ID 0 executes silently.
        let out = dave.handle_json(21, &json!({ "transition_id": 5, "protocol_version": 0 }));
        assert!(
            matches!(out.as_slice(), [DaveOutgoing::Json { op: TRANSITION_READY, data }] if data["transition_id"] == 5)
        );
        assert!(
            dave.handle_json(21, &json!({ "transition_id": 0, "protocol_version": 0 }))
                .is_empty()
        );
    }

    /// Checks bad welcome reports invalid and rejoins.
    #[test]
    fn bad_welcome_reports_invalid_and_rejoins() {
        let mut dave = DaveySession::new();
        dave.init(Snowflake(1), Some(Snowflake(2)));
        dave.on_session_description(1);
        let out = dave.handle_binary(30, &[0, 7, 1, 2, 3]);
        assert!(
            matches!(&out[0], DaveOutgoing::Json { op: INVALID_COMMIT_WELCOME, data } if data["transition_id"] == 7)
        );
        assert!(matches!(
            &out[1],
            DaveOutgoing::Binary {
                op: KEY_PACKAGE,
                ..
            }
        ));
        assert!(dave.last_error().is_some());
    }
}
