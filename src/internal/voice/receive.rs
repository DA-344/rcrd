//! Receiving the audio of other users.
//!
//! [`VoiceConnection::start_receiving`](super::VoiceConnection::start_receiving) returns a
//! [`VoiceReceiver`]. The packets of each SSRC are put back in order, decrypted and given a position
//! on a timeline that every user shares. This follows Discord's "Voice Receive" documentation.
//!
//! [`Receiving`] has no I/O: the tasks of the connection give it packets and the current time.

use std::collections::{BTreeMap, HashMap};
use std::sync::Weak;
use std::time::Duration;

use opus_pure::{MAX_PACKET_SAMPLES, OpusDecoder};
use tokio::sync::mpsc;
use tokio::time::Instant;

use super::connection::Inner;
use super::rtp::{CHANNELS, RtpHeader, SAMPLE_RATE, SAMPLES_PER_FRAME, SILENCE_FRAME};
use crate::internal::error::{Error, Result};
use crate::internal::models::Snowflake;

/// How long to wait for a missing packet before continuing without it.
const MAX_WAIT: Duration = Duration::from_millis(60);
/// How many packets of an SSRC are kept until its user is known, which is about 3 seconds.
const MAX_WAITING: usize = 150;
/// A user stops speaking after this time without audio.
const SPEAKING_TIMEOUT: Duration = Duration::from_millis(250);
/// How far the RTP timestamps can be from the arrival of the packets, in samples. They are not used
/// beyond that, because some clients do not count the time between two sentences.
const MAX_DRIFT: u64 = SAMPLE_RATE as u64 / 5;
/// A packet that is older than this belongs to a stream that started again.
const MAX_LATE: i16 = 500;
/// The longest gap that is filled by the decoder instead of silence, in samples.
pub(super) const MAX_CONCEALED: u64 = SAMPLES_PER_FRAME as u64 * 5;

/// An Opus frame that was received from another user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFrame {
    /// The ID of the user.
    pub user_id: Snowflake,
    /// The SSRC of the user.
    pub ssrc: u32,
    /// The sequence number of the packet.
    pub sequence: u16,
    /// The RTP timestamp of the packet.
    pub timestamp: u32,
    /// When the frame starts, in samples since the receiver was started. This is comparable between
    /// users.
    pub position: u64,
    /// The decrypted Opus frame.
    pub opus: Vec<u8>,
    /// The decoded audio, if the receiver decodes it: interleaved 16-bit samples, with a sample rate
    /// of 48 kHz and two channels.
    pub pcm: Option<Vec<i16>>,
}

impl AudioFrame {
    /// Returns the number of samples of each channel.
    pub fn samples(&self) -> u32 {
        samples(&self.opus).unwrap_or(0)
    }
}

/// Something that happened while audio is received.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReceiveEvent {
    /// The SSRC of a user was received. Their audio cannot be decrypted before this.
    Ssrc { user_id: Snowflake, ssrc: u32 },
    /// A user joined the voice channel, or was already in it when the client joined.
    UserConnected(Snowflake),
    /// A user left the voice channel.
    UserDisconnected(Snowflake),
    /// A user started speaking. This is received before their audio.
    SpeakingStarted(Snowflake),
    /// A user stopped speaking.
    SpeakingStopped(Snowflake),
    /// Audio was received.
    Audio(AudioFrame),
}

pub(super) fn samples(opus: &[u8]) -> Option<u32> {
    opus_pure::packet::samples_48k(opus)
        .ok()
        .and_then(|samples| u32::try_from(samples).ok())
        .filter(|samples| *samples > 0)
}

fn to_samples(duration: Duration) -> u64 {
    duration.as_micros() as u64 * u64::from(SAMPLE_RATE) / 1_000_000
}

// ---- decoding --------------------------------------------------------------------------------

/// Decodes the frames of one SSRC.
pub(super) struct FrameDecoder {
    decoder: OpusDecoder,
    /// The position after the last frame.
    end: Option<u64>,
    buffer: Vec<i16>,
}

impl FrameDecoder {
    pub fn new() -> Result<Self> {
        Ok(Self {
            decoder: OpusDecoder::new(SAMPLE_RATE as i32, usize::from(CHANNELS))
                .map_err(opus_error)?,
            end: None,
            buffer: vec![0; MAX_PACKET_SAMPLES * usize::from(CHANNELS)],
        })
    }

    /// Prepares the decoder for a frame that does not follow the last one. Adds the audio that
    /// replaces a few lost frames to `output`, and returns how many samples are still missing.
    pub fn skip_to(&mut self, position: u64, output: &mut Vec<i16>) -> u64 {
        let Some(end) = self.end else { return 0 };
        let mut gap = position.saturating_sub(end);
        if gap == 0 {
            return 0;
        }
        if gap > MAX_CONCEALED {
            // Like the silence that is sent before a pause, so that the frames are not blended.
            let _ = self.decode_raw(&SILENCE_FRAME);
            return gap;
        }
        while gap >= u64::from(SAMPLES_PER_FRAME) {
            let channels = usize::from(CHANNELS);
            let size = SAMPLES_PER_FRAME as usize;
            match self.decoder.decode_s16(&[], size, &mut self.buffer) {
                Ok(count) if count > 0 => {
                    output.extend_from_slice(&self.buffer[..count * channels]);
                    gap = gap.saturating_sub(count as u64);
                }
                _ => break,
            }
        }
        gap
    }

    fn decode_raw(&mut self, opus: &[u8]) -> Result<&[i16]> {
        let count = self
            .decoder
            .decode_s16(opus, MAX_PACKET_SAMPLES, &mut self.buffer)
            .map_err(opus_error)?;
        Ok(&self.buffer[..count * usize::from(CHANNELS)])
    }

    pub fn decode(&mut self, opus: &[u8], position: u64) -> Result<&[i16]> {
        self.end = Some(position + u64::from(samples(opus).unwrap_or(0)));
        self.decode_raw(opus)
    }
}

pub(super) fn opus_error(error: opus_pure::Error) -> Error {
    Error::Voice(format!("Opus error: {error}"))
}

// ---- the public receiver ---------------------------------------------------------------------

/// The audio received by a voice connection. Receiving stops when this is dropped.
pub struct VoiceReceiver {
    pub(super) events: mpsc::UnboundedReceiver<ReceiveEvent>,
    /// This is not set if the audio is not decoded.
    pub(super) decoders: Option<HashMap<u32, (Snowflake, FrameDecoder)>>,
    pub(super) connection: Weak<Inner>,
    pub(super) id: u64,
}

impl std::fmt::Debug for VoiceReceiver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceReceiver")
            .field("decode", &self.decoders.is_some())
            .finish_non_exhaustive()
    }
}

impl VoiceReceiver {
    /// Waits for the next event. Returns ``None`` once receiving has stopped or the connection is
    /// closed, after every event that was received before.
    pub async fn recv(&mut self) -> Option<ReceiveEvent> {
        loop {
            let event = self.events.recv().await?;
            if let Some(event) = self.decode(event) {
                return Some(event);
            }
        }
    }

    /// Returns the next event if there is one, without waiting.
    pub fn try_recv(&mut self) -> Option<ReceiveEvent> {
        loop {
            let event = self.events.try_recv().ok()?;
            if let Some(event) = self.decode(event) {
                return Some(event);
            }
        }
    }

    // Audio is decoded when it is taken, so that the queue only has Opus frames. Frames that are not
    // valid are skipped.
    fn decode(&mut self, mut event: ReceiveEvent) -> Option<ReceiveEvent> {
        let Some(decoders) = &mut self.decoders else {
            return Some(event);
        };
        match &mut event {
            ReceiveEvent::Audio(frame) => {
                let stream = match decoders.entry(frame.ssrc) {
                    std::collections::hash_map::Entry::Occupied(entry)
                        if entry.get().0 == frame.user_id =>
                    {
                        entry.into_mut()
                    }
                    entry => entry
                        .insert_entry((frame.user_id, FrameDecoder::new().ok()?))
                        .into_mut(),
                };
                let decoder = &mut stream.1;
                decoder.skip_to(frame.position, &mut Vec::new());
                let pcm = decoder.decode(&frame.opus, frame.position).ok()?;
                frame.pcm = Some(pcm.to_vec());
            }
            ReceiveEvent::UserDisconnected(user_id) => {
                decoders.retain(|_, (user, _)| user != user_id);
            }
            _ => {}
        }
        Some(event)
    }
}

impl Drop for VoiceReceiver {
    fn drop(&mut self) {
        if let Some(connection) = self.connection.upgrade() {
            connection.stop_receiving(Some(self.id));
        }
    }
}

// ---- ordering and timing ---------------------------------------------------------------------

/// Removes the end-to-end encryption of a frame. Returns nothing if that is not possible.
pub(super) type Decrypt<'a> = dyn FnMut(Snowflake, Vec<u8>) -> Option<Vec<u8>> + 'a;

struct Packet {
    timestamp: u32,
    payload: Vec<u8>,
    arrived: Instant,
}

struct Clock {
    timestamp: u32,
    position: u64,
    end: u64,
}

struct Stream {
    /// The number of the next packet. Unlike sequence numbers, this does not wrap around.
    next: i64,
    waiting: BTreeMap<i64, Packet>,
    clock: Option<Clock>,
}

impl Stream {
    fn insert(&mut self, sequence: u16, packet: Packet) {
        let distance = sequence.wrapping_sub(self.next as u16) as i16;
        if distance < 0 {
            if distance > -MAX_LATE {
                return;
            }
            // The user started a new stream with the same SSRC.
            let after = self
                .waiting
                .last_key_value()
                .map_or(self.next, |(last, _)| last + 1);
            let number = (after | 0xFFFF) + 1 + i64::from(sequence);
            self.waiting.insert(number, packet);
            if self.waiting.len() == 1 {
                self.next = number;
            }
            return;
        }
        self.waiting
            .entry(self.next + i64::from(distance))
            .or_insert(packet);
    }

    /// Returns the next packet, if it does not have to wait for an earlier one.
    fn take(&mut self, now: Instant, flush: bool) -> Option<(u16, Packet)> {
        let first = self.waiting.first_entry()?;
        let number = *first.key();
        let is_due = now.saturating_duration_since(first.get().arrived) >= MAX_WAIT;
        if number != self.next && !flush && !is_due {
            return None;
        }
        self.next = number + 1;
        Some((number as u16, first.remove()))
    }

    /// Returns where a packet is on the timeline.
    fn position(&mut self, packet: &Packet, started: Instant, samples: u32) -> u64 {
        let arrived = to_samples(packet.arrived.saturating_duration_since(started));
        let mut position = arrived;
        if let Some(clock) = &self.clock {
            let passed = packet.timestamp.wrapping_sub(clock.timestamp);
            let expected = clock.position + u64::from(passed);
            if expected.abs_diff(arrived) <= MAX_DRIFT {
                position = expected;
            }
            position = position.max(clock.end);
        }
        self.clock = Some(Clock {
            timestamp: packet.timestamp,
            position,
            end: position + u64::from(samples),
        });
        position
    }
}

/// The state of a connection that receives audio.
pub(super) struct Receiving {
    pub id: u64,
    started: Instant,
    events: mpsc::UnboundedSender<ReceiveEvent>,
    users: HashMap<u32, Snowflake>,
    streams: HashMap<u32, Stream>,
    /// When the last audio of the users who are speaking was received.
    speaking: HashMap<Snowflake, Instant>,
}

impl Receiving {
    pub fn new(id: u64, events: mpsc::UnboundedSender<ReceiveEvent>, started: Instant) -> Self {
        Self {
            id,
            started,
            events,
            users: HashMap::new(),
            streams: HashMap::new(),
            speaking: HashMap::new(),
        }
    }

    fn emit(&self, event: ReceiveEvent) {
        let _ = self.events.send(event);
    }

    /// Sets the user of an SSRC. Packets that were received before this are not lost.
    pub fn identify(
        &mut self,
        ssrc: u32,
        user_id: Snowflake,
        now: Instant,
        decrypt: &mut Decrypt<'_>,
    ) {
        let previous = self.users.insert(ssrc, user_id);
        if previous == Some(user_id) {
            return;
        }
        if previous.is_some() {
            self.streams.remove(&ssrc);
        }
        self.emit(ReceiveEvent::Ssrc { user_id, ssrc });
        self.release(ssrc, now, false, decrypt);
    }

    pub fn connected(&self, user_ids: &[Snowflake]) {
        for &user_id in user_ids {
            self.emit(ReceiveEvent::UserConnected(user_id));
        }
    }

    pub fn disconnected(&mut self, user_id: Snowflake, now: Instant, decrypt: &mut Decrypt<'_>) {
        let ssrcs: Vec<u32> = self
            .users
            .iter()
            .filter(|(_, user)| **user == user_id)
            .map(|(ssrc, _)| *ssrc)
            .collect();
        for ssrc in ssrcs {
            self.release(ssrc, now, true, decrypt);
            self.users.remove(&ssrc);
            self.streams.remove(&ssrc);
        }
        if self.speaking.remove(&user_id).is_some() {
            self.emit(ReceiveEvent::SpeakingStopped(user_id));
        }
        self.emit(ReceiveEvent::UserDisconnected(user_id));
    }

    /// Adds a packet, after its transport encryption was removed.
    pub fn packet(
        &mut self,
        header: &RtpHeader,
        payload: Vec<u8>,
        now: Instant,
        decrypt: &mut Decrypt<'_>,
    ) {
        let stream = self.streams.entry(header.ssrc).or_insert_with(|| Stream {
            next: i64::from(header.sequence),
            waiting: BTreeMap::new(),
            clock: None,
        });
        let packet = Packet {
            timestamp: header.timestamp,
            payload,
            arrived: now,
        };
        stream.insert(header.sequence, packet);
        while stream.waiting.len() > MAX_WAITING {
            stream.waiting.pop_first();
        }
        self.release(header.ssrc, now, false, decrypt);
    }

    /// Continues without the packets that are missing for too long, and finds out who stopped
    /// speaking. This has to be called regularly.
    pub fn tick(&mut self, now: Instant, decrypt: &mut Decrypt<'_>) {
        let waiting: Vec<u32> = self
            .streams
            .iter()
            .filter(|(_, stream)| !stream.waiting.is_empty())
            .map(|(ssrc, _)| *ssrc)
            .collect();
        for ssrc in waiting {
            self.release(ssrc, now, false, decrypt);
        }
        let events = &self.events;
        self.speaking.retain(|user_id, last| {
            let is_speaking = now.saturating_duration_since(*last) < SPEAKING_TIMEOUT;
            if !is_speaking {
                let _ = events.send(ReceiveEvent::SpeakingStopped(*user_id));
            }
            is_speaking
        });
    }

    /// Forgets every user and SSRC, because the connection moves to another voice server or ends.
    /// The audio that was already received is not lost.
    pub fn reset(&mut self, now: Instant, decrypt: &mut Decrypt<'_>) {
        let ssrcs: Vec<u32> = self.streams.keys().copied().collect();
        for ssrc in ssrcs {
            self.release(ssrc, now, true, decrypt);
        }
        for (user_id, _) in std::mem::take(&mut self.speaking) {
            self.emit(ReceiveEvent::SpeakingStopped(user_id));
        }
        self.streams.clear();
        self.users.clear();
    }

    fn release(&mut self, ssrc: u32, now: Instant, flush: bool, decrypt: &mut Decrypt<'_>) {
        let (Some(&user_id), Some(stream)) = (self.users.get(&ssrc), self.streams.get_mut(&ssrc))
        else {
            return;
        };
        while let Some((sequence, mut packet)) = stream.take(now, flush) {
            // The voice server adds silence without end-to-end encryption, and clients send it
            // before a pause. It is not audio of the user.
            if packet.payload == SILENCE_FRAME {
                continue;
            }
            let payload = std::mem::take(&mut packet.payload);
            let Some(opus) = decrypt(user_id, payload).filter(|opus| *opus != SILENCE_FRAME) else {
                continue;
            };
            let Some(samples) = samples(&opus) else {
                continue;
            };
            let position = stream.position(&packet, self.started, samples);
            if self.speaking.insert(user_id, now).is_none() {
                let _ = self.events.send(ReceiveEvent::SpeakingStarted(user_id));
            }
            let _ = self.events.send(ReceiveEvent::Audio(AudioFrame {
                user_id,
                ssrc,
                sequence,
                timestamp: packet.timestamp,
                position,
                opus,
                pcm: None,
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: Snowflake = Snowflake(5);
    // The first byte of an Opus packet with one frame of 20 milliseconds.
    const TOC: u8 = 0xFC;

    struct Harness {
        receiving: Receiving,
        events: mpsc::UnboundedReceiver<ReceiveEvent>,
        started: Instant,
    }

    impl Harness {
        fn new() -> Self {
            let (sender, events) = mpsc::unbounded_channel();
            let started = Instant::now();
            Self {
                receiving: Receiving::new(0, sender, started),
                events,
                started,
            }
        }

        fn at(&self, ms: u64) -> Instant {
            self.started + Duration::from_millis(ms)
        }

        fn identify(&mut self, ms: u64) {
            let now = self.at(ms);
            self.receiving
                .identify(7, USER, now, &mut |_, frame| Some(frame));
        }

        fn packet(&mut self, ms: u64, sequence: u16, timestamp: u32, payload: &[u8]) {
            let header = RtpHeader::parse(&RtpHeader::build(sequence, timestamp, 7)).unwrap();
            let now = self.at(ms);
            self.receiving
                .packet(&header, payload.to_vec(), now, &mut |_, frame| {
                    (frame.last() != Some(&0xEE)).then_some(frame)
                });
        }

        fn tick(&mut self, ms: u64) {
            let now = self.at(ms);
            self.receiving.tick(now, &mut |_, frame| Some(frame));
        }

        /// The sequence and position of the audio, and the names of the other events.
        fn events(&mut self) -> Vec<String> {
            std::iter::from_fn(|| self.events.try_recv().ok())
                .map(|event| match event {
                    ReceiveEvent::Audio(frame) => format!("{}@{}", frame.sequence, frame.position),
                    ReceiveEvent::Ssrc { .. } => "ssrc".into(),
                    ReceiveEvent::SpeakingStarted(_) => "start".into(),
                    ReceiveEvent::SpeakingStopped(_) => "stop".into(),
                    ReceiveEvent::UserConnected(_) => "connect".into(),
                    ReceiveEvent::UserDisconnected(_) => "disconnect".into(),
                })
                .collect()
        }
    }

    #[test]
    fn packets_are_ordered_and_duplicates_are_dropped() {
        let mut h = Harness::new();
        h.identify(0);
        h.packet(0, 65534, 0, &[TOC, 1]);
        h.packet(20, 0, 1920, &[TOC, 3]);
        h.packet(21, 65535, 960, &[TOC, 2]);
        h.packet(22, 65535, 960, &[TOC, 2]);
        h.packet(40, 1, 2880, &[TOC, 4]);
        assert_eq!(
            h.events(),
            ["ssrc", "start", "65534@0", "65535@960", "0@1920", "1@2880"]
        );
    }

    #[test]
    fn missing_packets_are_skipped_after_a_while() {
        let mut h = Harness::new();
        h.identify(0);
        h.packet(0, 1, 0, &[TOC, 1]);
        h.packet(40, 3, 1920, &[TOC, 3]);
        h.tick(60);
        assert_eq!(h.events(), ["ssrc", "start", "1@0"]);
        h.tick(100);
        assert_eq!(h.events(), ["3@1920"]);
        h.packet(101, 2, 960, &[TOC, 2]); // Too late.
        assert!(h.events().is_empty());
    }

    #[test]
    fn audio_waits_until_the_user_is_known() {
        let mut h = Harness::new();
        h.packet(100, 1, 0, &[TOC, 1]);
        h.packet(120, 2, 960, &[TOC, 2]);
        h.tick(300);
        assert!(h.events().is_empty());
        h.identify(310);
        assert_eq!(h.events(), ["ssrc", "start", "1@4800", "2@5760"]);
        h.identify(320); // Discord sends it again when the user speaks.
        assert!(h.events().is_empty());

        // The number of packets that are kept is limited.
        let mut h = Harness::new();
        for i in 0..1000u16 {
            h.packet(u64::from(i) * 20, i, u32::from(i) * 960, &[TOC, 1]);
        }
        h.identify(20_000);
        let events = h.events();
        assert_eq!(events.len(), 2 + MAX_WAITING);
        assert!(events[2].starts_with("850@"));
    }

    #[test]
    fn speaking_follows_the_audio_and_pauses_keep_their_length() {
        let mut h = Harness::new();
        h.identify(0);
        h.packet(0, 1, 0, &[TOC, 1]);
        for i in 0..5u16 {
            h.packet(20 + u64::from(i) * 20, 2 + i, 960, &SILENCE_FRAME);
        }
        h.tick(200);
        assert_eq!(h.events(), ["ssrc", "start", "1@0"]);
        h.tick(260);
        assert_eq!(h.events(), ["stop"]);
        // This client did not count the pause in its timestamps.
        h.packet(2000, 7, 1920, &[TOC, 1]);
        h.packet(2030, 8, 2880, &[TOC, 1]);
        assert_eq!(h.events(), ["start", "7@96000", "8@96960"]);
    }

    #[test]
    fn a_stream_can_start_again() {
        let mut h = Harness::new();
        h.identify(0);
        h.packet(0, 30_000, 0, &[TOC, 1]);
        h.packet(1000, 5, 77, &[TOC, 1]);
        h.packet(1020, 6, 77 + 960, &[TOC, 1]);
        assert_eq!(
            h.events(),
            ["ssrc", "start", "30000@0", "5@48000", "6@48960"]
        );
    }

    #[test]
    fn frames_that_cannot_be_decrypted_are_dropped() {
        let mut h = Harness::new();
        h.identify(0);
        h.packet(0, 1, 0, &[TOC, 0xEE]);
        h.packet(20, 2, 960, &[TOC, 1]);
        assert_eq!(h.events(), ["ssrc", "start", "2@960"]);
    }

    #[test]
    fn disconnecting_releases_everything() {
        let mut h = Harness::new();
        h.identify(0);
        h.packet(0, 1, 0, &[TOC, 1]);
        h.packet(40, 3, 1920, &[TOC, 1]);
        let now = h.at(50);
        h.receiving
            .disconnected(USER, now, &mut |_, frame| Some(frame));
        assert_eq!(
            h.events(),
            ["ssrc", "start", "1@0", "3@1920", "stop", "disconnect"]
        );
        h.packet(60, 4, 2880, &[TOC, 1]);
        assert!(h.events().is_empty());
    }
}
