//! RTP framing, audio constants and UDP IP discovery.

use std::time::Duration;

/// The number of audio samples per second.
pub const SAMPLE_RATE: u32 = 48_000;
/// The number of audio channels.
pub const CHANNELS: u8 = 2;
/// The duration of an Opus frame.
pub const FRAME_DURATION: Duration = Duration::from_millis(20);
/// The number of samples of each channel in a frame.
pub const SAMPLES_PER_FRAME: u32 = SAMPLE_RATE / 50;
/// An Opus frame that contains silence.
pub const SILENCE_FRAME: [u8; 3] = [0xF8, 0xFF, 0xFE];
/// The number of frames of silence to send before audio is paused.
pub const SILENCE_FRAMES_BEFORE_STOP: usize = 5;

/// The first byte of a sent RTP header, which contains its version.
const RTP_VERSION_FLAGS: u8 = 0x80;
/// The payload type of a sent RTP header.
const RTP_PAYLOAD_TYPE: u8 = 0x78;
/// The size of the fixed part of an RTP header, in bytes.
const FIXED_HEADER: usize = 12;

/// The header of a received RTP packet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtpHeader {
    /// The sequence number of the packet.
    pub sequence: u16,
    /// The RTP timestamp of the packet.
    pub timestamp: u32,
    /// The SSRC of the user.
    pub ssrc: u32,
    /// The size of the part that is not encrypted, in bytes.
    pub unencrypted_len: usize,
    /// The size of the header extension at the start of the decrypted data, in bytes.
    pub extension_body_len: usize,
    /// Whether the decrypted data ends with padding. Its last byte is the size of the padding.
    pub padding: bool,
}

impl RtpHeader {
    /// Creates the header of a sent audio packet.
    pub fn build(sequence: u16, timestamp: u32, ssrc: u32) -> [u8; FIXED_HEADER] {
        let mut header = [0u8; FIXED_HEADER];
        header[0] = RTP_VERSION_FLAGS;
        header[1] = RTP_PAYLOAD_TYPE;
        header[2..4].copy_from_slice(&sequence.to_be_bytes());
        header[4..8].copy_from_slice(&timestamp.to_be_bytes());
        header[8..12].copy_from_slice(&ssrc.to_be_bytes());
        header
    }

    /// Parses the value from its raw form.
    pub fn parse(packet: &[u8]) -> Option<Self> {
        if packet.len() < FIXED_HEADER || packet[0] >> 6 != 2 || is_rtcp(packet) {
            return None;
        }
        // Only Opus voice data (payload type 0x78, marker bit ignored).
        if packet[1] & 0x7F != RTP_PAYLOAD_TYPE {
            return None;
        }
        let csrc_count = usize::from(packet[0] & 0x0F);
        let has_extension = packet[0] & 0x10 != 0;
        let mut unencrypted_len = FIXED_HEADER + csrc_count * 4;
        let mut extension_body_len = 0;
        if has_extension {
            let preamble = packet.get(unencrypted_len..unencrypted_len + 4)?;
            extension_body_len = usize::from(u16::from_be_bytes([preamble[2], preamble[3]])) * 4;
            unencrypted_len += 4;
        }
        if packet.len() < unencrypted_len {
            return None;
        }
        Some(Self {
            sequence: u16::from_be_bytes([packet[2], packet[3]]),
            timestamp: u32::from_be_bytes(packet[4..8].try_into().ok()?),
            ssrc: u32::from_be_bytes(packet[8..12].try_into().ok()?),
            unencrypted_len,
            extension_body_len,
            padding: packet[0] & 0x20 != 0,
        })
    }
}

/// Whether a packet is an RTCP packet, which does not contain audio.
pub fn is_rtcp(packet: &[u8]) -> bool {
    packet.len() >= 2 && (200..=206).contains(&packet[1])
}

/// Creates a request that asks the voice server for the external address of the client.
pub fn ip_discovery_request(ssrc: u32) -> [u8; 74] {
    let mut packet = [0u8; 74];
    packet[0..2].copy_from_slice(&1u16.to_be_bytes());
    packet[2..4].copy_from_slice(&70u16.to_be_bytes());
    packet[4..8].copy_from_slice(&ssrc.to_be_bytes());
    packet
}

/// Reads the address and port from the response to an IP discovery request.
pub fn parse_ip_discovery(packet: &[u8]) -> Option<(String, u16)> {
    if packet.len() < 74 || u16::from_be_bytes([packet[0], packet[1]]) != 2 {
        return None;
    }
    let address = &packet[8..72];
    let end = address
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(address.len());
    let address = std::str::from_utf8(&address[..end]).ok()?.to_owned();
    let port = u16::from_be_bytes([packet[72], packet[73]]);
    Some((address, port))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks header round trip.
    #[test]
    fn header_round_trip() {
        let header = RtpHeader::build(0xABCD, 0x01020304, 99);
        assert_eq!(&header[..2], &[0x80, 0x78]);
        let parsed = RtpHeader::parse(&header).unwrap();
        assert_eq!(
            (parsed.sequence, parsed.timestamp, parsed.ssrc),
            (0xABCD, 0x01020304, 99)
        );
        assert_eq!((parsed.unencrypted_len, parsed.extension_body_len), (12, 0));
    }

    /// Checks header with extension.
    #[test]
    fn header_with_extension() {
        let mut packet = RtpHeader::build(1, 2, 3).to_vec();
        packet[0] |= 0x10;
        packet.extend_from_slice(&[0xBE, 0xDE, 0x00, 0x02]); // 2 words of extension
        packet.extend_from_slice(&[0; 20]);
        let parsed = RtpHeader::parse(&packet).unwrap();
        assert_eq!((parsed.unencrypted_len, parsed.extension_body_len), (16, 8));
    }

    /// Checks IP discovery.
    #[test]
    fn ip_discovery() {
        let request = ip_discovery_request(7);
        assert_eq!(&request[..8], &[0, 1, 0, 70, 0, 0, 0, 7]);
        let mut response = [0u8; 74];
        response[1] = 2;
        response[3] = 70;
        response[8..17].copy_from_slice(b"127.0.0.1");
        response[72..74].copy_from_slice(&1337u16.to_be_bytes());
        assert_eq!(
            parse_ip_discovery(&response),
            Some(("127.0.0.1".into(), 1337))
        );
    }
}
