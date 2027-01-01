//! A voice connection: voice websocket (v8) + UDP audio transport.
//!
//! Usually created through `DiscordClient::join_voice`, which performs the
//! main-gateway half (Voice State Update → `VOICE_STATE_UPDATE` +
//! `VOICE_SERVER_UPDATE`). [`VoiceConnection::connect`] can also be used
//! directly with the values from those two events.
//!
//! Audio is sent as already-encoded Opus frames (48 kHz stereo, 20 ms);
//! [`VoiceConnection::send_opus`] paces them at one frame per 20 ms.
//! [`VoiceConnection::start_receiving`] receives the audio of other users.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, RwLock, Weak};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use serde_json::value::RawValue;
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::{Mutex, mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, MissedTickBehavior, interval, sleep, sleep_until, timeout};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::crypto::{Cipher, EncryptionMode};
use super::dave::{self, DaveOutgoing, DaveSession, ProtocolFrame};
use super::opcode::{VoiceCloseCode, VoiceOpCode};
use super::payload::{
    ClientDisconnect, ClientFlags, ClientsConnect, SelectProtocol, SelectProtocolData,
    SessionDescription, Speaking, SpeakingFlags, VoiceBackendVersion, VoiceClientFlags,
    VoiceHeartbeat, VoiceHello, VoiceIdentify, VoiceReady, VoiceResume,
};
use super::receive::{Decrypt, Receiving, VoiceReceiver};
use super::rtp::{
    FRAME_DURATION, RtpHeader, SAMPLES_PER_FRAME, SILENCE_FRAME, SILENCE_FRAMES_BEFORE_STOP,
    ip_discovery_request, is_rtcp, parse_ip_discovery,
};
use crate::internal::error::{Error, Result};
use crate::internal::gateway::random_u64;
use crate::internal::models::Snowflake;
#[cfg(feature = "http")]
use crate::internal::models::{Member, User};

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// The version of the voice gateway.
pub const VOICE_GATEWAY_VERSION: u8 = 8;
const MAX_RESUME_ATTEMPTS: u32 = 5;
/// How long to wait for another voice server after the client was moved.
const MOVE_TIMEOUT: Duration = Duration::from_secs(5);
/// How often a packet is sent while audio is received, so that routers keep the UDP port open.
const KEEP_ALIVE: Duration = Duration::from_secs(10);
/// How often missing packets and the end of speaking are checked.
const RECEIVE_TICK: Duration = Duration::from_millis(20);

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
    /// How long to wait until the connection is established.
    pub handshake_timeout: Duration,
}

impl Default for VoiceOptions {
    fn default() -> Self {
        Self {
            dave: Some(Box::new(super::DaveySession::new())),
            handshake_timeout: Duration::from_secs(15),
        }
    }
}

impl std::fmt::Debug for VoiceOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceOptions")
            .field("dave", &self.dave.is_some())
            .field("handshake_timeout", &self.handshake_timeout)
            .finish()
    }
}

/// An event received from a voice connection. The audio of other users is received with
/// [`VoiceConnection::start_receiving`] instead.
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

enum WsCommand {
    Speaking(SpeakingFlags, oneshot::Sender<Result<()>>),
    MediaSinkWants(Value),
    BackendVersion,
    NewServer {
        token: String,
        endpoint: String,
    },
    NewState {
        channel_id: Option<Snowflake>,
        session_id: String,
    },
    Disconnect,
}

struct Transport {
    udp: Arc<UdpSocket>,
    ssrc: u32,
    cipher: Arc<Cipher>,
    receiver: JoinHandle<()>,
}

impl Drop for Transport {
    fn drop(&mut self) {
        self.receiver.abort();
    }
}

struct SendState {
    sequence: u16,
    timestamp: u32,
    nonce: u32,
    speaking: bool,
    next_frame: Option<Instant>,
}

type SharedDave = Arc<StdMutex<Box<dyn DaveSession>>>;

pub(super) struct Inner {
    guild_id: Snowflake,
    commands: mpsc::UnboundedSender<WsCommand>,
    transport: RwLock<Option<Arc<Transport>>>,
    sender: Mutex<SendState>,
    dave: Option<SharedDave>,
    users: RwLock<HashMap<u32, Snowflake>>,
    is_deafened: AtomicBool,
    next_receiver: AtomicU64,
    /// This is locked before `dave` and `users`.
    receiving: StdMutex<Option<Receiving>>,
    is_receiving: watch::Sender<bool>,
}

impl Inner {
    fn receiving<R>(&self, f: impl FnOnce(&mut Receiving, &mut Decrypt<'_>) -> R) -> Option<R> {
        let mut receiving = self.receiving.lock().unwrap_or_else(|e| e.into_inner());
        Some(f(receiving.as_mut()?, &mut |user_id, frame| {
            self.decrypt(user_id, frame)
        }))
    }

    fn decrypt(&self, user_id: Snowflake, frame: Vec<u8>) -> Option<Vec<u8>> {
        // Frames without the marker are not encrypted, for example during a transition.
        if ProtocolFrame::parse(&frame).is_none() {
            return Some(frame);
        }
        lock(self.dave.as_ref()?).decrypt_opus(user_id, &frame).ok()
    }

    fn identify(&self, ssrc: u32, user_id: Snowflake) {
        let mut receiving = self.receiving.lock().unwrap_or_else(|e| e.into_inner());
        self.users
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(ssrc, user_id);
        if let Some(receiving) = receiving.as_mut() {
            receiving.identify(ssrc, user_id, Instant::now(), &mut |user_id, frame| {
                self.decrypt(user_id, frame)
            });
        }
    }

    /// Stops the receiver with an ID, or any. The events that it already has are kept.
    pub(super) fn stop_receiving(&self, id: Option<u64>) {
        let mut receiving = self.receiving.lock().unwrap_or_else(|e| e.into_inner());
        let stopped = receiving.take_if(|receiving| id.is_none_or(|id| receiving.id == id));
        if let Some(mut stopped) = stopped {
            stopped.reset(Instant::now(), &mut |user_id, frame| {
                self.decrypt(user_id, frame)
            });
            self.is_receiving.send_replace(false);
        }
    }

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
    inner: Arc<Inner>,
    client: Option<std::sync::Weak<crate::internal::client::ClientInner>>,
}

impl std::fmt::Debug for VoiceConnection {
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
        let dave = options.dave.map(|session| Arc::new(StdMutex::new(session)));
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
            is_deafened: AtomicBool::new(false),
            next_receiver: AtomicU64::new(0),
            receiving: StdMutex::new(None),
            is_receiving: watch::Sender::new(false),
        });

        let mut actor = Actor {
            info,
            inner: Arc::downgrade(&inner),
            dave,
            max_dave,
            events: events_tx,
            commands: commands_rx,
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

    /// Whether the connection ended. This is not the same as [`Self::is_connected`], which is also
    /// false while it reconnects.
    pub fn is_closed(&self) -> bool {
        self.inner.commands.is_closed()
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

    /// Starts receiving the audio of other users, which can be decoded from Opus.
    ///
    /// Receiving continues if the connection moves to another voice server. It stops when the
    /// receiver is dropped, with [`Self::stop_receiving`], or when the connection is closed.
    /// This fails if audio is already received, or if the client is deafened, because Discord does
    /// not send audio then.
    pub fn start_receiving(&self, decode: bool) -> Result<VoiceReceiver> {
        let inner = &self.inner;
        if self.is_closed() {
            return Err(Error::Closed);
        }
        if inner.is_deafened.load(Ordering::Relaxed) {
            return Err(Error::Voice(
                "the client is deafened, so Discord does not send it audio".into(),
            ));
        }
        let mut active = inner.receiving.lock().unwrap_or_else(|e| e.into_inner());
        if active.is_some() {
            return Err(Error::Voice("audio is already being received".into()));
        }
        let id = inner.next_receiver.fetch_add(1, Ordering::Relaxed);
        let (sender, events) = mpsc::unbounded_channel();
        let now = Instant::now();
        let mut receiving = Receiving::new(id, sender, now);
        let users = inner.users.read().unwrap_or_else(|e| e.into_inner());
        for (ssrc, user_id) in &*users {
            receiving.identify(*ssrc, *user_id, now, &mut |_, _| None);
        }
        drop(users);
        *active = Some(receiving);
        drop(active);
        inner.is_receiving.send_replace(true);
        Ok(VoiceReceiver {
            events,
            decoders: decode.then(HashMap::new),
            connection: Arc::downgrade(inner),
            id,
        })
    }

    /// Stops receiving audio. The receiver still returns the audio that was received before.
    pub fn stop_receiving(&self) {
        self.inner.stop_receiving(None);
    }

    /// Some voice servers only send audio after the client has sent some, so this sends silence.
    async fn request_audio(&self) -> Result<()> {
        let mut state = self.inner.sender.lock().await;
        if state.speaking {
            return Ok(());
        }
        self.set_speaking(SpeakingFlags::MICROPHONE).await?;
        for _ in 0..SILENCE_FRAMES_BEFORE_STOP {
            self.send_frame(&mut state, &SILENCE_FRAME).await?;
        }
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

    /// Sets the channel and voice session of the client, which are used for the next voice server.
    /// [`DiscordClient`](crate::internal::DiscordClient) does this automatically.
    pub fn update_state(&self, channel_id: Option<Snowflake>, session_id: String) -> Result<()> {
        self.inner
            .commands
            .send(WsCommand::NewState {
                channel_id,
                session_id,
            })
            .map_err(|_| Error::Closed)
    }

    /// Sets whether the client is deafened, in which case it cannot receive audio.
    pub(crate) fn set_deafened(&self, is_deafened: bool) {
        self.inner.is_deafened.store(is_deafened, Ordering::Relaxed);
    }

    pub(crate) fn with_client(mut self, client: &crate::internal::DiscordClient) -> Self {
        self.client = Some(Arc::downgrade(&client.inner));
        self
    }

    pub(crate) fn same_connection(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    fn client(&self) -> Result<crate::internal::DiscordClient> {
        let inner = self
            .client
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(|| {
                Error::Other("this voice connection has no attached Discord client".into())
            })?;
        Ok(crate::internal::DiscordClient { inner })
    }

    /// Returns a user in the voice channel as a member, or as a user if they are not in the guild
    /// anymore. They are only fetched from Discord if they are not cached.
    #[cfg(feature = "http")]
    pub async fn fetch_user(
        &self,
        user_id: Snowflake,
    ) -> Result<std::result::Result<Member, Box<User>>> {
        let client = self.client()?;
        let cached = client.cache().member(self.guild_id(), user_id).await;
        if let Some(member) = cached.filter(|member| member.user.is_some()) {
            return Ok(Ok(member));
        }
        let state = client.cache().voice_state(self.guild_id(), user_id).await;
        let member = state.and_then(|state| state.member);
        if let Some(member) = member.filter(|member| member.user.is_some()) {
            return Ok(Ok(member));
        }
        let http = client.http();
        match http.get_guild_member(self.guild_id(), user_id).await {
            Ok(member) if member.user.is_some() => Ok(Ok(member)),
            _ => http.get_user(user_id).await.map(|user| Err(Box::new(user))),
        }
    }

    /// Leaves the voice channel.
    pub async fn leave(&self) -> Result<()> {
        self.client()?
            .leave_voice_if(
                self.guild_id(),
                Some(|active: &dyn super::VoiceBackend| {
                    active
                        .connection()
                        .is_some_and(|active| active.same_connection(self))
                }),
            )
            .await
    }

    /// Closes the connection to the voice server. Use [`Self::leave`] to leave the voice channel as
    /// well.
    pub fn disconnect(&self) {
        let _ = self.inner.commands.send(WsCommand::Disconnect);
    }
}

fn lock(session: &SharedDave) -> std::sync::MutexGuard<'_, Box<dyn DaveSession>> {
    session.lock().unwrap_or_else(|e| e.into_inner())
}

fn voice_url(endpoint: &str) -> String {
    // The local server of the tests does not use TLS.
    if cfg!(test) && endpoint.starts_with("ws://") {
        return endpoint.to_owned();
    }
    let host = endpoint.trim_start_matches("wss://").trim_end_matches('/');
    format!("wss://{host}/?v={VOICE_GATEWAY_VERSION}")
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

struct Lost {
    code: Option<u16>,
    reason: String,
}

enum Step {
    Frame(Option<std::result::Result<WsMessage, tokio_tungstenite::tungstenite::Error>>),
    Heartbeat,
    Command(Option<WsCommand>),
}

enum Handshake {
    Hello,
    Ready(VoiceReady),
    Session(SessionDescription),
    Resumed,
}

#[derive(Deserialize)]
struct RawVoicePayload<'a> {
    op: u8,
    #[serde(borrow)]
    d: Option<&'a RawValue>,
    seq: Option<i64>,
}

struct Actor {
    info: VoiceConnectionInfo,
    inner: Weak<Inner>,
    dave: Option<SharedDave>,
    max_dave: u16,
    events: mpsc::UnboundedSender<VoiceEvent>,
    commands: mpsc::UnboundedReceiver<WsCommand>,
    ws: Option<WsStream>,
    seq_ack: i64,
    heartbeat_interval: Duration,
    next_heartbeat: Instant,
    awaiting_ack: bool,
}

impl Actor {
    fn emit(&self, event: VoiceEvent) {
        let _ = self.events.send(event);
    }

    async fn send_json<T: Serialize>(&mut self, op: VoiceOpCode, data: &T) -> Result<()> {
        let json = serde_json::to_string(&serde_json::json!({ "op": op, "d": data }))?;
        let ws = self.ws.as_mut().ok_or(Error::Closed)?;
        ws.send(WsMessage::text(json)).await?;
        Ok(())
    }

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

    async fn establish(&mut self) -> Result<()> {
        // Another voice server has other SSRCs and another group for end-to-end encryption.
        if let Some(inner) = self.inner.upgrade() {
            inner.receiving(|receiving, decrypt| receiving.reset(Instant::now(), decrypt));
            inner
                .users
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
        }
        if let Some(dave) = &self.dave {
            lock(dave).init(self.info.user_id, self.info.channel_id);
        }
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

        let inner = self.inner.upgrade().ok_or(Error::Closed)?;
        let udp = Arc::new(udp);
        let receiver = tokio::spawn(receive_loop(
            udp.clone(),
            cipher.clone(),
            ready.ssrc,
            self.inner.clone(),
            inner.is_receiving.subscribe(),
        ));
        let transport = Arc::new(Transport {
            udp,
            ssrc: ready.ssrc,
            cipher,
            receiver,
        });
        *inner.transport.write().unwrap_or_else(|e| e.into_inner()) = Some(transport);
        drop(inner);

        self.emit(VoiceEvent::Ready {
            ssrc: ready.ssrc,
            mode: session.mode,
            dave_protocol_version: session.dave_protocol_version,
        });
        Ok(())
    }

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
                        inner.identify(speaking.ssrc, user_id);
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
                    if let Some(inner) = self.inner.upgrade() {
                        inner.receiving(|receiving, _| receiving.connected(&connect.user_ids));
                    }
                    self.emit(VoiceEvent::ClientsConnect(connect.user_ids));
                }
            }
            VoiceOpCode::ClientDisconnect => {
                if let Ok(disconnect) = serde_json::from_str::<ClientDisconnect>(data) {
                    if let Some(inner) = self.inner.upgrade() {
                        // The last audio is decrypted before the session forgets the user.
                        inner.receiving(|receiving, decrypt| {
                            receiving.disconnected(disconnect.user_id, Instant::now(), decrypt);
                        });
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
                    if !self.change_server(token, endpoint).await {
                        return;
                    }
                    None
                }
                Step::Command(Some(WsCommand::NewState {
                    channel_id,
                    session_id,
                })) => {
                    self.change_state(channel_id, session_id);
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

    fn change_state(&mut self, channel_id: Option<Snowflake>, session_id: String) {
        self.info.channel_id = channel_id;
        self.info.session_id = session_id;
    }

    /// Returns whether the connection can still be used.
    async fn change_server(&mut self, token: String, endpoint: String) -> bool {
        self.info.token = token;
        self.info.endpoint = endpoint;
        self.seq_ack = -1;
        if let Err(error) = self.establish().await {
            self.shutdown(None, format!("voice server change failed: {error}"))
                .await;
            return false;
        }
        true
    }

    /// Waits for the voice server of the channel the client was moved to. Returns nothing if it was
    /// disconnected instead.
    async fn wait_for_server(&mut self) -> Option<(String, String)> {
        loop {
            match self.commands.recv().await? {
                WsCommand::NewServer { token, endpoint } => return Some((token, endpoint)),
                WsCommand::NewState {
                    channel_id,
                    session_id,
                } => self.change_state(channel_id, session_id),
                WsCommand::Disconnect => return None,
                WsCommand::Speaking(_, ack) => {
                    let _ = ack.send(Err(Error::Closed));
                }
                WsCommand::MediaSinkWants(_) | WsCommand::BackendVersion => {}
            }
        }
    }

    async fn recover(&mut self, lost: Lost) -> bool {
        // Discord also closes the connection if somebody moves the client to another channel.
        if lost.code.map(VoiceCloseCode::from_value) == Some(VoiceCloseCode::Disconnected) {
            self.ws = None;
            if let Ok(Some((token, endpoint))) = timeout(MOVE_TIMEOUT, self.wait_for_server()).await
            {
                self.emit(VoiceEvent::Reconnecting {
                    code: lost.code,
                    reason: lost.reason,
                });
                return self.change_server(token, endpoint).await;
            }
        }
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
            inner.stop_receiving(None);
        }
        self.emit(VoiceEvent::Disconnected { code, reason });
    }
}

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

/// Receives packets while the connection has a receiver.
async fn receive_loop(
    udp: Arc<UdpSocket>,
    cipher: Arc<Cipher>,
    ssrc: u32,
    inner: Weak<Inner>,
    mut is_receiving: watch::Receiver<bool>,
) {
    let mut buffer = vec![0u8; 4096];
    loop {
        if is_receiving.wait_for(|active| *active).await.is_err() {
            return;
        }
        // These arrived before audio was wanted.
        while udp.try_recv(&mut buffer).is_ok() {}
        let Some(connection) = inner.upgrade() else {
            return;
        };
        tokio::spawn(async move {
            let connection = VoiceConnection {
                inner: connection,
                client: None,
            };
            let _ = connection.request_audio().await;
        });

        let mut tick = interval(RECEIVE_TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut keep_alive = interval(KEEP_ALIVE);
        loop {
            tokio::select! {
                received = udp.recv(&mut buffer) => {
                    // Errors can come from earlier packets, for example on Windows if a port was
                    // not reachable, so they do not end the connection.
                    let Ok(len) = received else {
                        sleep(Duration::from_millis(1)).await;
                        continue;
                    };
                    let packet = &buffer[..len];
                    if is_rtcp(packet) {
                        continue;
                    }
                    let Ok((header, payload)) = cipher.decrypt_packet(packet) else {
                        continue;
                    };
                    let Some(inner) = inner.upgrade() else { return };
                    inner.receiving(|receiving, decrypt| {
                        receiving.packet(&header, payload, Instant::now(), decrypt);
                    });
                }
                _ = tick.tick() => {
                    let Some(inner) = inner.upgrade() else { return };
                    inner.receiving(|receiving, decrypt| receiving.tick(Instant::now(), decrypt));
                }
                _ = keep_alive.tick() => {
                    let _ = udp.send(&ip_discovery_request(ssrc)).await;
                }
                changed = is_receiving.changed() => {
                    if changed.is_err() {
                        return;
                    }
                    if !*is_receiving.borrow() {
                        break;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_voice_url() {
        assert_eq!(
            voice_url("sweetwater-12345.discord.media:2048"),
            "wss://sweetwater-12345.discord.media:2048/?v=8"
        );
        assert_eq!(voice_url("wss://host/"), "wss://host/?v=8");
    }

    #[test]
    fn close_code_policy() {
        assert!(VoiceCloseCode::VoiceServerCrashed.can_resume());
        assert!(!VoiceCloseCode::from_value(4014).can_resume());
        assert!(!VoiceCloseCode::from_value(4017).can_resume());
        assert!(VoiceCloseCode::from_value(1006).can_resume());
    }
}
