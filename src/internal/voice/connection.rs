//! A voice connection: voice websocket (v8) + UDP audio transport.
//!
//! Usually created through `DiscordClient::join_voice`, which performs the
//! main-gateway half (Voice State Update → `VOICE_STATE_UPDATE` +
//! `VOICE_SERVER_UPDATE`). [`VoiceConnection::connect`] can also be used
//! directly with the values from those two events.
//!
//! Audio is sent as already-encoded Opus frames (48 kHz stereo, 20 ms);
//! [`VoiceConnection::send_opus`] paces them at one frame per 20 ms.

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, RwLock, Weak};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use serde_json::value::RawValue;
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::{Mutex, mpsc, oneshot};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep, sleep_until, timeout};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::crypto::{Cipher, EncryptionMode};
use super::dave::{self, DaveOutgoing, DaveSession};
use super::opcode::{VoiceCloseCode, VoiceOpCode};
use super::payload::{
    ClientDisconnect, ClientFlags, ClientsConnect, SelectProtocol, SelectProtocolData,
    SessionDescription, Speaking, SpeakingFlags, VoiceBackendVersion, VoiceClientFlags,
    VoiceHeartbeat, VoiceHello, VoiceIdentify, VoiceReady, VoiceResume,
};
use super::rtp::{
    FRAME_DURATION, RtpHeader, SAMPLES_PER_FRAME, SILENCE_FRAME, SILENCE_FRAMES_BEFORE_STOP,
    ip_discovery_request, is_rtcp, parse_ip_discovery,
};
use crate::internal::error::{Error, Result};
use crate::internal::gateway::random_u64;
use crate::internal::models::Snowflake;

/// The type of the websocket stream.
type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// The version of the voice gateway.
pub const VOICE_GATEWAY_VERSION: u8 = 8;
/// The number of times to try resuming a voice session.
const MAX_RESUME_ATTEMPTS: u32 = 5;

/// The information needed to connect to a voice server.
#[derive(Debug, Clone)]
pub struct VoiceConnectionInfo {
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The ID of the channel.
    pub channel_id: Option<Snowflake>,
    /// The ID of the user.
    pub user_id: Snowflake,
    /// The ID of the voice session, received in a voice state update event.
    pub session_id: String,
    /// The voice token, received in a voice server update event.
    pub token: String,
    /// The address of the voice server, received in a voice server update event.
    pub endpoint: String,
}

/// The settings of a voice connection.
pub struct VoiceOptions {
    /// The session used for end-to-end encryption. If this is ``None``, channels that require
    /// end-to-end encryption cannot be joined.
    pub dave: Option<Box<dyn DaveSession>>,
    /// Whether to receive the audio of other users.
    pub receive_audio: bool,
    /// How long to wait until the connection is established.
    pub handshake_timeout: Duration,
}

impl Default for VoiceOptions {
    /// Returns the default value.
    fn default() -> Self {
        Self {
            dave: Some(Box::new(super::DaveySession::new())),
            receive_audio: false,
            handshake_timeout: Duration::from_secs(15),
        }
    }
}

impl std::fmt::Debug for VoiceOptions {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceOptions")
            .field("dave", &self.dave.is_some())
            .field("receive_audio", &self.receive_audio)
            .field("handshake_timeout", &self.handshake_timeout)
            .finish()
    }
}

/// An audio packet received from another user.
#[derive(Debug, Clone)]
pub struct VoicePacket {
    /// The SSRC of the user.
    pub ssrc: u32,
    /// The ID of the user, if it is known.
    pub user_id: Option<Snowflake>,
    /// The sequence number of the packet.
    pub sequence: u16,
    /// The RTP timestamp of the packet.
    pub timestamp: u32,
    /// The Opus frame.
    pub opus: Vec<u8>,
    /// Whether the frame is still end-to-end encrypted, because there is no session or
    /// decrypting it failed.
    pub e2ee_encrypted: bool,
}

/// An event received from a voice connection.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum VoiceEvent {
    /// The connection was established. This is also received after moving to another voice
    /// server.
    Ready {
        ssrc: u32,
        mode: EncryptionMode,
        dave_protocol_version: u16,
    },
    /// A user's speaking state changed.
    Speaking {
        user_id: Option<Snowflake>,
        ssrc: u32,
        speaking: SpeakingFlags,
    },
    /// Users joined the voice channel.
    ClientsConnect(Vec<Snowflake>),
    /// A user left the voice channel.
    ClientDisconnect(Snowflake),
    /// The Clips settings of a user were received.
    ClientFlags {
        user_id: Snowflake,
        flags: VoiceClientFlags,
    },
    /// The requested versions of the voice backend were received.
    BackendVersion {
        voice: Option<String>,
        rtc_worker: Option<String>,
    },
    /// An audio packet was received.
    Audio(VoicePacket),
    /// The connection was lost and is being restored.
    Reconnecting { code: Option<u16>, reason: String },
    /// The connection was restored.
    Resumed,
    /// The connection was closed.
    Disconnected { code: Option<u16>, reason: String },
}

/// The stream of events of a voice connection.
#[derive(Debug)]
pub struct VoiceEvents(mpsc::UnboundedReceiver<VoiceEvent>);

impl VoiceEvents {
    /// Waits for the next event. Returns ``None`` once the connection is closed.
    pub async fn recv(&mut self) -> Option<VoiceEvent> {
        self.0.recv().await
    }

    /// Returns the next event if there is one, without waiting.
    pub fn try_recv(&mut self) -> Option<VoiceEvent> {
        self.0.try_recv().ok()
    }
}

/// A message sent from a handle to its voice connection.
enum WsCommand {
    /// Changes the speaking state.
    Speaking(SpeakingFlags, oneshot::Sender<Result<()>>),
    /// Sets which audio should be received.
    MediaSinkWants(Value),
    /// Requests the versions of the voice backend.
    BackendVersion,
    /// Moves the connection to another voice server.
    NewServer { token: String, endpoint: String },
    /// Closes the connection.
    Disconnect,
}

/// The connection used to send and receive audio.
struct Transport {
    /// The UDP socket.
    udp: Arc<UdpSocket>,
    /// The SSRC of the client.
    ssrc: u32,
    /// The cipher used to encrypt packets.
    cipher: Arc<Cipher>,
    /// The task that receives audio.
    receiver: Option<JoinHandle<()>>,
}

impl Drop for Transport {
    /// Stops the task that receives audio.
    fn drop(&mut self) {
        if let Some(task) = self.receiver.take() {
            task.abort();
        }
    }
}

/// The state of the audio being sent.
struct SendState {
    /// The sequence number of the next packet.
    sequence: u16,
    /// The RTP timestamp of the next packet.
    timestamp: u32,
    /// The nonce of the next packet.
    nonce: u32,
    /// Whether the client is marked as speaking.
    speaking: bool,
    /// When the next frame should be sent.
    next_frame: Option<Instant>,
}

/// The DAVE session, shared by the tasks of a connection.
type SharedDave = Arc<StdMutex<Box<dyn DaveSession>>>;

/// The state shared by every clone of a voice connection.
struct Inner {
    /// The ID of the guild.
    guild_id: Snowflake,
    /// The channel used to send messages to the connection.
    commands: mpsc::UnboundedSender<WsCommand>,
    /// The active transport, if the client is connected.
    transport: RwLock<Option<Arc<Transport>>>,
    /// The state of the audio being sent.
    sender: Mutex<SendState>,
    /// The session used for end-to-end encryption.
    dave: Option<SharedDave>,
    /// The IDs of the users, mapped by SSRC.
    users: RwLock<HashMap<u32, Snowflake>>,
}

impl Inner {
    /// Returns the active transport, or an error if the client is not connected.
    fn transport(&self) -> Result<Arc<Transport>> {
        self.transport
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or(Error::Closed)
    }
}

/// A connection to a voice channel. Clones control the same connection.
#[derive(Clone)]
pub struct VoiceConnection {
    /// The state shared by every clone.
    inner: Arc<Inner>,
    /// The client the connection belongs to.
    client: Option<std::sync::Weak<crate::internal::client::ClientInner>>,
}

impl std::fmt::Debug for VoiceConnection {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceConnection")
            .field("guild_id", &self.inner.guild_id)
            .finish()
    }
}

impl VoiceConnection {
    /// Opens the voice websocket, performs the handshake (Identify → Ready →
    /// IP discovery → Select Protocol → Session Description) and starts the
    /// background tasks.
    pub async fn connect(
        info: VoiceConnectionInfo,
        options: VoiceOptions,
    ) -> Result<(Self, VoiceEvents)> {
        let (events_tx, events_rx) = mpsc::unbounded_channel();
        let (commands_tx, commands_rx) = mpsc::unbounded_channel();
        let dave = options.dave.map(|mut session| {
            session.init(info.user_id, info.channel_id);
            Arc::new(StdMutex::new(session))
        });
        let max_dave = dave.as_ref().map_or(0, |d| lock(d).max_protocol_version());
        let initial = random_u64();
        let inner = Arc::new(Inner {
            guild_id: info.guild_id,
            commands: commands_tx,
            transport: RwLock::new(None),
            sender: Mutex::new(SendState {
                sequence: initial as u16,
                timestamp: (initial >> 16) as u32,
                nonce: 0,
                speaking: false,
                next_frame: None,
            }),
            dave: dave.clone(),
            users: RwLock::new(HashMap::new()),
        });

        let mut actor = Actor {
            info,
            inner: Arc::downgrade(&inner),
            dave,
            max_dave,
            events: events_tx,
            commands: commands_rx,
            receive_audio: options.receive_audio,
            ws: None,
            seq_ack: -1,
            heartbeat_interval: Duration::from_secs(5),
            next_heartbeat: Instant::now() + Duration::from_secs(3600),
            awaiting_ack: false,
        };
        match timeout(options.handshake_timeout, actor.establish()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => return Err(error),
            Err(_) => return Err(Error::Timeout("voice handshake")),
        }
        tokio::spawn(actor.run());
        Ok((
            Self {
                inner,
                client: None,
            },
            VoiceEvents(events_rx),
        ))
    }

    /// Returns the ID of the guild.
    pub fn guild_id(&self) -> Snowflake {
        self.inner.guild_id
    }

    /// Returns the SSRC of the client. This is ``None`` until the connection is established.
    pub fn ssrc(&self) -> Option<u32> {
        self.inner.transport().ok().map(|t| t.ssrc)
    }

    /// Returns the ID of the user an SSRC belongs to, if it is known.
    pub fn user_for_ssrc(&self, ssrc: u32) -> Option<Snowflake> {
        self.inner
            .users
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&ssrc)
            .copied()
    }

    /// Whether the client is connected to voice.
    pub fn is_connected(&self) -> bool {
        !self.inner.commands.is_closed() && self.inner.transport().is_ok()
    }

    /// Changes the speaking state of the client.
    pub async fn set_speaking(&self, flags: SpeakingFlags) -> Result<()> {
        let (tx, rx) = oneshot::channel();
        self.inner
            .commands
            .send(WsCommand::Speaking(flags, tx))
            .map_err(|_| Error::Closed)?;
        rx.await.map_err(|_| Error::Closed)?
    }

    /// Sends an Opus frame that contains 20 milliseconds of audio.
    ///
    /// Consecutive calls are slowed down to send one frame every 20 milliseconds. The client is
    /// marked as speaking before the first frame.
    pub async fn send_opus(&self, frame: &[u8]) -> Result<()> {
        let mut state = self.inner.sender.lock().await;
        if !state.speaking {
            self.set_speaking(SpeakingFlags::MICROPHONE).await?;
            state.speaking = true;
        }
        self.send_frame(&mut state, frame).await
    }

    /// Sends five frames of silence and marks the client as no longer speaking. This should be
    /// called when audio is paused.
    pub async fn stop_speaking(&self) -> Result<()> {
        let mut state = self.inner.sender.lock().await;
        if !state.speaking {
            return Ok(());
        }
        for _ in 0..SILENCE_FRAMES_BEFORE_STOP {
            self.send_frame(&mut state, &SILENCE_FRAME).await?;
        }
        state.speaking = false;
        state.next_frame = None;
        self.set_speaking(SpeakingFlags::empty()).await
    }

    /// Plays a sequence of Opus frames, followed by silence.
    pub async fn play<I, F>(&self, frames: I) -> Result<()>
    where
        I: IntoIterator<Item = F>,
        F: AsRef<[u8]>,
    {
        for frame in frames {
            self.send_opus(frame.as_ref()).await?;
        }
        self.stop_speaking().await
    }

    /// Encrypts and sends an Opus frame.
    async fn send_frame(&self, state: &mut SendState, frame: &[u8]) -> Result<()> {
        let transport = self.inner.transport()?;
        let payload = match &self.inner.dave {
            Some(session) => {
                let mut session = lock(session);
                if session.is_active() {
                    session
                        .encrypt_opus(frame)
                        .map_err(|e| Error::Voice(format!("DAVE encryption failed: {e}")))?
                } else {
                    frame.to_vec()
                }
            }
            None => frame.to_vec(),
        };
        let header = RtpHeader::build(state.sequence, state.timestamp, transport.ssrc);
        let packet = transport
            .cipher
            .encrypt_packet(&header, &payload, state.nonce)?;

        let now = Instant::now();
        let at = match state.next_frame {
            Some(at) if at + Duration::from_millis(100) > now => at,
            _ => now,
        };
        sleep_until(at).await;
        transport.udp.send(&packet).await?;

        state.next_frame = Some(at + FRAME_DURATION);
        state.sequence = state.sequence.wrapping_add(1);
        state.timestamp = state.timestamp.wrapping_add(SAMPLES_PER_FRAME);
        state.nonce = state.nonce.wrapping_add(1);
        Ok(())
    }

    /// Sets which users' audio should be received.
    ///
    /// ``any`` applies to every SSRC that is not listed. A value of 0 turns the audio off and 100
    /// turns it on.
    pub fn set_media_sink_wants(&self, any: u8, per_ssrc: &[(u32, u8)]) -> Result<()> {
        let mut map = serde_json::Map::new();
        map.insert("any".into(), any.into());
        for (ssrc, value) in per_ssrc {
            map.insert(ssrc.to_string(), (*value).into());
        }
        self.inner
            .commands
            .send(WsCommand::MediaSinkWants(Value::Object(map)))
            .map_err(|_| Error::Closed)
    }

    /// Requests the versions of the voice backend. They are received as
    /// [`VoiceEvent::BackendVersion`].
    pub fn request_backend_version(&self) -> Result<()> {
        self.inner
            .commands
            .send(WsCommand::BackendVersion)
            .map_err(|_| Error::Closed)
    }

    /// Moves the connection to another voice server.
    /// [`DiscordClient`](crate::internal::DiscordClient) does this automatically.
    pub fn update_server(&self, token: String, endpoint: String) -> Result<()> {
        self.inner
            .commands
            .send(WsCommand::NewServer { token, endpoint })
            .map_err(|_| Error::Closed)
    }

    /// Links the connection to the client that owns it.
    pub(crate) fn with_client(mut self, client: &crate::internal::DiscordClient) -> Self {
        self.client = Some(Arc::downgrade(&client.inner));
        self
    }

    /// Whether both handles belong to the same connection.
    pub(crate) fn same_connection(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// Leaves the voice channel.
    pub async fn leave(&self) -> Result<()> {
        let inner = self
            .client
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(|| {
                Error::Other("this voice connection has no attached Discord client".into())
            })?;
        crate::internal::DiscordClient { inner }.leave_voice_connection(self)
    }

    /// Closes the connection to the voice server. Use [`Self::leave`] to leave the voice channel as
    /// well.
    pub fn disconnect(&self) {
        let _ = self.inner.commands.send(WsCommand::Disconnect);
    }
}

/// Locks the DAVE session.
fn lock(session: &SharedDave) -> std::sync::MutexGuard<'_, Box<dyn DaveSession>> {
    session.lock().unwrap_or_else(|e| e.into_inner())
}

/// Returns the websocket URL of a voice server.
fn voice_url(endpoint: &str) -> String {
    let host = endpoint.trim_start_matches("wss://").trim_end_matches('/');
    format!("wss://{host}/?v={VOICE_GATEWAY_VERSION}")
}

/// Returns the current Unix time in milliseconds.
fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The reason why the websocket was closed.
struct Lost {
    /// The close code, if there was one.
    code: Option<u16>,
    /// A description of the reason.
    reason: String,
}

/// Something the voice connection has to handle.
enum Step {
    /// A websocket message was received.
    Frame(Option<std::result::Result<WsMessage, tokio_tungstenite::tungstenite::Error>>),
    /// A heartbeat has to be sent.
    Heartbeat,
    /// A message from a handle was received.
    Command(Option<WsCommand>),
}

/// A message that is part of the handshake.
enum Handshake {
    /// The connection was opened.
    Hello,
    /// The voice session has started.
    Ready(VoiceReady),
    /// The encryption key was received.
    Session(SessionDescription),
    /// The voice session was resumed.
    Resumed,
}

/// A voice gateway message whose data has not been parsed yet.
#[derive(Deserialize)]
struct RawVoicePayload<'a> {
    /// The opcode of the message.
    op: u8,
    /// The data of the message.
    #[serde(borrow)]
    d: Option<&'a RawValue>,
    /// The sequence number of the message.
    seq: Option<i64>,
}

/// The background task of a voice connection.
struct Actor {
    /// The information used to connect to the voice server.
    info: VoiceConnectionInfo,
    /// The state shared with the handles.
    inner: Weak<Inner>,
    /// The session used for end-to-end encryption.
    dave: Option<SharedDave>,
    /// The highest supported version of the DAVE protocol.
    max_dave: u16,
    /// The channel events are sent to.
    events: mpsc::UnboundedSender<VoiceEvent>,
    /// The messages sent by the handles.
    commands: mpsc::UnboundedReceiver<WsCommand>,
    /// Whether to receive the audio of other users.
    receive_audio: bool,
    /// The websocket, while it is connected.
    ws: Option<WsStream>,
    /// The last sequence number received.
    seq_ack: i64,
    /// The time between heartbeats.
    heartbeat_interval: Duration,
    /// When the next heartbeat is sent.
    next_heartbeat: Instant,
    /// Whether the last heartbeat has not been acknowledged yet.
    awaiting_ack: bool,
}

impl Actor {
    /// Sends an event to the receiver.
    fn emit(&self, event: VoiceEvent) {
        let _ = self.events.send(event);
    }

    /// Sends a JSON message to the voice server.
    async fn send_json<T: Serialize>(&mut self, op: VoiceOpCode, data: &T) -> Result<()> {
        let json = serde_json::to_string(&serde_json::json!({ "op": op, "d": data }))?;
        let ws = self.ws.as_mut().ok_or(Error::Closed)?;
        ws.send(WsMessage::text(json)).await?;
        Ok(())
    }

    /// Sends the messages of the DAVE session to the voice server.
    async fn send_dave(&mut self, outgoing: Vec<DaveOutgoing>) -> Result<()> {
        for message in outgoing {
            match message {
                DaveOutgoing::Json { op, data } => {
                    self.send_json(VoiceOpCode::from_value(op), &data).await?
                }
                DaveOutgoing::Binary { op, payload } => {
                    let ws = self.ws.as_mut().ok_or(Error::Closed)?;
                    ws.send(WsMessage::binary(dave::client_binary(op, &payload)))
                        .await?;
                }
            }
        }
        Ok(())
    }

    /// Connects the websocket to the voice server.
    async fn open_ws(&mut self) -> Result<()> {
        if let Some(mut old) = self.ws.take() {
            let _ = old.close(None).await;
        }
        let (ws, _) = connect_async(voice_url(&self.info.endpoint).as_str()).await?;
        self.ws = Some(ws);
        self.awaiting_ack = false;
        self.next_heartbeat = Instant::now() + Duration::from_secs(3600);
        Ok(())
    }

    /// Waits for the next message, heartbeat or command. Commands are only read if ``commands`` is
    /// true.
    async fn next(&mut self, commands: bool) -> Step {
        let Some(ws) = self.ws.as_mut() else {
            return Step::Frame(None);
        };
        tokio::select! {
            frame = ws.next() => Step::Frame(frame),
            _ = sleep_until(self.next_heartbeat) => Step::Heartbeat,
            command = self.commands.recv(), if commands => Step::Command(command),
        }
    }

    /// Sends a heartbeat, or reports the connection as lost if the last one was not acknowledged.
    async fn heartbeat(&mut self) -> std::result::Result<(), Lost> {
        if self.awaiting_ack {
            return Err(Lost {
                code: None,
                reason: "no heartbeat ACK".into(),
            });
        }
        self.awaiting_ack = true;
        self.next_heartbeat = Instant::now() + self.heartbeat_interval;
        let beat = VoiceHeartbeat {
            t: unix_ms(),
            seq_ack: self.seq_ack,
        };
        self.send_json(VoiceOpCode::Heartbeat, &beat)
            .await
            .map_err(|e| Lost {
                code: None,
                reason: format!("heartbeat failed: {e}"),
            })
    }

    /// Waits for the next message that is part of the handshake. Other messages are handled in the
    /// meantime.
    async fn next_handshake(&mut self) -> Result<Handshake> {
        loop {
            match self.next(false).await {
                Step::Heartbeat => {
                    if let Err(lost) = self.heartbeat().await {
                        return Err(Error::Voice(lost.reason));
                    }
                }
                Step::Command(_) => {}
                Step::Frame(None) => {
                    return Err(Error::Voice(
                        "voice websocket closed during handshake".into(),
                    ));
                }
                Step::Frame(Some(Err(error))) => return Err(error.into()),
                Step::Frame(Some(Ok(message))) => match self.handle_frame(message).await {
                    Ok(Some(step)) => return Ok(step),
                    Ok(None) => {}
                    Err(lost) => {
                        let code = lost.code.map(VoiceCloseCode::from_value);
                        let description = code.map_or("", VoiceCloseCode::description);
                        return Err(Error::Voice(format!(
                            "voice gateway closed ({:?}): {} {description}",
                            lost.code, lost.reason
                        )));
                    }
                },
            }
        }
    }

    /// Performs the whole handshake and sets up the transport.
    async fn establish(&mut self) -> Result<()> {
        self.open_ws().await?;
        let identify = VoiceIdentify {
            server_id: self.info.guild_id,
            user_id: self.info.user_id,
            session_id: self.info.session_id.clone(),
            token: self.info.token.clone(),
            max_dave_protocol_version: self.max_dave,
        };
        self.send_json(VoiceOpCode::Identify, &identify).await?;

        let ready = loop {
            if let Handshake::Ready(ready) = self.next_handshake().await? {
                break ready;
            }
        };

        let udp = UdpSocket::bind("0.0.0.0:0").await?;
        udp.connect((ready.ip.as_str(), ready.port)).await?;
        let (address, port) = discover_ip(&udp, ready.ssrc).await?;
        let mode = EncryptionMode::choose(&ready.modes).ok_or_else(|| {
            Error::Voice(format!("no supported encryption mode in {:?}", ready.modes))
        })?;
        let select = SelectProtocol {
            protocol: "udp",
            data: SelectProtocolData {
                address,
                port,
                mode: mode.clone(),
            },
        };
        self.send_json(VoiceOpCode::SelectProtocol, &select).await?;

        let session = loop {
            if let Handshake::Session(session) = self.next_handshake().await? {
                break session;
            }
        };
        let cipher = Arc::new(Cipher::new(&session.mode, &session.secret_key)?);
        if let Some(dave) = self.dave.clone() {
            let outgoing = lock(&dave).on_session_description(session.dave_protocol_version);
            self.send_dave(outgoing).await?;
        }

        let udp = Arc::new(udp);
        let receiver = self.receive_audio.then(|| {
            tokio::spawn(receive_loop(
                udp.clone(),
                cipher.clone(),
                self.inner.clone(),
                self.events.clone(),
            ))
        });
        let transport = Arc::new(Transport {
            udp,
            ssrc: ready.ssrc,
            cipher,
            receiver,
        });
        let inner = self.inner.upgrade().ok_or(Error::Closed)?;
        *inner.transport.write().unwrap_or_else(|e| e.into_inner()) = Some(transport);
        drop(inner);

        self.emit(VoiceEvent::Ready {
            ssrc: ready.ssrc,
            mode: session.mode,
            dave_protocol_version: session.dave_protocol_version,
        });
        Ok(())
    }

    /// Tries to resume the voice session.
    async fn resume(&mut self) -> Result<()> {
        self.open_ws().await?;
        let resume = VoiceResume {
            server_id: self.info.guild_id,
            session_id: self.info.session_id.clone(),
            token: self.info.token.clone(),
            seq_ack: self.seq_ack,
        };
        self.send_json(VoiceOpCode::Resume, &resume).await?;
        let wait = async {
            loop {
                if let Handshake::Resumed = self.next_handshake().await? {
                    return Ok::<(), Error>(());
                }
            }
        };
        timeout(Duration::from_secs(10), wait)
            .await
            .map_err(|_| Error::Timeout("voice resume"))?
    }

    /// Handles a websocket message.
    async fn handle_frame(
        &mut self,
        message: WsMessage,
    ) -> std::result::Result<Option<Handshake>, Lost> {
        match message {
            WsMessage::Text(text) => self.handle_text(text.as_str()).await,
            WsMessage::Binary(bytes) => {
                self.handle_binary(&bytes).await;
                Ok(None)
            }
            WsMessage::Close(frame) => {
                let code = frame.as_ref().map(|f| u16::from(f.code));
                let reason = frame.map(|f| f.reason.to_string()).unwrap_or_default();
                Err(Lost { code, reason })
            }
            _ => Ok(None),
        }
    }

    /// Handles a binary message.
    async fn handle_binary(&mut self, bytes: &[u8]) {
        let Some((seq, op, payload)) = dave::parse_server_binary(bytes) else {
            return;
        };
        self.seq_ack = i64::from(seq);
        if let Some(session) = self.dave.clone() {
            let outgoing = lock(&session).handle_binary(op, payload);
            let _ = self.send_dave(outgoing).await;
        }
    }

    /// Handles a JSON message.
    async fn handle_text(&mut self, text: &str) -> std::result::Result<Option<Handshake>, Lost> {
        let Ok(payload) = serde_json::from_str::<RawVoicePayload<'_>>(text) else {
            return Ok(None);
        };
        if let Some(seq) = payload.seq {
            self.seq_ack = seq;
        }
        let data = payload.d.map_or("null", RawValue::get);
        let parse_error = |what: &str| Lost {
            code: None,
            reason: format!("malformed {what}"),
        };

        match VoiceOpCode::from_value(payload.op) {
            VoiceOpCode::Hello => {
                let hello: VoiceHello =
                    serde_json::from_str(data).map_err(|_| parse_error("Hello"))?;
                self.heartbeat_interval =
                    Duration::from_secs_f64(hello.heartbeat_interval.max(1000.0) / 1000.0);
                self.next_heartbeat = Instant::now() + self.heartbeat_interval;
                return Ok(Some(Handshake::Hello));
            }
            VoiceOpCode::Ready => {
                let ready = serde_json::from_str(data).map_err(|_| parse_error("Ready"))?;
                return Ok(Some(Handshake::Ready(ready)));
            }
            VoiceOpCode::SessionDescription => {
                let session =
                    serde_json::from_str(data).map_err(|_| parse_error("Session Description"))?;
                return Ok(Some(Handshake::Session(session)));
            }
            VoiceOpCode::Resumed => return Ok(Some(Handshake::Resumed)),
            VoiceOpCode::HeartbeatAck => self.awaiting_ack = false,
            VoiceOpCode::Speaking => {
                if let Ok(speaking) = serde_json::from_str::<Speaking>(data) {
                    if let (Some(user_id), Some(inner)) = (speaking.user_id, self.inner.upgrade()) {
                        inner
                            .users
                            .write()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(speaking.ssrc, user_id);
                    }
                    self.emit(VoiceEvent::Speaking {
                        user_id: speaking.user_id,
                        ssrc: speaking.ssrc,
                        speaking: speaking.speaking,
                    });
                }
            }
            VoiceOpCode::ClientsConnect => {
                if let Ok(connect) = serde_json::from_str::<ClientsConnect>(data) {
                    if let Some(session) = &self.dave {
                        lock(session).on_clients_connect(&connect.user_ids);
                    }
                    self.emit(VoiceEvent::ClientsConnect(connect.user_ids));
                }
            }
            VoiceOpCode::ClientDisconnect => {
                if let Ok(disconnect) = serde_json::from_str::<ClientDisconnect>(data) {
                    if let Some(inner) = self.inner.upgrade() {
                        inner
                            .users
                            .write()
                            .unwrap_or_else(|e| e.into_inner())
                            .retain(|_, user| *user != disconnect.user_id);
                    }
                    if let Some(session) = &self.dave {
                        lock(session).on_client_disconnect(disconnect.user_id);
                    }
                    self.emit(VoiceEvent::ClientDisconnect(disconnect.user_id));
                }
            }
            VoiceOpCode::ClientFlags => {
                if let Ok(flags) = serde_json::from_str::<ClientFlags>(data) {
                    self.emit(VoiceEvent::ClientFlags {
                        user_id: flags.user_id,
                        flags: flags.flags,
                    });
                }
            }
            VoiceOpCode::VoiceBackendVersion => {
                let version: VoiceBackendVersion = serde_json::from_str(data).unwrap_or_default();
                self.emit(VoiceEvent::BackendVersion {
                    voice: version.voice,
                    rtc_worker: version.rtc_worker,
                });
            }
            VoiceOpCode::DavePrepareTransition
            | VoiceOpCode::DaveExecuteTransition
            | VoiceOpCode::DavePrepareEpoch => {
                if let Some(session) = self.dave.clone() {
                    let value: Value = serde_json::from_str(data).unwrap_or(Value::Null);
                    let outgoing = lock(&session).handle_json(payload.op, &value);
                    let _ = self.send_dave(outgoing).await;
                }
            }
            _ => {}
        }
        Ok(None)
    }

    /// Runs the connection after the handshake.
    async fn run(mut self) {
        loop {
            let lost = match self.next(true).await {
                Step::Heartbeat => self.heartbeat().await.err(),
                Step::Frame(None) => Some(Lost {
                    code: None,
                    reason: "voice websocket closed".into(),
                }),
                Step::Frame(Some(Err(error))) => Some(Lost {
                    code: None,
                    reason: error.to_string(),
                }),
                Step::Frame(Some(Ok(message))) => self.handle_frame(message).await.err(),
                Step::Command(None) | Step::Command(Some(WsCommand::Disconnect)) => {
                    self.shutdown(Some(1000), "disconnected".into()).await;
                    return;
                }
                Step::Command(Some(WsCommand::Speaking(flags, ack))) => {
                    let result = match self.inner.upgrade().map(|inner| inner.transport()) {
                        Some(Ok(transport)) => {
                            let speaking = Speaking {
                                speaking: flags,
                                delay: Some(0),
                                ssrc: transport.ssrc,
                                user_id: None,
                            };
                            self.send_json(VoiceOpCode::Speaking, &speaking).await
                        }
                        _ => Err(Error::Closed),
                    };
                    let _ = ack.send(result);
                    None
                }
                Step::Command(Some(WsCommand::MediaSinkWants(wants))) => {
                    let _ = self.send_json(VoiceOpCode::MediaSinkWants, &wants).await;
                    None
                }
                Step::Command(Some(WsCommand::BackendVersion)) => {
                    let _ = self
                        .send_json(VoiceOpCode::VoiceBackendVersion, &serde_json::json!({}))
                        .await;
                    None
                }
                Step::Command(Some(WsCommand::NewServer { token, endpoint })) => {
                    self.info.token = token;
                    self.info.endpoint = endpoint;
                    self.seq_ack = -1;
                    if let Err(error) = self.establish().await {
                        self.shutdown(None, format!("voice server change failed: {error}"))
                            .await;
                        return;
                    }
                    None
                }
            };

            if let Some(lost) = lost
                && !self.recover(lost).await
            {
                return;
            }
        }
    }

    /// Tries to restore a lost connection. Returns whether it was restored.
    async fn recover(&mut self, lost: Lost) -> bool {
        let resumable = lost
            .code
            .is_none_or(|code| VoiceCloseCode::from_value(code).can_resume());
        if !resumable {
            let code = lost.code.map(VoiceCloseCode::from_value);
            let reason = if lost.reason.is_empty() {
                code.map_or("", VoiceCloseCode::description).to_owned()
            } else {
                lost.reason
            };
            self.shutdown(lost.code, reason).await;
            return false;
        }
        self.emit(VoiceEvent::Reconnecting {
            code: lost.code,
            reason: lost.reason.clone(),
        });
        for attempt in 0..MAX_RESUME_ATTEMPTS {
            sleep(Duration::from_millis(500 * 2u64.pow(attempt))).await;
            if self.inner.strong_count() == 0 {
                return false;
            }
            match self.resume().await {
                Ok(()) => {
                    self.emit(VoiceEvent::Resumed);
                    return true;
                }
                Err(Error::Voice(reason)) if reason.contains("voice gateway closed") => {
                    self.shutdown(lost.code, reason).await;
                    return false;
                }
                Err(_) => {}
            }
        }
        self.shutdown(lost.code, format!("could not resume: {}", lost.reason))
            .await;
        false
    }

    /// Closes the connection and reports why it ended.
    async fn shutdown(&mut self, code: Option<u16>, reason: String) {
        if let Some(mut ws) = self.ws.take() {
            let frame = code.map(|code| CloseFrame {
                code: code.into(),
                reason: "".into(),
            });
            let _ = ws.close(frame).await;
        }
        if let Some(inner) = self.inner.upgrade() {
            inner
                .transport
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .take();
        }
        self.emit(VoiceEvent::Disconnected { code, reason });
    }
}

/// Finds the external IP address and port of the client.
async fn discover_ip(udp: &UdpSocket, ssrc: u32) -> Result<(String, u16)> {
    let request = ip_discovery_request(ssrc);
    let mut buffer = [0u8; 128];
    for _ in 0..5 {
        udp.send(&request).await?;
        if let Ok(Ok(len)) = timeout(Duration::from_secs(2), udp.recv(&mut buffer)).await
            && let Some(found) = parse_ip_discovery(&buffer[..len])
        {
            return Ok(found);
        }
    }
    Err(Error::Voice("IP discovery got no response".into()))
}

/// Receives audio packets and sends them as events.
async fn receive_loop(
    udp: Arc<UdpSocket>,
    cipher: Arc<Cipher>,
    inner: Weak<Inner>,
    events: mpsc::UnboundedSender<VoiceEvent>,
) {
    let mut buffer = vec![0u8; 4096];
    let mut errors = 0u32;
    loop {
        let len = match udp.recv(&mut buffer).await {
            Ok(len) => {
                errors = 0;
                len
            }
            Err(_) => {
                // e.g. ICMP port unreachable surfacing as ConnectionReset on Windows
                errors += 1;
                if errors > 50 {
                    return;
                }
                continue;
            }
        };
        let packet = &buffer[..len];
        if is_rtcp(packet) {
            continue;
        }
        let Ok((header, mut opus)) = cipher.decrypt_packet(packet) else {
            continue;
        };
        let Some(inner) = inner.upgrade() else { return };
        let user_id = inner
            .users
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(&header.ssrc)
            .copied();
        let mut e2ee_encrypted = dave::is_protocol_frame(&opus);
        if e2ee_encrypted
            && let (Some(session), Some(user_id)) = (&inner.dave, user_id)
            && let Ok(plain) = lock(session).decrypt_opus(user_id, &opus)
        {
            opus = plain;
            e2ee_encrypted = false;
        }
        drop(inner);
        let packet = VoicePacket {
            ssrc: header.ssrc,
            user_id,
            sequence: header.sequence,
            timestamp: header.timestamp,
            opus,
            e2ee_encrypted,
        };
        if events.send(VoiceEvent::Audio(packet)).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks builds voice URL.
    #[test]
    fn builds_voice_url() {
        assert_eq!(
            voice_url("sweetwater-12345.discord.media:2048"),
            "wss://sweetwater-12345.discord.media:2048/?v=8"
        );
        assert_eq!(voice_url("wss://host/"), "wss://host/?v=8");
    }

    /// Checks close code policy.
    #[test]
    fn close_code_policy() {
        assert!(VoiceCloseCode::VoiceServerCrashed.can_resume());
        assert!(!VoiceCloseCode::from_value(4014).can_resume());
        assert!(!VoiceCloseCode::from_value(4017).can_resume());
        assert!(VoiceCloseCode::from_value(1006).can_resume());
    }
}
