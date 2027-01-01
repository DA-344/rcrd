//! The native part of `rcrd.sinks`: `rcrd.AudioFrame`, and the receiver and storage of sinks.

use std::sync::{Arc, Mutex as StdMutex};

use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use tokio::sync::Mutex;

use super::convert::spawn;
use super::stubs::{init_doc, stubs};
use crate::internal::models::Snowflake;
use crate::internal::voice::rtp::{CHANNELS, SAMPLE_RATE};
use crate::internal::voice::{AudioFrame, ReceiveEvent, Recording, RecordingReader, VoiceReceiver};

/// How many events are given to Python at once.
const MAX_BATCH: usize = 64;
/// One second of audio.
const CHUNK: usize = SAMPLE_RATE as usize * CHANNELS as usize;

fn pcm_bytes<'py>(py: Python<'py>, pcm: &[i16]) -> PyResult<Bound<'py, PyBytes>> {
    PyBytes::new_with(py, pcm.len() * 2, |bytes| {
        for (bytes, sample) in bytes.as_chunks_mut().0.iter_mut().zip(pcm) {
            *bytes = sample.to_le_bytes();
        }
        Ok(())
    })
}

/// A short piece of audio that was received from a user, which is usually 20 milliseconds long.
#[pyclass(name = "AudioFrame", module = "rcrd", frozen, skip_from_py_object)]
pub struct PyAudioFrame(AudioFrame);

init_doc! { AudioFrame
    /// Creates a frame. This is only needed to test sinks, because frames are normally received.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`int`
    ///     The ID of the user who is speaking.
    /// opus: :class:`bytes`
    ///     The Opus frame.
    /// pcm: :class:`bytes` | :data:`None`
    ///     The decoded audio.
    /// time: :class:`float`
    ///     When the frame starts, in seconds since the recording started.
    /// ssrc: :class:`int`
    ///     The SSRC of the user.
    /// sequence: :class:`int`
    ///     The sequence number of the packet.
    /// timestamp: :class:`int`
    ///     The RTP timestamp of the packet.
    ///
    /// Raises
    /// -------
    /// ValueError
    ///     The time is not valid.
}

#[pymethods]
impl PyAudioFrame {
    #[new]
    #[pyo3(signature = (user_id, opus, *, pcm = None, time = 0.0, ssrc = 0, sequence = 0, timestamp = 0))]
    fn py_new(
        user_id: Snowflake,
        opus: Vec<u8>,
        pcm: Option<Vec<u8>>,
        time: f64,
        ssrc: u32,
        sequence: u16,
        timestamp: u32,
    ) -> PyResult<Self> {
        if !time.is_finite() || time < 0.0 {
            return Err(PyValueError::new_err("time must be a positive number"));
        }
        let pcm = pcm.map(|pcm| {
            let samples = pcm.as_chunks().0.iter();
            samples.map(|sample| i16::from_le_bytes(*sample)).collect()
        });
        Ok(Self(AudioFrame {
            user_id,
            ssrc,
            sequence,
            timestamp,
            position: (time * f64::from(SAMPLE_RATE)).round() as u64,
            opus,
            pcm,
        }))
    }

    /// :class:`int`: The ID of the user who is speaking.
    #[getter]
    fn user_id(&self) -> u64 {
        self.0.user_id.0
    }

    /// :class:`float`: When the frame starts, in seconds since the recording started. This is
    /// comparable between users.
    #[getter]
    fn time(&self) -> f64 {
        self.0.position as f64 / f64::from(SAMPLE_RATE)
    }

    /// :class:`float`: The duration of the frame in seconds.
    #[getter]
    fn duration(&self) -> f64 {
        f64::from(self.0.samples()) / f64::from(SAMPLE_RATE)
    }

    /// :class:`bytes`: The decrypted Opus frame.
    #[getter]
    fn opus<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.opus)
    }

    /// :class:`bytes`: The decoded audio: signed 16-bit little-endian samples, with a sample rate of
    /// 48 kHz and two channels.
    ///
    /// :exc:`ValueError` is raised if :attr:`AudioSink.decode` is :data:`False`.
    #[getter]
    fn pcm<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyBytes>> {
        match &self.0.pcm {
            Some(pcm) => pcm_bytes(py, pcm),
            None => Err(PyValueError::new_err(
                "the audio was not decoded, because `decode` of the sink is False",
            )),
        }
    }

    /// :class:`int`: The SSRC of the user, which identifies their audio in the voice connection.
    #[getter]
    fn ssrc(&self) -> u32 {
        self.0.ssrc
    }

    /// :class:`int`: The sequence number of the packet. It starts again at 0 after 65535.
    #[getter]
    fn sequence(&self) -> u16 {
        self.0.sequence
    }

    /// :class:`int`: The RTP timestamp of the packet. :attr:`time` is usually easier to use, because
    /// each user has another start.
    #[getter]
    fn timestamp(&self) -> u32 {
        self.0.timestamp
    }

    /// Returns the representation of the object.
    fn __repr__(&self) -> String {
        format!(
            "<AudioFrame user_id={} time={:.2} duration={:.2}>",
            self.0.user_id.0,
            self.time(),
            self.duration()
        )
    }
}

fn event_to_py(py: Python<'_>, event: ReceiveEvent) -> PyResult<Py<PyAny>> {
    match event {
        ReceiveEvent::Ssrc { user_id, ssrc } => ("ssrc", (user_id.0, ssrc)).into_py_any(py),
        ReceiveEvent::UserConnected(user) => ("user_connect", (user.0,)).into_py_any(py),
        ReceiveEvent::UserDisconnected(user) => ("user_disconnect", (user.0,)).into_py_any(py),
        ReceiveEvent::SpeakingStarted(user) => ("speaking_start", (user.0,)).into_py_any(py),
        ReceiveEvent::SpeakingStopped(user) => ("speaking_stop", (user.0,)).into_py_any(py),
        ReceiveEvent::Audio(frame) => ("audio", (PyAudioFrame(frame),)).into_py_any(py),
    }
}

/// The audio received by a voice connection. Receiving stops when this is deleted.
#[pyclass(name = "_VoiceReceiver", module = "rcrd", frozen)]
pub struct PyVoiceReceiver(pub(super) Arc<Mutex<VoiceReceiver>>);

#[pymethods]
impl PyVoiceReceiver {
    /// Returns the names and arguments of the next events, or nothing if receiving has stopped.
    fn next_events<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let receiver = self.0.clone();
        spawn(
            py,
            Box::pin(async move {
                let mut events = Vec::new();
                let mut receiver = receiver.lock().await;
                events.extend(receiver.recv().await);
                while !events.is_empty() && events.len() < MAX_BATCH {
                    match receiver.try_recv() {
                        Some(event) => events.push(event),
                        None => break,
                    }
                }
                drop(receiver);
                Python::attach(|py| {
                    events
                        .into_iter()
                        .map(|event| event_to_py(py, event))
                        .collect::<PyResult<Vec<_>>>()?
                        .into_py_any(py)
                })
            }),
        )
    }
}

/// The storage of a recording sink.
#[pyclass(name = "_Recording", module = "rcrd", frozen)]
#[derive(Default)]
pub struct PyRecording(StdMutex<Recording>);

impl PyRecording {
    fn lock(&self) -> std::sync::MutexGuard<'_, Recording> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[pymethods]
impl PyRecording {
    #[new]
    fn py_new() -> Self {
        Self::default()
    }

    /// Adds a frame.
    fn push(&self, frame: &Bound<'_, PyAudioFrame>) {
        self.lock().push(&frame.get().0);
    }

    /// Continues after the existing audio.
    fn resume(&self) {
        self.lock().resume();
    }

    /// Removes the audio.
    fn clear(&self) {
        self.lock().clear();
    }

    /// Returns the IDs of the users.
    fn users(&self) -> Vec<u64> {
        self.lock().users().iter().map(|id| id.0).collect()
    }

    /// Returns an iterator over the decoded audio, or nothing if there is none.
    fn read(&self, user_id: Option<Snowflake>, keep_silence: bool) -> Option<PyRecordingReader> {
        let reader = self.lock().read(user_id, keep_silence)?;
        Some(PyRecordingReader(StdMutex::new(reader)))
    }

    /// Returns an Ogg Opus file, or nothing if there is no audio.
    fn to_ogg<'py>(
        &self,
        py: Python<'py>,
        user_id: Option<Snowflake>,
        keep_silence: bool,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        // The audio is shared and not copied, so that the recording can continue meanwhile.
        let recording = self.lock().clone();
        let ogg = py.detach(|| recording.to_ogg(user_id, keep_silence))?;
        Ok(ogg.map(|ogg| PyBytes::new(py, &ogg)))
    }
}

/// Decodes a recording, one second at a time.
#[pyclass(name = "_RecordingReader", module = "rcrd", frozen)]
pub struct PyRecordingReader(StdMutex<RecordingReader>);

#[pymethods]
impl PyRecordingReader {
    fn __iter__(slf: Bound<'_, Self>) -> Bound<'_, Self> {
        slf
    }

    fn __next__<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyBytes>>> {
        let pcm = py.detach(|| {
            let mut pcm = vec![0; CHUNK];
            let mut reader = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let count = reader.read(&mut pcm)?;
            pcm.truncate(count);
            Ok::<_, crate::internal::Error>(pcm)
        })?;
        if pcm.is_empty() {
            return Ok(None);
        }
        pcm_bytes(py, &pcm).map(Some)
    }
}

stubs! {
    "" => r#"
class AudioFrame:
    def __init__(self, user_id: SnowflakeLike, opus: bytes, *, pcm: bytes | None = None, time: float = 0.0, ssrc: int = 0, sequence: int = 0, timestamp: int = 0) -> None: ...
    @property
    def user_id(self) -> int: ...
    @property
    def time(self) -> float: ...
    @property
    def duration(self) -> float: ...
    @property
    def opus(self) -> bytes: ...
    @property
    def pcm(self) -> bytes: ...
    @property
    def ssrc(self) -> int: ...
    @property
    def sequence(self) -> int: ...
    @property
    def timestamp(self) -> int: ...

class _VoiceReceiver:
    async def next_events(self) -> list[tuple[str, tuple[Any, ...]]]: ...

class _Recording:
    def __init__(self) -> None: ...
    def push(self, frame: AudioFrame) -> None: ...
    def resume(self) -> None: ...
    def clear(self) -> None: ...
    def users(self) -> list[int]: ...
    def read(self, user_id: SnowflakeLike | None, keep_silence: bool) -> Iterator[bytes] | None: ...
    def to_ogg(self, user_id: SnowflakeLike | None, keep_silence: bool) -> bytes | None: ...
"#
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyAudioFrame>()?;
    module.add_class::<PyVoiceReceiver>()?;
    module.add_class::<PyRecording>()?;
    module.add_class::<PyRecordingReader>()
}
