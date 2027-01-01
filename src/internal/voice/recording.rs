//! Keeps received audio, to get it as a whole later.

use std::collections::BTreeMap;
use std::sync::Arc;

use opus_pure::{Application, MAX_PACKET_BYTES, OggOpusWriter, OpusEncoder, OpusHead};

use super::receive::{AudioFrame, FrameDecoder, opus_error, samples};
use super::rtp::{CHANNELS, SAMPLE_RATE, SAMPLES_PER_FRAME, SILENCE_FRAME};
use crate::internal::error::{Error, Result};
use crate::internal::models::Snowflake;

#[derive(Debug, Clone, Copy)]
struct Entry {
    position: u64,
    start: usize,
    size: u32,
    ssrc: u32,
}

#[derive(Debug, Clone, Default)]
struct Track {
    entries: Vec<Entry>,
    opus: Vec<u8>,
    end: u64,
}

impl Track {
    fn frame(&self, entry: &Entry) -> &[u8] {
        &self.opus[entry.start..entry.start + entry.size as usize]
    }
}

/// The audio of each user, as the Opus frames that were received. It is only decoded when it is
/// read, because decoded audio needs about 50 times as much memory.
#[derive(Debug, Clone, Default)]
pub struct Recording {
    tracks: BTreeMap<Snowflake, Arc<Track>>,
    offset: u64,
}

impl Recording {
    /// Creates an empty recording.
    pub fn new() -> Self {
        Self::default()
    }

    /// Continues after the audio that was already recorded, for the frames of a new receiver.
    pub fn resume(&mut self) {
        self.offset = self
            .tracks
            .values()
            .map(|track| track.end)
            .max()
            .unwrap_or(0);
    }

    /// Adds a frame. The frames of each user must be added in order.
    pub fn push(&mut self, frame: &AudioFrame) {
        let Some(samples) = samples(&frame.opus) else {
            return;
        };
        // This only copies the audio if it is being read.
        let track = Arc::make_mut(self.tracks.entry(frame.user_id).or_default());
        let position = (self.offset + frame.position).max(track.end);
        track.entries.push(Entry {
            position,
            start: track.opus.len(),
            size: frame.opus.len() as u32,
            ssrc: frame.ssrc,
        });
        track.opus.extend_from_slice(&frame.opus);
        track.end = position + u64::from(samples);
    }

    /// Returns the IDs of the users who were recorded.
    pub fn users(&self) -> Vec<Snowflake> {
        self.tracks.keys().copied().collect()
    }

    /// Removes the recorded audio.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Decodes the audio of a user, or of everybody together.
    ///
    /// With `keep_silence`, the audio starts when the recording started and contains the pauses, so
    /// that the audio of several users fits together. This is always the case for everybody
    /// together. Returns ``None`` if there is no audio.
    pub fn read(&self, user_id: Option<Snowflake>, keep_silence: bool) -> Option<RecordingReader> {
        let tracks: Vec<_> = match user_id {
            Some(user_id) => vec![self.tracks.get(&user_id)?.clone()],
            None => self.tracks.values().cloned().collect(),
        };
        if tracks.is_empty() {
            return None;
        }
        let keep_silence = keep_silence || user_id.is_none();
        Some(RecordingReader {
            tracks: tracks
                .into_iter()
                .map(|track| TrackReader::new(track, keep_silence))
                .collect(),
            buffer: Vec::new(),
        })
    }

    /// Returns the audio of a user, or of everybody together, as an Ogg Opus file. The audio of one
    /// user is not encoded again, so this is fast and has the original quality. See [`Self::read`]
    /// for the parameters.
    pub fn to_ogg(
        &self,
        user_id: Option<Snowflake>,
        keep_silence: bool,
    ) -> Result<Option<Vec<u8>>> {
        // Somebody who was alone does not have to be mixed.
        let user_id = match user_id {
            None if self.tracks.len() == 1 => self.tracks.keys().next().copied(),
            user_id => user_id,
        };
        let Some(user_id) = user_id else {
            return self.read(None, true).map(encode_ogg).transpose();
        };
        let Some(track) = self.tracks.get(&user_id) else {
            return Ok(None);
        };
        let mut head = OpusHead::new(CHANNELS, SAMPLE_RATE).map_err(opus_error)?;
        // The audio before the first packet is not known, so there is nothing to skip.
        head.pre_skip = 0;
        let mut writer = OggOpusWriter::new(Vec::new(), head).map_err(opus_error)?;
        let mut written = 0;
        for entry in &track.entries {
            while keep_silence && written + u64::from(SAMPLES_PER_FRAME) <= entry.position {
                writer.write_packet(&SILENCE_FRAME).map_err(opus_error)?;
                written += u64::from(SAMPLES_PER_FRAME);
            }
            let frame = track.frame(entry);
            writer.write_packet(frame).map_err(opus_error)?;
            written += u64::from(samples(frame).unwrap_or(0));
        }
        writer.finish().map(Some).map_err(opus_error)
    }
}

fn encode_ogg(mut reader: RecordingReader) -> Result<Vec<u8>> {
    let channels = usize::from(CHANNELS);
    let size = SAMPLES_PER_FRAME as usize;
    let mut encoder =
        OpusEncoder::new(SAMPLE_RATE as i32, channels, Application::Audio).map_err(opus_error)?;
    encoder.bitrate_bps = 128_000;
    let head = OpusHead::for_encoder(&encoder, SAMPLE_RATE);
    let mut writer = OggOpusWriter::new(Vec::new(), head).map_err(opus_error)?;
    let mut pcm = vec![0i16; size * channels];
    let mut packet = vec![0u8; MAX_PACKET_BYTES];
    let mut is_last = false;
    while !is_last {
        let count = reader.read(&mut pcm)?;
        // The last frame is silence, because the encoder delays the audio by a few milliseconds.
        is_last = count == 0;
        pcm[count..].fill(0);
        let length = encoder
            .encode_s16(&pcm, size, &mut packet)
            .map_err(opus_error)?;
        writer.write_packet(&packet[..length]).map_err(opus_error)?;
    }
    writer.finish().map_err(opus_error)
}

/// Decodes a [`Recording`] in parts, as interleaved 16-bit samples with a sample rate of 48 kHz and
/// two channels. It is not affected by audio that is added later.
pub struct RecordingReader {
    tracks: Vec<TrackReader>,
    buffer: Vec<i16>,
}

impl std::fmt::Debug for RecordingReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecordingReader")
            .field("tracks", &self.tracks.len())
            .finish_non_exhaustive()
    }
}

impl RecordingReader {
    /// Fills the buffer with samples. Returns how many were written, which is less than the size of
    /// the buffer at the end.
    pub fn read(&mut self, output: &mut [i16]) -> Result<usize> {
        if let [track] = &mut *self.tracks {
            return track.read(output);
        }
        let mut longest = 0;
        let mut mixed = vec![0i32; output.len()];
        self.buffer.resize(output.len(), 0);
        for track in &mut self.tracks {
            let count = track.read(&mut self.buffer)?;
            longest = longest.max(count);
            for (sum, sample) in mixed.iter_mut().zip(&self.buffer[..count]) {
                *sum += i32::from(*sample);
            }
        }
        for (sample, sum) in output.iter_mut().zip(mixed) {
            *sample = sum.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
        }
        Ok(longest)
    }
}

struct TrackReader {
    track: Arc<Track>,
    next: usize,
    decoder: Option<(u32, FrameDecoder)>,
    keep_silence: bool,
    /// The number of silent values before the decoded ones.
    silence: u64,
    decoded: Vec<i16>,
    used: usize,
    end: u64,
}

impl TrackReader {
    fn new(track: Arc<Track>, keep_silence: bool) -> Self {
        Self {
            track,
            next: 0,
            decoder: None,
            keep_silence,
            silence: 0,
            decoded: Vec::new(),
            used: 0,
            end: 0,
        }
    }

    fn read(&mut self, output: &mut [i16]) -> Result<usize> {
        let mut filled = 0;
        while filled < output.len() {
            let free = &mut output[filled..];
            if self.silence > 0 {
                let count = self.silence.min(free.len() as u64) as usize;
                free[..count].fill(0);
                self.silence -= count as u64;
                filled += count;
            } else if self.used < self.decoded.len() {
                let count = free.len().min(self.decoded.len() - self.used);
                free[..count].copy_from_slice(&self.decoded[self.used..self.used + count]);
                self.used += count;
                filled += count;
            } else if !self.decode_next()? {
                break;
            }
        }
        Ok(filled)
    }

    fn decode_next(&mut self) -> Result<bool> {
        let Some(entry) = self.track.entries.get(self.next).copied() else {
            return Ok(false);
        };
        self.next += 1;
        self.decoded.clear();
        self.used = 0;
        // Every SSRC is a separate stream.
        if self
            .decoder
            .as_ref()
            .is_none_or(|(ssrc, _)| *ssrc != entry.ssrc)
        {
            self.decoder = Some((entry.ssrc, FrameDecoder::new()?));
        }
        let Some((_, decoder)) = &mut self.decoder else {
            return Err(Error::Closed);
        };
        decoder.skip_to(entry.position, &mut self.decoded);
        let frame = self.track.frame(&entry);
        let expected = samples(frame).unwrap_or(0);
        match decoder.decode(frame, entry.position) {
            Ok(pcm) => self.decoded.extend_from_slice(pcm),
            // One damaged frame must not make the whole recording unusable.
            Err(_) => self.decoded.resize(
                self.decoded.len() + expected as usize * usize::from(CHANNELS),
                0,
            ),
        }
        let end = entry.position + u64::from(expected);
        if self.keep_silence {
            let values = (end - self.end) * u64::from(CHANNELS);
            self.silence = values.saturating_sub(self.decoded.len() as u64);
        }
        self.end = end;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use opus_pure::{OggOpusReader, OpusDecoder};

    use super::*;

    /// One second of a tone, as Opus frames.
    fn tone(frequency: f32) -> Vec<Vec<u8>> {
        let mut encoder = OpusEncoder::new(48_000, 2, Application::Audio).unwrap();
        (0..50)
            .map(|frame| {
                let pcm: Vec<i16> = (0..960)
                    .flat_map(|i| {
                        let time = (frame * 960 + i) as f32 / 48_000.0;
                        let value = (time * frequency * std::f32::consts::TAU).sin();
                        [(value * 8000.0) as i16; 2]
                    })
                    .collect();
                let mut packet = vec![0; MAX_PACKET_BYTES];
                let size = encoder.encode_s16(&pcm, 960, &mut packet).unwrap();
                packet.truncate(size);
                packet
            })
            .collect()
    }

    fn push(recording: &mut Recording, user: u64, start: u64, frames: &[Vec<u8>], lost: &[usize]) {
        for (index, opus) in frames.iter().enumerate() {
            if lost.contains(&index) {
                continue;
            }
            recording.push(&AudioFrame {
                user_id: Snowflake(user),
                ssrc: user as u32,
                sequence: index as u16,
                timestamp: index as u32 * 960,
                position: start + index as u64 * 960,
                opus: opus.clone(),
                pcm: None,
            });
        }
    }

    fn read(recording: &Recording, user: Option<u64>, keep_silence: bool) -> Vec<i16> {
        let mut reader = recording.read(user.map(Snowflake), keep_silence).unwrap();
        let mut pcm = Vec::new();
        // The size does not have to match the frames.
        let mut buffer = vec![0; 1234];
        loop {
            let count = reader.read(&mut buffer).unwrap();
            pcm.extend_from_slice(&buffer[..count]);
            if count < buffer.len() {
                return pcm;
            }
        }
    }

    fn loudness(pcm: &[i16]) -> f64 {
        let sum: f64 = pcm.iter().map(|s| f64::from(*s).powi(2)).sum();
        (sum / pcm.len() as f64).sqrt()
    }

    #[test]
    fn users_are_aligned_and_mixed() {
        let mut recording = Recording::new();
        push(&mut recording, 1, 0, &tone(440.0), &[]);
        push(&mut recording, 2, 96_000, &tone(880.0), &[]);
        assert_eq!(recording.users(), [Snowflake(1), Snowflake(2)]);

        let second = 48_000 * 2;
        assert_eq!(read(&recording, Some(1), true).len(), second);
        let other = read(&recording, Some(2), true);
        assert_eq!(other.len(), second * 3);
        assert!(other[..second * 2].iter().all(|s| *s == 0));
        assert!((loudness(&other[second * 2 + 4000..]) - 5657.0).abs() < 300.0);
        assert_eq!(read(&recording, Some(2), false).len(), second);

        let mixed = read(&recording, None, true);
        assert_eq!(mixed.len(), second * 3);
        assert!(loudness(&mixed[4000..second]) > 5000.0);
        assert!(mixed[second..second * 2].iter().all(|s| *s == 0));
        assert_eq!(mixed[second * 2..], other[second * 2..]);
        assert!(recording.read(Some(Snowflake(3)), true).is_none());
    }

    #[test]
    fn lost_frames_are_concealed() {
        let mut recording = Recording::new();
        push(&mut recording, 1, 0, &tone(440.0), &[20]);
        for keep_silence in [true, false] {
            let pcm = read(&recording, Some(1), keep_silence);
            assert_eq!(pcm.len(), 48_000 * 2);
            assert!(loudness(&pcm[20 * 1920..21 * 1920]) > 1000.0);
        }
    }

    #[test]
    fn a_recording_can_be_resumed_and_read_meanwhile() {
        let mut recording = Recording::new();
        push(&mut recording, 1, 0, &tone(440.0), &[]);
        let mut reader = recording.read(Some(Snowflake(1)), true).unwrap();
        recording.resume();
        push(&mut recording, 2, 0, &tone(440.0), &[]);
        push(&mut recording, 1, 48_000, &tone(440.0), &[]);
        let mut buffer = vec![0; 1_000_000];
        assert_eq!(reader.read(&mut buffer).unwrap(), 96_000);
        assert_eq!(read(&recording, Some(1), true).len(), 96_000 * 3);
        assert_eq!(read(&recording, Some(2), true).len(), 96_000 * 2);
        recording.clear();
        assert!(recording.read(None, true).is_none());
    }

    #[test]
    fn ogg_files_have_the_original_frames() {
        let frames = tone(440.0);
        let mut recording = Recording::new();
        push(&mut recording, 1, 48_000, &frames, &[]);
        let packets = |ogg: &[u8]| -> Vec<Vec<u8>> {
            let mut reader = OggOpusReader::new_strict(ogg).unwrap();
            reader
                .packets()
                .map(|packet| packet.unwrap().data)
                .collect()
        };
        // Nobody else is there to be mixed.
        for user in [Some(Snowflake(1)), None] {
            let found = packets(&recording.to_ogg(user, true).unwrap().unwrap());
            assert_eq!(found[..50], vec![SILENCE_FRAME.to_vec(); 50]);
            assert_eq!(found[50..], frames);
            assert_eq!(
                packets(&recording.to_ogg(user, false).unwrap().unwrap()),
                frames
            );
        }

        push(&mut recording, 2, 48_000, &tone(880.0), &[]);
        let mixed = packets(&recording.to_ogg(None, true).unwrap().unwrap());
        assert_eq!(mixed.len(), 101);
        let mut decoder = OpusDecoder::new(48_000, 2).unwrap();
        let mut buffer = vec![0i16; 1920];
        for packet in &mixed[..80] {
            decoder.decode_s16(packet, 960, &mut buffer).unwrap();
        }
        assert!(loudness(&buffer) > 5000.0);
        assert!(
            recording
                .to_ogg(Some(Snowflake(3)), true)
                .unwrap()
                .is_none()
        );
    }
}
