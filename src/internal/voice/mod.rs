//! Voice connections, enabled by the `voice` feature (implies `gateway`).
//!
//! * [`VoiceConnection`]: voice websocket v8 + UDP transport with
//!   `aead_aes256_gcm_rtpsize` / `aead_xchacha20_poly1305_rtpsize`.
//! * [`VoiceBackend`]: what a client needs from a connection, to use another one.
//! * [`dave`]: DAVE E2EE framing helpers and the [`DaveSession`] plug-in
//!   trait (an MLS implementation must be supplied; see the module docs).
//! * [`VoiceReceiver`]: the audio of other users, and [`Recording`] to keep it.
//!
//! Audio is sent as Opus frames. Received audio can be decoded.

pub mod backend;
pub mod connection;
pub mod crypto;
pub mod dave;
pub mod davey;
pub mod opcode;
pub mod payload;
pub mod receive;
pub mod recording;
pub mod rtp;

pub use self::davey::DaveySession;
pub use backend::VoiceBackend;
pub use connection::{VoiceConnection, VoiceConnectionInfo, VoiceEvent, VoiceEvents, VoiceOptions};
pub use crypto::{Cipher, EncryptionMode};
pub use dave::{DaveError, DaveOutgoing, DaveSession};
pub use opcode::{VoiceCloseCode, VoiceOpCode};
pub use payload::{SpeakingFlags, VoiceClientFlags};
pub use receive::{AudioFrame, ReceiveEvent, VoiceReceiver};
pub use recording::{Recording, RecordingReader};
