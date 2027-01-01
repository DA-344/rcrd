//! `rcrd.VoiceConnection`, and the voice connections with another class.
//!
//! The client keeps the Python object of each connection, in a [`VoiceBackend`]. It is released when
//! the client leaves the channel.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex as StdMutex};

use futures_util::future::BoxFuture;
use pyo3::exceptions::{PyRuntimeError, PyTypeError};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyTuple, PyType};
use pyo3_async_runtimes::TaskLocals;
use tokio::sync::{Mutex, mpsc};

use super::callback::call_python;
use super::channel::PyChannel;
use super::convert::{ToPy, awaitable, spawn};
use super::stubs::stubs;
use super::voice_receive::PyVoiceReceiver;
use crate::internal::gateway::VoiceServerUpdate;
use crate::internal::http::Http;
use crate::internal::models::{Snowflake, VoiceChannelRef, VoiceState};
use crate::internal::voice::{
    SpeakingFlags, VoiceBackend, VoiceConnection, VoiceConnectionInfo, VoiceEvent, VoiceEvents,
    VoiceOptions,
};

pub(super) fn voice_options(e2ee: bool) -> VoiceOptions {
    let mut options = VoiceOptions::default();
    if !e2ee {
        options.dave = None;
    }
    options
}

/// Represents a connection to a voice channel.
///
/// End-to-end encryption is handled automatically. Audio is sent as Opus frames with a sample rate of
/// 48 kHz, two channels and a duration of 20 milliseconds. Use :meth:`start_recording` to receive the
/// audio of other users.
///
/// A subclass can be passed to ``connect()``, to add methods and attributes. It is created with the
/// established connection as its only argument.
///
/// Parameters
/// -----------
/// connection: :class:`VoiceConnection`
///     The connection to use.
#[pyclass(
    name = "VoiceConnection",
    module = "rcrd",
    frozen,
    subclass,
    skip_from_py_object
)]
#[derive(Clone)]
pub struct PyVoiceConnection {
    connection: VoiceConnection,
    events: Option<Arc<Mutex<VoiceEvents>>>,
    /// The sink is removed when the recording ends, so this is not a permanent reference cycle.
    sink: Arc<StdMutex<Option<Py<PyAny>>>>,
}

impl PyVoiceConnection {
    pub fn new(connection: VoiceConnection, events: Option<VoiceEvents>) -> Self {
        Self {
            connection,
            events: events.map(|events| Arc::new(Mutex::new(events))),
            sink: Arc::default(),
        }
    }

    fn sink_slot(&self) -> std::sync::MutexGuard<'_, Option<Py<PyAny>>> {
        self.sink.lock().unwrap_or_else(|e| e.into_inner())
    }
}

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
    /// Creates a voice connection of a subclass from another one.
    #[new]
    fn py_new(connection: &Bound<'_, PyVoiceConnection>) -> Self {
        connection.get().clone()
    }

    // Subclasses call this with super(), which `object` would not accept.
    fn __init__(&self, connection: &Bound<'_, PyVoiceConnection>) {
        let _ = connection;
    }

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
    /// Waits for the next event of the connection, for example because it was lost or restored.
    /// This does not include audio, which is received by a sink: see :meth:`start_recording`.
    ///
    /// Returns
    /// --------
    /// tuple[:class:`VoiceEventKind`, dict[:class:`str`, Any]] | :data:`None`
    ///     The name and data of the event, or :data:`None` if the connection was closed.
    fn next_event<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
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
    /// Starts receiving the audio of the other users in the channel.
    ///
    /// Recording continues if the client is moved to another channel. It ends with
    /// :meth:`stop_recording`, or when the client leaves the channel.
    ///
    /// Parameters
    /// -----------
    /// sink: :class:`AudioSink`
    ///     What to do with the audio.
    ///
    /// Raises
    /// -------
    /// ClientException
    ///     The connection is already recording, or the sink is already used.
    /// GatewayException
    ///     The connection is closed, or the client is deafened and cannot receive audio.
    /// TypeError
    ///     ``sink`` is not an :class:`AudioSink`.
    fn start_recording<'py>(
        slf: &Bound<'py, Self>,
        sink: Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        static START: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        START
            .import(slf.py(), "rcrd.sinks", "_start")?
            .call1((slf, sink))
    }

    /// |coro|
    ///
    /// Stops receiving audio, and waits until the sink has handled everything that was received.
    ///
    /// Raises
    /// -------
    /// ClientException
    ///     The connection is not recording.
    ///
    /// Returns
    /// --------
    /// :class:`AudioSink`
    ///     The sink that was passed to :meth:`start_recording`.
    fn stop_recording<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyAny>> {
        static STOP: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
        STOP.import(slf.py(), "rcrd.sinks", "_stop")?.call1((slf,))
    }

    /// :class:`AudioSink` | :data:`None`: The sink that receives the audio, or :data:`None` if the
    /// connection is not recording.
    #[getter]
    fn sink(&self, py: Python<'_>) -> Option<Py<PyAny>> {
        self.sink_slot().as_ref().map(|sink| sink.clone_ref(py))
    }

    fn _set_sink(&self, sink: Option<Py<PyAny>>) {
        let previous = std::mem::replace(&mut *self.sink_slot(), sink);
        // Dropping it can run code of the user.
        drop(previous);
    }

    fn _receive(&self, decode: bool) -> PyResult<PyVoiceReceiver> {
        let receiver = self.connection.start_receiving(decode)?;
        Ok(PyVoiceReceiver(Arc::new(Mutex::new(receiver))))
    }

    fn _stop_receiving(&self) {
        self.connection.stop_receiving();
    }

    fn _fetch_user<'py>(&self, py: Python<'py>, user_id: Snowflake) -> PyResult<Bound<'py, PyAny>> {
        let connection = self.connection.clone();
        spawn(
            py,
            Box::pin(async move {
                let user = connection.fetch_user(user_id).await?;
                Python::attach(|py| match user {
                    Ok(member) => Ok(member.to_py(py)?.unbind()),
                    Err(user) => Ok(user.to_py(py)?.unbind()),
                })
            }),
        )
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
    fn __repr__(slf: &Bound<'_, Self>) -> PyResult<String> {
        let connection = &slf.get().connection;
        Ok(format!(
            "<{} guild_id={} connected={}>",
            slf.get_type().name()?,
            connection.guild_id().0,
            connection.is_connected()
        ))
    }
}

/// The voice server that a :class:`VoiceProtocol` has to connect to.
#[pyclass(name = "VoiceConnectionInfo", module = "rcrd", frozen)]
pub struct PyVoiceConnectionInfo(VoiceConnectionInfo);

#[pymethods]
impl PyVoiceConnectionInfo {
    /// :class:`int`: The ID of the guild.
    #[getter]
    fn guild_id(&self) -> u64 {
        self.0.guild_id.0
    }

    /// :class:`int` | :data:`None`: The ID of the channel.
    #[getter]
    fn channel_id(&self) -> Option<u64> {
        self.0.channel_id.map(|id| id.0)
    }

    /// :class:`int`: The ID of the client's user.
    #[getter]
    fn user_id(&self) -> u64 {
        self.0.user_id.0
    }

    /// :class:`str`: The ID of the voice session.
    #[getter]
    fn session_id(&self) -> &str {
        &self.0.session_id
    }

    /// :class:`str`: The token of the voice server. It must be kept secret.
    #[getter]
    fn token(&self) -> &str {
        &self.0.token
    }

    /// :class:`str`: The address of the voice server, without a scheme.
    #[getter]
    fn endpoint(&self) -> &str {
        &self.0.endpoint
    }

    /// Returns the representation of the object, without the token.
    fn __repr__(&self) -> String {
        let info = &self.0;
        format!(
            "<VoiceConnectionInfo guild_id={} channel_id={} endpoint={:?}>",
            info.guild_id.0,
            info.channel_id.map_or(0, |id| id.0),
            info.endpoint
        )
    }
}

// ---- the connections kept by the client ------------------------------------------------------

/// A :class:`VoiceConnection`, or an instance of a subclass.
struct PyNative {
    object: Py<PyAny>,
    connection: VoiceConnection,
}

impl VoiceBackend for PyNative {
    fn connection(&self) -> Option<&VoiceConnection> {
        Some(&self.connection)
    }

    fn is_closed(&self) -> bool {
        self.connection.is_closed()
    }

    fn server_updated(&self, update: &VoiceServerUpdate, info: &VoiceConnectionInfo) {
        self.connection.server_updated(update, info);
    }

    fn state_updated(&self, state: &VoiceState, info: &VoiceConnectionInfo) {
        self.connection.state_updated(state, info);
    }

    fn disconnect(&self) -> BoxFuture<'static, ()> {
        VoiceBackend::disconnect(&self.connection)
    }
}

enum ProtocolUpdate {
    State(Box<VoiceState>),
    Server(VoiceServerUpdate),
}

/// A :class:`VoiceProtocol`.
struct PyProtocol {
    object: Arc<Py<PyAny>>,
    locals: TaskLocals,
    updates: mpsc::UnboundedSender<(ProtocolUpdate, VoiceConnectionInfo)>,
    is_closed: Arc<AtomicBool>,
}

impl PyProtocol {
    fn new(object: Py<PyAny>, locals: TaskLocals) -> Self {
        let object = Arc::new(object);
        let is_closed = Arc::new(AtomicBool::new(false));
        let (updates, mut received) = mpsc::unbounded_channel();
        // Updates are handled in order, and never block the events of the client. This ends when the
        // client drops the backend.
        let (target, closed) = (object.clone(), is_closed.clone());
        pyo3_async_runtimes::tokio::get_runtime().spawn(pyo3_async_runtimes::tokio::scope(
            locals.clone(),
            async move {
                while let Some((update, info)) = received.recv().await {
                    if closed.load(Ordering::Acquire) {
                        break;
                    }
                    let result = call_python(
                        &target,
                        match update {
                            ProtocolUpdate::State(_) => "on_voice_state_update",
                            ProtocolUpdate::Server(_) => "on_voice_server_update",
                        },
                        |py| {
                            set_protocol_info(py, &target, info)?;
                            let update = match update {
                                ProtocolUpdate::State(state) => state.to_py(py)?,
                                ProtocolUpdate::Server(server) => server.to_py(py)?,
                            };
                            PyTuple::new(py, [update])
                        },
                        |_| Ok(()),
                    )
                    .await;
                    report(&target, result);
                }
            },
        ));
        Self {
            object,
            locals,
            updates,
            is_closed,
        }
    }
}

// The client cannot raise these exceptions anywhere, like the ones of caches.
fn report(object: &Py<PyAny>, result: PyResult<Option<()>>) {
    if let Err(error) = result {
        Python::attach(|py| error.write_unraisable(py, Some(object.bind(py))));
    }
}

/// Changes the `info` attribute, and returns it.
fn set_protocol_info<'py>(
    py: Python<'py>,
    object: &Py<PyAny>,
    info: VoiceConnectionInfo,
) -> PyResult<Bound<'py, PyVoiceConnectionInfo>> {
    let info = Bound::new(py, PyVoiceConnectionInfo(info))?;
    object.bind(py).call_method1("_set_info", (&info,))?;
    Ok(info)
}

async fn connect_protocol(object: &Py<PyAny>, info: VoiceConnectionInfo) -> PyResult<()> {
    call_python(
        object,
        "connect",
        |py| PyTuple::new(py, [set_protocol_info(py, object, info)?]),
        |_| Ok(()),
    )
    .await?;
    Ok(())
}

impl VoiceBackend for PyProtocol {
    fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::Acquire)
    }

    fn server_updated(&self, update: &VoiceServerUpdate, info: &VoiceConnectionInfo) {
        let update = ProtocolUpdate::Server(update.clone());
        let _ = self.updates.send((update, info.clone()));
    }

    fn state_updated(&self, state: &VoiceState, info: &VoiceConnectionInfo) {
        let update = ProtocolUpdate::State(Box::new(state.clone()));
        let _ = self.updates.send((update, info.clone()));
    }

    fn disconnect(&self) -> BoxFuture<'static, ()> {
        if self.is_closed.swap(true, Ordering::AcqRel) {
            return Box::pin(std::future::ready(()));
        }
        let object = self.object.clone();
        let task = pyo3_async_runtimes::tokio::get_runtime().spawn(
            pyo3_async_runtimes::tokio::scope(self.locals.clone(), async move {
                let result = call_python(
                    &object,
                    "disconnect",
                    |py| Ok(PyTuple::empty(py)),
                    |_| Ok(()),
                )
                .await;
                report(&object, result);
            }),
        );
        Box::pin(async move {
            let _ = task.await;
        })
    }
}

fn backend_object<'py>(py: Python<'py>, backend: &dyn VoiceBackend) -> PyResult<Bound<'py, PyAny>> {
    let any: &dyn std::any::Any = backend;
    if let Some(native) = any.downcast_ref::<PyNative>() {
        return Ok(native.object.bind(py).clone());
    }
    if let Some(protocol) = any.downcast_ref::<PyProtocol>() {
        return Ok(protocol.object.bind(py).clone());
    }
    match backend.connection() {
        // It was opened by Rust code, which has the events.
        Some(connection) => {
            Ok(Bound::new(py, PyVoiceConnection::new(connection.clone(), None))?.into_any())
        }
        None => Err(PyRuntimeError::new_err(
            "the voice connection is not available in Python",
        )),
    }
}

fn protocol_class(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    static CLASS: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    CLASS.import(py, "rcrd.voice", "VoiceProtocol")
}

/// Connects to a voice channel. `channel` is the Python object that is given to protocols.
pub(super) fn connect_voice<'py>(
    channel: &Bound<'py, PyAny>,
    target: VoiceChannelRef,
    cls: Option<Bound<'py, PyType>>,
    self_mute: bool,
    self_deaf: bool,
    options: VoiceOptions,
) -> PyResult<Bound<'py, PyAny>> {
    let py = channel.py();
    let native = py.get_type::<PyVoiceConnection>();
    let cls = cls.unwrap_or_else(|| native.clone());
    let client = target.http()?.gateway()?;
    let (guild_id, channel_id) = (target.guild_id, target.id);

    if cls.is_subclass(&native)? {
        let cls = cls.unbind();
        return spawn(
            py,
            Box::pin(async move {
                let weak = client.clone();
                let backend = client
                    .join_voice_with(
                        guild_id,
                        channel_id,
                        self_mute,
                        self_deaf,
                        |info| async move {
                            let (connection, events) =
                                VoiceConnection::connect(info, options).await?;
                            connection.set_deafened(self_deaf);
                            let connection = connection.with_client(&weak);
                            let result = Python::attach(|py| {
                                let base = PyVoiceConnection::new(connection.clone(), Some(events));
                                let base = Bound::new(py, base)?.into_any();
                                let cls = cls.bind(py);
                                let object = if cls.is(py.get_type::<PyVoiceConnection>()) {
                                    base
                                } else {
                                    cls.call1((base,))?
                                };
                                PyResult::Ok(object.unbind())
                            });
                            match result {
                                Ok(object) => Ok(Arc::new(PyNative { object, connection })),
                                Err(error) => {
                                    connection.disconnect();
                                    Err(error)
                                }
                            }
                        },
                    )
                    .await?;
                Ok(Python::attach(|py| backend.object.clone_ref(py)))
            }),
        );
    }

    if !cls.is_subclass(protocol_class(py)?)? {
        return Err(PyTypeError::new_err(format!(
            "{} is not a subclass of VoiceConnection or VoiceProtocol",
            cls.name()?
        )));
    }
    // This fails before the channel is joined if the class cannot be created.
    let object = cls.call1((channel,))?.unbind();
    let locals = pyo3_async_runtimes::tokio::get_current_locals(py)?;
    spawn(
        py,
        Box::pin(async move {
            let backend = client
                .join_voice_with(
                    guild_id,
                    channel_id,
                    self_mute,
                    self_deaf,
                    |info| async move {
                        connect_protocol(&object, info).await?;
                        PyResult::Ok(Arc::new(PyProtocol::new(object, locals)))
                    },
                )
                .await?;
            Ok(Python::attach(|py| backend.object.clone_ref(py)))
        }),
    )
}

/// Returns the Python object of the client's voice connection in a guild.
pub(super) fn voice_connection<'py>(
    py: Python<'py>,
    http: &Http,
    guild_id: Snowflake,
    cls: Option<Bound<'py, PyType>>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(backend) = http.gateway()?.voice_backend(guild_id) else {
        return Ok(None);
    };
    let object = backend_object(py, &*backend)?;
    if let Some(cls) = cls
        && !object.is_instance(&cls)?
    {
        return Err(PyTypeError::new_err(format!(
            "the voice connection is a {}, not a {}",
            object.get_type().name()?,
            cls.name()?
        )));
    }
    Ok(Some(object))
}

pub(super) fn voice_connections<'py>(
    py: Python<'py>,
    client: &crate::internal::DiscordClient,
) -> PyResult<Vec<Bound<'py, PyAny>>> {
    client
        .voice_backends()
        .iter()
        .map(|backend| backend_object(py, &**backend))
        .collect()
}

/// Leaves the voice channel of a protocol, if the client still uses it.
#[pyfunction]
fn _leave_voice<'py>(
    channel: &Bound<'py, PyAny>,
    protocol: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let (http, guild_id) = if let Ok(channel) = channel.cast::<PyChannel>() {
        let channel = channel.get();
        let guild_id = channel
            .guild_id
            .ok_or(crate::internal::Error::MissingField("guild_id"))?;
        (channel.http()?.clone(), guild_id)
    } else {
        let channel = channel.cast::<VoiceChannelRef>()?.get();
        (channel.http()?.clone(), channel.guild_id)
    };
    let client = http.gateway()?;
    let protocol = protocol.clone().unbind();
    awaitable(channel.py(), async move {
        let expected = |active: &dyn VoiceBackend| {
            let active: &dyn std::any::Any = active;
            active
                .downcast_ref::<PyProtocol>()
                .is_some_and(|active| active.object.is(&protocol))
        };
        client.leave_voice_if(guild_id, Some(expected)).await
    })
}

macro_rules! connect_stub {
    ($name:literal) => {
        concat!(
            "    @overload\n    async def ",
            $name,
            "(self, *, cls: None = None, self_mute: bool = False, self_deaf: bool = False, e2ee: bool = True) -> VoiceConnection: ...\n",
            "    @overload\n    async def ",
            $name,
            "[VoiceT: VoiceConnection | VoiceProtocol](self, *, cls: type[VoiceT], self_mute: bool = False, self_deaf: bool = False, e2ee: bool = True) -> VoiceT: ...\n",
        )
    };
}

// `Any` is there because the class is not known without the parameter.
macro_rules! voice_connection_stub {
    () => {
        "    @overload
    def voice_connection(self, cls: None = None) -> VoiceConnection | Any | None: ...
    @overload
    def voice_connection[VoiceT: VoiceConnection | VoiceProtocol](self, cls: type[VoiceT]) -> VoiceT | None: ...
"
    };
}

pub(super) use {connect_stub, voice_connection_stub};

stubs! {
    "" => r#"
def _leave_voice(channel: VoiceChannel | StageChannel | VoiceChannelRef, protocol: VoiceProtocol) -> Awaitable[None]: ...

class VoiceConnectionInfo:
    @property
    def guild_id(self) -> int: ...
    @property
    def channel_id(self) -> int | None: ...
    @property
    def user_id(self) -> int: ...
    @property
    def session_id(self) -> str: ...
    @property
    def token(self) -> str: ...
    @property
    def endpoint(self) -> str: ...

class VoiceConnection:
    def __init__(self, connection: VoiceConnection) -> None: ...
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
    async def next_event(self) -> tuple[VoiceEventKind, dict[str, Any]] | None: ...
    async def start_recording(self, sink: AudioSink) -> None: ...
    async def stop_recording(self) -> AudioSink: ...
    @property
    def sink(self) -> AudioSink | None: ...
    def _set_sink(self, sink: AudioSink | None) -> None: ...
    def _receive(self, decode: bool) -> _VoiceReceiver: ...
    def _stop_receiving(self) -> None: ...
    async def _fetch_user(self, user_id: SnowflakeLike) -> Member | User: ...
    async def leave(self) -> None: ...
    def disconnect(self) -> None: ...
    def request_backend_version(self) -> None: ...
"#
}

pub(super) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyVoiceConnection>()?;
    module.add_class::<PyVoiceConnectionInfo>()?;
    super::voice_receive::register(module)?;
    module.add_function(wrap_pyfunction!(_leave_voice, module)?)
}
