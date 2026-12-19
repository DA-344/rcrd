//! Transport encryption for voice packets (`*_rtpsize` AEAD modes).
//!
//! Packet layout: `unencrypted RTP header | ciphertext + 16-byte tag | 4-byte
//! nonce`. The unencrypted header is the 12 fixed bytes, the CSRCs and, if
//! the extension bit is set, the 4-byte extension preamble; it is the AEAD
//! additional data. The 32-bit nonce is a big-endian counter placed at the
//! start of the AEAD nonce, the remaining nonce bytes being zero.

use aes_gcm::Aes256Gcm;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::XChaCha20Poly1305;

use super::rtp::RtpHeader;
use crate::internal::error::{Error, Result};
use crate::internal::macros::string_enum;

string_enum! {
    /// The transport encryption modes accepted by Discord's voice servers.
    pub enum EncryptionMode {
        /// AES-256-GCM encryption. This mode is preferred when the server offers it.
        AeadAes256GcmRtpsize = "aead_aes256_gcm_rtpsize",
        /// XChaCha20-Poly1305 encryption. Every server offers this mode.
        AeadXChaCha20Poly1305Rtpsize = "aead_xchacha20_poly1305_rtpsize",
    }
}

impl EncryptionMode {
    /// Returns the preferred mode among the offered ones, or ``None`` if none is supported.
    pub fn choose(offered: &[EncryptionMode]) -> Option<EncryptionMode> {
        [
            Self::AeadAes256GcmRtpsize,
            Self::AeadXChaCha20Poly1305Rtpsize,
        ]
        .into_iter()
        .find(|mode| offered.contains(mode))
    }
}

/// The size of the authentication tag, in bytes.
const TAG_SIZE: usize = 16;
/// The size of the nonce at the end of a packet, in bytes.
const NONCE_SUFFIX: usize = 4;

/// The cipher used to encrypt audio packets.
pub enum Cipher {
    /// AES-256-GCM encryption.
    Aes256Gcm(Box<Aes256Gcm>),
    /// XChaCha20-Poly1305 encryption.
    XChaCha20Poly1305(Box<XChaCha20Poly1305>),
}

impl std::fmt::Debug for Cipher {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Aes256Gcm(_) => "Cipher::Aes256Gcm",
            Self::XChaCha20Poly1305(_) => "Cipher::XChaCha20Poly1305",
        })
    }
}

impl Cipher {
    /// Creates a cipher for an encryption mode and key.
    pub fn new(mode: &EncryptionMode, key: &[u8]) -> Result<Self> {
        let bad_key = |_| Error::Voice(format!("secret key must be 32 bytes, got {}", key.len()));
        match mode {
            EncryptionMode::AeadAes256GcmRtpsize => Ok(Self::Aes256Gcm(Box::new(
                Aes256Gcm::new_from_slice(key).map_err(bad_key)?,
            ))),
            EncryptionMode::AeadXChaCha20Poly1305Rtpsize => Ok(Self::XChaCha20Poly1305(Box::new(
                XChaCha20Poly1305::new_from_slice(key).map_err(bad_key)?,
            ))),
            EncryptionMode::Unknown(other) => {
                Err(Error::Voice(format!("unsupported encryption mode {other}")))
            }
        }
    }

    /// Encrypts data.
    fn seal(&self, nonce: u32, aad: &[u8], msg: &[u8]) -> Result<Vec<u8>> {
        let payload = Payload { msg, aad };
        match self {
            Self::Aes256Gcm(cipher) => {
                let mut full = [0u8; 12];
                full[..4].copy_from_slice(&nonce.to_be_bytes());
                cipher.encrypt((&full).into(), payload)
            }
            Self::XChaCha20Poly1305(cipher) => {
                let mut full = [0u8; 24];
                full[..4].copy_from_slice(&nonce.to_be_bytes());
                cipher.encrypt((&full).into(), payload)
            }
        }
        .map_err(|_| Error::Voice("encryption failed".into()))
    }

    /// Decrypts data.
    fn open(&self, nonce: [u8; 4], aad: &[u8], msg: &[u8]) -> Result<Vec<u8>> {
        let payload = Payload { msg, aad };
        match self {
            Self::Aes256Gcm(cipher) => {
                let mut full = [0u8; 12];
                full[..4].copy_from_slice(&nonce);
                cipher.decrypt((&full).into(), payload)
            }
            Self::XChaCha20Poly1305(cipher) => {
                let mut full = [0u8; 24];
                full[..4].copy_from_slice(&nonce);
                cipher.decrypt((&full).into(), payload)
            }
        }
        .map_err(|_| Error::Voice("decryption failed".into()))
    }

    /// Creates an encrypted packet from an RTP header and an Opus frame.
    pub fn encrypt_packet(&self, header: &[u8], opus: &[u8], nonce: u32) -> Result<Vec<u8>> {
        let sealed = self.seal(nonce, header, opus)?;
        let mut packet = Vec::with_capacity(header.len() + sealed.len() + NONCE_SUFFIX);
        packet.extend_from_slice(header);
        packet.extend_from_slice(&sealed);
        packet.extend_from_slice(&nonce.to_be_bytes());
        Ok(packet)
    }

    /// Decrypts a packet. Returns its header and its content without the header extension.
    pub fn decrypt_packet(&self, packet: &[u8]) -> Result<(RtpHeader, Vec<u8>)> {
        let header =
            RtpHeader::parse(packet).ok_or_else(|| Error::Voice("not an RTP packet".into()))?;
        let unencrypted = header.unencrypted_len;
        if packet.len() < unencrypted + TAG_SIZE + NONCE_SUFFIX {
            return Err(Error::Voice("packet too short".into()));
        }
        let nonce_at = packet.len() - NONCE_SUFFIX;
        let nonce: [u8; 4] = packet[nonce_at..].try_into().expect("4 bytes");
        let mut plain = self.open(
            nonce,
            &packet[..unencrypted],
            &packet[unencrypted..nonce_at],
        )?;
        if header.extension_body_len > plain.len() {
            return Err(Error::Voice(
                "header extension longer than the payload".into(),
            ));
        }
        plain.drain(..header.extension_body_len);
        if header.padding {
            // The last byte counts the padding bytes, itself included.
            let padding = plain.last().map_or(0, |&n| usize::from(n));
            if padding == 0 || padding > plain.len() {
                return Err(Error::Voice("invalid RTP padding".into()));
            }
            plain.truncate(plain.len() - padding);
        }
        Ok((header, plain))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks round trip both modes.
    #[test]
    fn round_trip_both_modes() {
        let key = [7u8; 32];
        let header = RtpHeader::build(1, 960, 42);
        for mode in [
            EncryptionMode::AeadAes256GcmRtpsize,
            EncryptionMode::AeadXChaCha20Poly1305Rtpsize,
        ] {
            let cipher = Cipher::new(&mode, &key).unwrap();
            let packet = cipher.encrypt_packet(&header, b"opus", 5).unwrap();
            assert_eq!(packet.len(), 12 + 4 + 16 + 4);
            assert_eq!(&packet[packet.len() - 4..], &5u32.to_be_bytes());
            let (parsed, plain) = cipher.decrypt_packet(&packet).unwrap();
            assert_eq!(
                (parsed.sequence, parsed.timestamp, parsed.ssrc),
                (1, 960, 42)
            );
            assert_eq!(plain, b"opus");
        }
    }

    /// Checks received packet with csrc extension and padding.
    #[test]
    fn received_packet_with_csrc_extension_and_padding() {
        let cipher = Cipher::new(&EncryptionMode::AeadAes256GcmRtpsize, &[3u8; 32]).unwrap();
        // V=2, padding, extension, 1 CSRC; marker + Opus payload type.
        let mut header = vec![0x80 | 0x20 | 0x10 | 0x01, 0x80 | 0x78];
        header.extend_from_slice(&7u16.to_be_bytes());
        header.extend_from_slice(&960u32.to_be_bytes());
        header.extend_from_slice(&99u32.to_be_bytes());
        header.extend_from_slice(&1234u32.to_be_bytes()); // CSRC
        header.extend_from_slice(&[0xBE, 0xDE, 0x00, 0x01]); // extension preamble: 1 word
        let mut plain = vec![1, 2, 3, 4]; // extension body (encrypted)
        plain.extend_from_slice(b"opus");
        plain.extend_from_slice(&[0, 0, 3]); // padding
        let packet = cipher.encrypt_packet(&header, &plain, 9).unwrap();
        let (parsed, opus) = cipher.decrypt_packet(&packet).unwrap();
        assert_eq!(
            (parsed.sequence, parsed.ssrc, parsed.unencrypted_len),
            (7, 99, 20)
        );
        assert_eq!(opus, b"opus");

        let mut other = packet.clone();
        other[1] = 0x60; // not Opus
        assert!(cipher.decrypt_packet(&other).is_err());
        assert!(crate::internal::voice::rtp::is_rtcp(&[0x80, 206]));
    }

    /// Checks choose mode.
    #[test]
    fn choose_mode() {
        let offered = [
            EncryptionMode::AeadXChaCha20Poly1305Rtpsize,
            EncryptionMode::AeadAes256GcmRtpsize,
        ];
        assert_eq!(
            EncryptionMode::choose(&offered),
            Some(EncryptionMode::AeadAes256GcmRtpsize)
        );
        assert_eq!(
            EncryptionMode::choose(&offered[..1]),
            Some(EncryptionMode::AeadXChaCha20Poly1305Rtpsize)
        );
        assert_eq!(
            serde_json::to_string(&offered[1]).unwrap(),
            "\"aead_aes256_gcm_rtpsize\""
        );
    }
}
