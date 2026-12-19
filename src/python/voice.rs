//! `rcrd.VoiceConnection`.

use std::sync::Arc;

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use tokio::sync::Mutex;

use super::convert::{ToPy, awaitable};
use super::stubs::stubs;
use crate::internal::voice::{
    SpeakingFlags, VoiceConnection, VoiceEvent, VoiceEvents, VoiceOptions,
};

/// Returns the settings of a voice connection.
pub(super) fn voice_options(receive_audio: bool, e2ee: bool) -> VoiceOptions {
    let mut options = VoiceOptions {
        receive_audio,
        ..Default::default()
    };
    if !e2ee {
        options.dave = None;
    }
    options
}

/// Represents a connection to a voice channel.
///
/// End-to-end encryption is handled automatically. Audio is sent and received as Opus frames with a sample rate of 48 kHz, two channels and a
/// duration of 20 milliseconds.
#[pyclass(name = "VoiceConnection", module = "rcrd", frozen)]
pub struct PyVoiceConnection {
    /// The voice connection.
    connection: VoiceConnection,
    /// The events of the connection.
    events: Option<Arc<Mutex<VoiceEvents>>>,
}

impl PyVoiceConnection {
    /// Creates a Python object for a voice connection.
    pub fn new(connection: VoiceConnection, events: Option<VoiceEvents>) -> Self {
        Self {
            connection,
            events: events.map(|events| Arc::new(Mutex::new(events))),
        }
    }
}

impl ToPy for PyVoiceConnection {
    /// Converts the value to a Python object.
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let copy = Self {
            connection: self.connection.clone(),
            events: self.events.clone(),
        };
        Ok(Bound::new(py, copy)?.into_any())
    }
}

/// Returns the name of an event and its data as a Python object.
fn event_to_py<'py>(
    py: Python<'py>,
    event: VoiceEvent,
) -> PyResult<(&'static str, Bound<'py, PyDict>)> {
    let data = PyDict::new(py);
    let kind = match event {
        VoiceEvent::Ready {
            ssrc,
            mode,
            dave_protocol_version,
        } => {
            data.set_item("ssrc", ssrc)?;
            data.set_item("mode", mode.as_str())?;
            data.set_item("dave_protocol_version", dave_protocol_version)?;
            "ready"
        }
        VoiceEvent::Speaking {
            user_id,
            ssrc,
            speaking,
        } => {
            data.set_item("user_id", user_id.map(|id| id.0))?;
            data.set_item("ssrc", ssrc)?;
            data.set_item("speaking", speaking.to_py(py)?)?;
            "speaking"
        }
        VoiceEvent::ClientsConnect(users) => {
            data.set_item("user_ids", users.iter().map(|id| id.0).collect::<Vec<_>>())?;
            "clients_connect"
        }
        VoiceEvent::ClientDisconnect(user) => {
            data.set_item("user_id", user.0)?;
            "client_disconnect"
        }
        VoiceEvent::ClientFlags { user_id, flags } => {
            data.set_item("user_id", user_id.0)?;
            data.set_item("flags", flags.to_py(py)?)?;
            "client_flags"
        }
        VoiceEvent::BackendVersion { voice, rtc_worker } => {
            data.set_item("voice", voice)?;
            data.set_item("rtc_worker", rtc_worker)?;
            "backend_version"
        }
        VoiceEvent::Audio(packet) => {
            data.set_item("ssrc", packet.ssrc)?;
            data.set_item("user_id", packet.user_id.map(|id| id.0))?;
            data.set_item("sequence", packet.sequence)?;
            data.set_item("timestamp", packet.timestamp)?;
            data.set_item("opus", PyBytes::new(py, &packet.opus))?;
            data.set_item("e2ee_encrypted", packet.e2ee_encrypted)?;
            "audio"
        }
        VoiceEvent::Reconnecting { code, reason } => {
            data.set_item("code", code)?;
            data.set_item("reason", reason)?;
            "reconnecting"
        }
        VoiceEvent::Resumed => "resumed",
        VoiceEvent::Disconnected { code, reason } => {
            data.set_item("code", code)?;
            data.set_item("reason", reason)?;
            "disconnected"
        }
    };
    Ok((kind, data))
}

#[pymethods]
impl PyVoiceConnection {
    /// :class:`int`: The ID of the guild the connection belongs to.
    #[getter]
    fn guild_id(&self) -> u64 {
        self.connection.guild_id().0
    }

    /// :class:`int` | :data:`None`: The SSRC of the client. This is :data:`None` until the connection is
    /// established.
    #[getter]
    fn ssrc(&self) -> Option<u32> {
        self.connection.ssrc()
    }

    /// :class:`bool`: Whether the client is connected to voice.
    #[getter]
    fn is_connected(&self) -> bool {
        self.connection.is_connected()
    }

    /// Returns the ID of the user an SSRC belongs to.
    ///
    /// Parameters
    /// -----------
    /// ssrc: :class:`int`
    ///     The SSRC found in a received audio packet.
    ///
    /// Returns
    /// --------
    /// :class:`int` | :data:`None`
    ///     The ID of the user, or :data:`None` if the SSRC is not known.
    fn user_for_ssrc(&self, ssrc: u32) -> Option<u64> {
        self.connection.user_for_ssrc(ssrc).map(|id| id.0)
    }

    /// |coro|
    ///
    /// Changes the client's speaking state. This must be called before sending audio.
    ///
    /// Parameters
    /// -----------
    /// flags: :class:`SpeakingFlags` | :class:`int`
    ///     The ways in which the client is transmitting audio.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Changing the speaking state failed.
    #[pyo3(signature = (flags = SpeakingFlags::MICROPHONE))]
    fn set_speaking<'py>(
        &self,
        py: Python<'py>,
        flags: SpeakingFlags,
    ) -> PyResult<Bound<'py, PyAny>> {
        let connection = self.connection.clone();
        awaitable(py, async move { connection.set_speaking(flags).await })
    }

    /// |coro|
    ///
    /// Marks the client as no longer speaking.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Changing the speaking state failed.
    fn stop_speaking<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let connection = self.connection.clone();
        awaitable(py, async move { connection.stop_speaking().await })
    }

    /// |coro|
    ///
    /// Sends a single Opus frame that contains 20 milliseconds of audio.
    ///
    /// Parameters
    /// -----------
    /// frame: :class:`bytes`
    ///     The Opus frame to send.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Sending the audio failed.
    fn send_opus<'py>(&self, py: Python<'py>, frame: Vec<u8>) -> PyResult<Bound<'py, PyAny>> {
        let connection = self.connection.clone();
        awaitable(py, async move { connection.send_opus(&frame).await })
    }

    /// |coro|
    ///
    /// Plays a sequence of Opus frames at the correct speed. The speaking state is changed
    /// automatically.
    ///
    /// Parameters
    /// -----------
    /// frames: Sequence[:class:`bytes`]
    ///     The Opus frames to play, each with 20 milliseconds of audio.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Sending the audio failed.
    fn play<'py>(&self, py: Python<'py>, frames: Vec<Vec<u8>>) -> PyResult<Bound<'py, PyAny>> {
        let connection = self.connection.clone();
        awaitable(py, async move { connection.play(frames).await })
    }

    /// |coro|
    ///
    /// Waits for the next voice event.
    ///
    /// Returns
    /// --------
    /// tuple[:class:`VoiceEventKind`, dict[:class:`str`, Any]] | :data:`None`
    ///     The name and data of the event, or :data:`None` if the connection was closed.
    fn recv<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let events = self.events.clone().ok_or_else(|| {
            PyRuntimeError::new_err("events belong to the connection returned by connect()")
        })?;
        pyo3_async_runtimes::tokio::future_into_py(py, async move {
            let event = events.lock().await.recv().await;
            Python::attach(|py| match event {
                Some(event) => Ok(event_to_py(py, event)?
                    .into_pyobject(py)?
                    .into_any()
                    .unbind()),
                None => Ok(py.None()),
            })
        })
    }

    /// |coro|
    ///
    /// Leaves the voice channel.
    fn leave<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let connection = self.connection.clone();
        awaitable(py, async move { connection.leave().await })
    }

    /// Closes the connection to the voice server.
    fn disconnect(&self) {
        self.connection.disconnect();
    }

    /// Requests the versions of the voice backend.
    /// The answer is received as a ``backend_version`` event.
    ///
    /// Raises
    /// -------
    /// GatewayException
    ///     Sending the request failed.
    fn request_backend_version(&self) -> PyResult<()> {
        self.connection
            .request_backend_version()
            .map_err(Into::into)
    }

    /// Returns the representation of the object.
    fn __repr__(&self) -> String {
        format!(
            "<VoiceConnection guild_id={} connected={}>",
            self.connection.guild_id().0,
            self.connection.is_connected()
        )
    }
}

stubs! {
    "" => r#"
class VoiceConnection:
    @property
    def guild_id(self) -> int: ...
    @property
    def ssrc(self) -> int | None: ...
    @property
    def is_connected(self) -> bool: ...
    def user_for_ssrc(self, ssrc: int) -> int | None: ...
    async def set_speaking(self, flags: SpeakingFlags | int = ...) -> None: ...
    async def stop_speaking(self) -> None: ...
    async def send_opus(self, frame: bytes) -> None: ...
    async def play(self, frames: Sequence[bytes]) -> None: ...
    async def recv(self) -> tuple[VoiceEventKind, dict[str, Any]] | None: ...
    async def leave(self) -> None: ...
    def disconnect(self) -> None: ...
    def request_backend_version(self) -> None: ...
"#
}

/// Adds the classes and functions to the native Python module.
pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyVoiceConnection>()
}
