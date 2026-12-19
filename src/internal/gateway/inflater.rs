//! `compress=zlib-stream` transport compression.
//!
//! One zlib context spans the whole connection. Each payload ends with the
//! `Z_SYNC_FLUSH` suffix `00 00 ff ff`; until it arrives the bytes are buffered.

use flate2::{Decompress, FlushDecompress, Status};

/// The bytes at the end of each complete compressed message.
const ZLIB_SUFFIX: [u8; 4] = [0x00, 0x00, 0xff, 0xff];

/// Decompresses the messages of a gateway connection.
pub struct Inflater {
    /// The state of the decompression.
    decompress: Decompress,
    /// The compressed data received so far.
    buffer: Vec<u8>,
    /// The decompressed data of the last message.
    output: Vec<u8>,
}

impl Default for Inflater {
    /// Returns the default value.
    fn default() -> Self {
        Self::new()
    }
}

impl Inflater {
    /// Creates an empty inflater.
    pub fn new() -> Self {
        Self {
            decompress: Decompress::new(true),
            buffer: Vec::new(),
            output: Vec::new(),
        }
    }

    /// Adds a binary websocket message. Returns the decompressed data once a message is complete.
    pub fn push(&mut self, data: &[u8]) -> Result<Option<&[u8]>, flate2::DecompressError> {
        self.buffer.extend_from_slice(data);
        if self.buffer.len() < 4 || self.buffer[self.buffer.len() - 4..] != ZLIB_SUFFIX {
            return Ok(None);
        }

        self.output.clear();
        let mut offset = 0;
        loop {
            if self.output.capacity() - self.output.len() < 1024 {
                self.output.reserve((self.buffer.len() * 4).max(32 * 1024));
            }
            let in_before = self.decompress.total_in();
            let out_before = self.output.len();
            let status = self.decompress.decompress_vec(
                &self.buffer[offset..],
                &mut self.output,
                FlushDecompress::Sync,
            )?;
            offset += (self.decompress.total_in() - in_before) as usize;

            let made_progress =
                self.decompress.total_in() != in_before || self.output.len() != out_before;
            let output_full = self.output.len() == self.output.capacity();
            if status == Status::StreamEnd
                || (offset >= self.buffer.len() && !output_full)
                || !made_progress
            {
                break;
            }
        }
        self.buffer.clear();
        // Don't keep a huge buffer around after one large GUILD_CREATE.
        if self.buffer.capacity() > 1 << 20 {
            self.buffer.shrink_to(64 * 1024);
        }
        Ok(Some(&self.output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compress, Compression, FlushCompress};

    /// Checks inflates split stream.
    #[test]
    fn inflates_split_stream() {
        let mut compress = Compress::new(Compression::default(), true);
        let mut frames = Vec::new();
        for payload in [r#"{"op":10}"#, r#"{"op":11}"#] {
            let mut out = Vec::with_capacity(256);
            compress
                .compress_vec(payload.as_bytes(), &mut out, FlushCompress::Sync)
                .unwrap();
            frames.push(out);
        }

        let mut inflater = Inflater::new();
        let first = &frames[0];
        let (a, b) = first.split_at(first.len() / 2);
        assert!(inflater.push(a).unwrap().is_none());
        assert_eq!(inflater.push(b).unwrap().unwrap(), br#"{"op":10}"#);
        assert_eq!(inflater.push(&frames[1]).unwrap().unwrap(), br#"{"op":11}"#);
    }
}
