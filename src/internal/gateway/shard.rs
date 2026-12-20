//! A single gateway connection (shard).
//!
//! [`Shard::spawn`] starts a background task that connects, identifies or
//! resumes, heartbeats, reconnects when needed and forwards every
//! [`Event`] to a channel. The returned [`ShardHandle`] sends commands.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::Duration;

use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::value::RawValue;
use tokio::net::TcpStream;
use tokio::sync::{Mutex, mpsc};
use tokio::time::{Instant, sleep_until, timeout};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

use super::command::{Command, Identify, IdentifyProperties, Resume, UpdatePresence};
use super::event::Event;
use super::inflater::Inflater;
use super::{CloseCode, Intents, OpCode, random_unit};
use crate::internal::API_VERSION;
use crate::internal::error::{Error, Result};

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;
type WsSink = SplitSink<WsStream, WsMessage>;

// The codes 1000 and 1001 would invalidate the session.
const RESUME_CLOSE_CODE: u16 = 4000;
// Discord allows 120. The rest is kept for heartbeats and for identifying.
const COMMANDS_PER_MINUTE: usize = 115;
const HELLO_TIMEOUT: Duration = Duration::from_secs(20);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_BACKOFF: Duration = Duration::from_secs(60);

/// Controls when shards are allowed to identify. The same queue must be shared by every shard.
///
/// Discord allows one identify command every 5 seconds in each bucket. The bucket of a shard is
/// ``shard_id % max_concurrency``.
#[derive(Debug)]
pub struct IdentifyQueue {
    buckets: Vec<Mutex<Option<Instant>>>,
}

impl IdentifyQueue {
    /// The time between two identify commands in the same bucket.
    pub const INTERVAL: Duration = Duration::from_secs(5);

    /// Creates a queue with the given number of buckets.
    pub fn new(max_concurrency: u32) -> Self {
        Self {
            buckets: (0..max_concurrency.max(1))
                .map(|_| Mutex::new(None))
                .collect(),
        }
    }

    /// Waits until the shard is allowed to identify.
    pub async fn wait(&self, shard_id: u32) {
        let bucket = &self.buckets[shard_id as usize % self.buckets.len()];
        let mut last = bucket.lock().await;
        if let Some(last) = *last {
            sleep_until(last + Self::INTERVAL).await;
        }
        *last = Some(Instant::now());
    }
}

impl Default for IdentifyQueue {
    fn default() -> Self {
        Self::new(1)
    }
}

/// The settings of a shard.
#[derive(Debug, Clone)]
pub struct ShardConfig {
    /// The bot token, with or without the ``Bot`` prefix.
    pub token: String,
    /// The gateway intents to subscribe to.
    pub intents: Intents,
    /// The ID of the shard.
    pub shard_id: u32,
    /// The total number of shards.
    pub shard_count: u32,
    /// The gateway URL to connect to.
    pub gateway_url: String,
    /// Whether to receive compressed gateway messages.
    pub compress: bool,
    /// The number of members above which a guild no longer sends its offline members, between
    /// 50 and 250.
    pub large_threshold: Option<u8>,
    /// The initial presence.
    pub presence: Option<UpdatePresence>,
    /// The properties of the connection.
    pub properties: IdentifyProperties,
    /// The queue that controls when the shard can identify.
    pub identify_queue: Arc<IdentifyQueue>,
}

impl ShardConfig {
    /// Creates a configuration with the default settings.
    pub fn new(token: impl Into<String>, intents: Intents) -> Self {
        Self {
            token: token.into(),
            intents,
            shard_id: 0,
            shard_count: 1,
            gateway_url: super::DEFAULT_GATEWAY_URL.to_owned(),
            compress: true,
            large_threshold: None,
            presence: None,
            properties: IdentifyProperties::default(),
            identify_queue: Arc::new(IdentifyQueue::default()),
        }
    }

    fn raw_token(&self) -> &str {
        let token = self.token.trim();
        token.strip_prefix("Bot ").unwrap_or(token)
    }

    fn url(&self, base: &str) -> String {
        let compress = if self.compress {
            "&compress=zlib-stream"
        } else {
            ""
        };
        format!(
            "{}/?v={API_VERSION}&encoding=json{compress}",
            base.trim_end_matches('/')
        )
    }
}

/// The stages of a shard's connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ShardStage {
    /// The shard is not connected.
    Disconnected = 0,
    /// The shard is connecting to the gateway.
    Connecting = 1,
    /// The shard is starting a new session.
    Identifying = 2,
    /// The shard is resuming its previous session.
    Resuming = 3,
    /// The shard is connected and receives events.
    Connected = 4,
    /// The shard has stopped.
    Closed = 5,
}

#[derive(Debug)]
struct ShardStatus {
    latency_ms: AtomicU64,
    stage: AtomicU8,
}

impl ShardStatus {
    fn set_stage(&self, stage: ShardStage) {
        self.stage.store(stage as u8, Ordering::Relaxed);
    }
}

#[derive(Debug)]
enum ShardMessage {
    Send(Command),
    Reconnect,
    Shutdown,
}

/// A handle that controls a running shard. Clones control the same shard.
#[derive(Debug, Clone)]
pub struct ShardHandle {
    id: u32,
    tx: mpsc::UnboundedSender<ShardMessage>,
    status: Arc<ShardStatus>,
}

impl ShardHandle {
    /// Returns the ID of the shard.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// Sends a command. Commands are kept until the session is ready, and are slowed down to stay
    /// within the rate limit.
    pub fn send(&self, command: Command) -> Result<()> {
        command.to_json()?; // fail early on oversized payloads
        self.tx
            .send(ShardMessage::Send(command))
            .map_err(|_| Error::Closed)
    }

    /// Returns the time between the last heartbeat and its acknowledgement.
    pub fn latency(&self) -> Option<Duration> {
        match self.status.latency_ms.load(Ordering::Relaxed) {
            u64::MAX => None,
            ms => Some(Duration::from_millis(ms)),
        }
    }

    /// Returns the stage of the connection.
    pub fn stage(&self) -> ShardStage {
        match self.status.stage.load(Ordering::Relaxed) {
            1 => ShardStage::Connecting,
            2 => ShardStage::Identifying,
            3 => ShardStage::Resuming,
            4 => ShardStage::Connected,
            5 => ShardStage::Closed,
            _ => ShardStage::Disconnected,
        }
    }

    /// Closes the connection and resumes the session.
    pub fn reconnect(&self) {
        let _ = self.tx.send(ShardMessage::Reconnect);
    }

    /// Closes the connection and stops the shard.
    pub fn shutdown(&self) {
        let _ = self.tx.send(ShardMessage::Shutdown);
    }

    /// Whether the shard has stopped.
    pub fn is_closed(&self) -> bool {
        self.tx.is_closed()
    }
}

/// A client connection to one Discord gateway shard.
pub struct Shard;

impl Shard {
    /// Starts a shard in the background. Events are sent to ``events`` along with the ID of the
    /// shard.
    pub fn spawn(config: ShardConfig, events: mpsc::UnboundedSender<(u32, Event)>) -> ShardHandle {
        let (tx, rx) = mpsc::unbounded_channel();
        let status = Arc::new(ShardStatus {
            latency_ms: AtomicU64::new(u64::MAX),
            stage: AtomicU8::new(ShardStage::Disconnected as u8),
        });
        let handle = ShardHandle {
            id: config.shard_id,
            tx,
            status: status.clone(),
        };
        tokio::spawn(run(config, rx, events, status));
        handle
    }
}

#[derive(Debug)]
struct Session {
    id: String,
    resume_url: String,
}

enum End {
    Shutdown,
    Fatal {
        code: u16,
        reason: String,
    },
    Reconnect {
        code: Option<u16>,
        reason: String,
        resume: bool,
        delay: Duration,
    },
}

impl End {
    fn reconnect(reason: impl Into<String>, resume: bool) -> Self {
        Self::Reconnect {
            code: None,
            reason: reason.into(),
            resume,
            delay: Duration::ZERO,
        }
    }
}

async fn run(
    config: ShardConfig,
    mut rx: mpsc::UnboundedReceiver<ShardMessage>,
    events: mpsc::UnboundedSender<(u32, Event)>,
    status: Arc<ShardStatus>,
) {
    let id = config.shard_id;
    let mut session: Option<Session> = None;
    let mut seq: Option<u64> = None;
    let mut pending: VecDeque<Command> = VecDeque::new();
    let mut backoff = Duration::from_secs(1);

    loop {
        let resuming = session.is_some() && seq.is_some();
        if !resuming {
            session = None;
            seq = None;
            config.identify_queue.wait(id).await;
        }
        let url = match &session {
            Some(session) if resuming => config.url(&session.resume_url),
            _ => config.url(&config.gateway_url),
        };

        status.set_stage(ShardStage::Connecting);
        let ws = match timeout(CONNECT_TIMEOUT, connect_async(url.as_str())).await {
            Ok(Ok((ws, _))) => ws,
            Ok(Err(error)) => {
                let reason = format!("connect failed: {error}");
                if !wait_reconnect(&mut rx, &mut pending, &events, id, None, reason, backoff).await
                {
                    break;
                }
                backoff = (backoff * 2).min(MAX_BACKOFF);
                continue;
            }
            Err(_) => {
                let reason = "connect timed out".to_owned();
                if !wait_reconnect(&mut rx, &mut pending, &events, id, None, reason, backoff).await
                {
                    break;
                }
                backoff = (backoff * 2).min(MAX_BACKOFF);
                continue;
            }
        };
        backoff = Duration::from_secs(1);

        let (sink, stream) = ws.split();
        let mut conn = Connection {
            config: &config,
            session: &mut session,
            seq: &mut seq,
            events: &events,
            status: &status,
            sink,
            heartbeat: None,
            ready: false,
            sent: VecDeque::new(),
        };
        let end = conn.run(stream, &mut rx, &mut pending).await;
        status.latency_ms.store(u64::MAX, Ordering::Relaxed);
        status.set_stage(ShardStage::Disconnected);

        match end {
            End::Shutdown => break,
            End::Fatal { code, reason } => {
                let _ = events.send((
                    id,
                    Event::Disconnected {
                        code: Some(code),
                        reason,
                        reconnecting: false,
                    },
                ));
                break;
            }
            End::Reconnect {
                code,
                reason,
                resume,
                delay,
            } => {
                if !resume {
                    session = None;
                    seq = None;
                }
                if !wait_reconnect(&mut rx, &mut pending, &events, id, code, reason, delay).await {
                    break;
                }
            }
        }
    }
    status.set_stage(ShardStage::Closed);
}

async fn wait_reconnect(
    rx: &mut mpsc::UnboundedReceiver<ShardMessage>,
    pending: &mut VecDeque<Command>,
    events: &mpsc::UnboundedSender<(u32, Event)>,
    id: u32,
    code: Option<u16>,
    reason: String,
    delay: Duration,
) -> bool {
    if events
        .send((
            id,
            Event::Disconnected {
                code,
                reason,
                reconnecting: true,
            },
        ))
        .is_err()
    {
        return false;
    }
    let deadline = Instant::now() + delay;
    loop {
        tokio::select! {
            _ = sleep_until(deadline) => return true,
            message = rx.recv() => match message {
                None | Some(ShardMessage::Shutdown) => return false,
                Some(ShardMessage::Send(command)) => pending.push_back(command),
                Some(ShardMessage::Reconnect) => return true,
            },
        }
    }
}

struct Heartbeat {
    interval: Duration,
    next: Instant,
    awaiting_ack: bool,
    sent_at: Instant,
}

#[derive(Deserialize)]
struct RawPayload<'a> {
    op: u8,
    #[serde(borrow)]
    d: Option<&'a RawValue>,
    s: Option<u64>,
    t: Option<String>,
}

#[derive(Deserialize)]
struct Hello {
    heartbeat_interval: u64,
}

struct Connection<'a> {
    config: &'a ShardConfig,
    session: &'a mut Option<Session>,
    seq: &'a mut Option<u64>,
    events: &'a mpsc::UnboundedSender<(u32, Event)>,
    status: &'a ShardStatus,
    sink: WsSink,
    heartbeat: Option<Heartbeat>,
    ready: bool,
    sent: VecDeque<Instant>,
}

impl Connection<'_> {
    async fn run(
        &mut self,
        mut stream: futures_util::stream::SplitStream<WsStream>,
        rx: &mut mpsc::UnboundedReceiver<ShardMessage>,
        pending: &mut VecDeque<Command>,
    ) -> End {
        let mut inflater = self.config.compress.then(Inflater::new);
        let hello_deadline = Instant::now() + HELLO_TIMEOUT;

        loop {
            while self.ready && self.has_capacity() {
                let Some(command) = pending.pop_front() else {
                    break;
                };
                if let Err(end) = self.send_command(&command).await {
                    return end;
                }
            }

            let heartbeat_at = self.heartbeat.as_ref().map_or(hello_deadline, |h| h.next);
            let limited = self.ready && !self.has_capacity();
            let refill_at = self
                .sent
                .front()
                .map_or_else(Instant::now, |t| *t + Duration::from_secs(60));

            tokio::select! {
                _ = sleep_until(heartbeat_at) => {
                    if let Err(end) = self.on_heartbeat_timer().await {
                        return end;
                    }
                }
                _ = sleep_until(refill_at), if limited => {}
                message = rx.recv(), if !limited => match message {
                    None | Some(ShardMessage::Shutdown) => {
                        self.close(1000).await;
                        return End::Shutdown;
                    }
                    Some(ShardMessage::Reconnect) => {
                        self.close(RESUME_CLOSE_CODE).await;
                        return End::reconnect("reconnect requested", true);
                    }
                    Some(ShardMessage::Send(command)) => {
                        if self.ready && pending.is_empty() {
                            if let Err(end) = self.send_command(&command).await {
                                return end;
                            }
                        } else {
                            pending.push_back(command);
                        }
                    }
                },
                frame = stream.next() => {
                    let result = match frame {
                        None => Err(End::reconnect("connection closed", true)),
                        Some(Err(error)) => Err(End::reconnect(format!("websocket error: {error}"), true)),
                        Some(Ok(WsMessage::Text(text))) => self.handle(text.as_str()).await,
                        Some(Ok(WsMessage::Binary(bytes))) => match inflater.as_mut() {
                            Some(inflater) => match inflater.push(&bytes) {
                                Ok(Some(data)) => match std::str::from_utf8(data) {
                                    Ok(text) => self.handle(text).await,
                                    Err(_) => Ok(()),
                                },
                                Ok(None) => Ok(()),
                                Err(error) => {
                                    self.close(RESUME_CLOSE_CODE).await;
                                    Err(End::reconnect(format!("zlib error: {error}"), false))
                                }
                            },
                            None => match std::str::from_utf8(&bytes) {
                                Ok(text) => self.handle(text).await,
                                Err(_) => Ok(()),
                            },
                        },
                        Some(Ok(WsMessage::Close(frame))) => Err(close_end(frame)),
                        Some(Ok(_)) => Ok(()),
                    };
                    if let Err(end) = result {
                        return end;
                    }
                }
            }
        }
    }

    fn has_capacity(&mut self) -> bool {
        let now = Instant::now();
        while self
            .sent
            .front()
            .is_some_and(|t| now.duration_since(*t) >= Duration::from_secs(60))
        {
            self.sent.pop_front();
        }
        self.sent.len() < COMMANDS_PER_MINUTE
    }

    async fn send_raw(&mut self, json: String) -> std::result::Result<(), End> {
        self.sink
            .send(WsMessage::text(json))
            .await
            .map_err(|error| End::reconnect(format!("send failed: {error}"), true))
    }

    async fn send_command(&mut self, command: &Command) -> std::result::Result<(), End> {
        let Ok(json) = command.to_json() else {
            return Ok(());
        };
        self.sent.push_back(Instant::now());
        self.send_raw(json).await
    }

    async fn send_heartbeat(&mut self) -> std::result::Result<(), End> {
        let json = Command::Heartbeat(*self.seq).to_json().unwrap_or_default();
        self.send_raw(json).await
    }

    async fn on_heartbeat_timer(&mut self) -> std::result::Result<(), End> {
        let Some(heartbeat) = self.heartbeat.as_mut() else {
            return Err(End::reconnect("no Hello received", true));
        };
        if heartbeat.awaiting_ack {
            self.close(RESUME_CLOSE_CODE).await;
            return Err(End::reconnect(
                "no heartbeat ACK (zombied connection)",
                true,
            ));
        }
        let now = Instant::now();
        heartbeat.awaiting_ack = true;
        heartbeat.sent_at = now;
        heartbeat.next = now + heartbeat.interval;
        self.send_heartbeat().await
    }

    async fn close(&mut self, code: u16) {
        let frame = CloseFrame {
            code: code.into(),
            reason: "".into(),
        };
        let _ = self.sink.send(WsMessage::Close(Some(frame))).await;
        let _ = self.sink.close().await;
    }

    fn emit(&self, event: Event) -> std::result::Result<(), End> {
        self.events
            .send((self.config.shard_id, event))
            .map_err(|_| End::Shutdown)
    }

    async fn handle(&mut self, text: &str) -> std::result::Result<(), End> {
        let Ok(payload) = serde_json::from_str::<RawPayload<'_>>(text) else {
            return Ok(());
        };
        let data = payload.d.map_or("null", RawValue::get);

        match OpCode::from_value(payload.op) {
            OpCode::Dispatch => {
                if let Some(s) = payload.s {
                    *self.seq = Some(s);
                }
                let name = payload.t.unwrap_or_default();
                let event = Event::from_dispatch(&name, data);
                match &event {
                    Event::Ready(ready) => {
                        *self.session = Some(Session {
                            id: ready.session_id.clone(),
                            resume_url: ready.resume_gateway_url.clone(),
                        });
                        self.ready = true;
                        self.status.set_stage(ShardStage::Connected);
                    }
                    Event::Resumed => {
                        self.ready = true;
                        self.status.set_stage(ShardStage::Connected);
                    }
                    _ => {}
                }
                self.emit(event)?;
            }
            OpCode::Heartbeat => self.send_heartbeat().await?,
            OpCode::HeartbeatAck => {
                if let Some(heartbeat) = self.heartbeat.as_mut() {
                    heartbeat.awaiting_ack = false;
                    let latency = heartbeat.sent_at.elapsed().as_millis() as u64;
                    self.status.latency_ms.store(latency, Ordering::Relaxed);
                }
            }
            OpCode::Reconnect => {
                self.close(RESUME_CLOSE_CODE).await;
                return Err(End::reconnect("Discord requested a reconnect", true));
            }
            OpCode::InvalidSession => {
                let resumable = serde_json::from_str::<bool>(data).unwrap_or(false);
                self.close(RESUME_CLOSE_CODE).await;
                let delay = Duration::from_millis(1000 + (random_unit() * 4000.0) as u64);
                return Err(End::Reconnect {
                    code: None,
                    reason: "invalid session".into(),
                    resume: resumable,
                    delay,
                });
            }
            OpCode::Hello => {
                let Ok(hello) = serde_json::from_str::<Hello>(data) else {
                    return Err(End::reconnect("malformed Hello", true));
                };
                let interval = Duration::from_millis(hello.heartbeat_interval);
                let now = Instant::now();
                self.heartbeat = Some(Heartbeat {
                    interval,
                    next: now + interval.mul_f64(random_unit()),
                    awaiting_ack: false,
                    sent_at: now,
                });
                self.start_session().await?;
            }
            _ => {}
        }
        Ok(())
    }

    async fn start_session(&mut self) -> std::result::Result<(), End> {
        let token = self.config.raw_token().to_owned();
        let command = match (self.session.as_ref(), *self.seq) {
            (Some(session), Some(seq)) => {
                self.status.set_stage(ShardStage::Resuming);
                Command::Resume(Resume {
                    token,
                    session_id: session.id.clone(),
                    seq,
                })
            }
            _ => {
                self.status.set_stage(ShardStage::Identifying);
                Command::Identify(Box::new(Identify {
                    token,
                    properties: self.config.properties.clone(),
                    compress: None,
                    large_threshold: self.config.large_threshold,
                    shard: Some([self.config.shard_id, self.config.shard_count]),
                    presence: self.config.presence.clone(),
                    intents: self.config.intents,
                    capabilities: None,
                }))
            }
        };
        let json = command.to_json().map_err(|error| End::Fatal {
            code: 4002,
            reason: format!("cannot encode identify: {error}"),
        })?;
        self.send_raw(json).await
    }
}

fn close_end(frame: Option<CloseFrame>) -> End {
    let Some(frame) = frame else {
        return End::reconnect("closed without a code", true);
    };
    let code = u16::from(frame.code);
    let close = CloseCode::from_value(code);
    let reason = if frame.reason.is_empty() {
        close.description().to_owned()
    } else {
        frame.reason.to_string()
    };
    if !close.can_reconnect() {
        return End::Fatal { code, reason };
    }
    End::Reconnect {
        code: Some(code),
        reason,
        resume: !close.invalidates_session(),
        delay: Duration::from_millis(500),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        let mut config = ShardConfig::new("Bot abc", Intents::GUILDS);
        assert_eq!(config.raw_token(), "abc");
        assert_eq!(
            config.url("wss://gateway.discord.gg/"),
            "wss://gateway.discord.gg/?v=10&encoding=json&compress=zlib-stream"
        );
        config.compress = false;
        assert_eq!(config.url("wss://x"), "wss://x/?v=10&encoding=json");
    }

    #[test]
    fn close_codes() {
        let frame = |code: u16| {
            Some(CloseFrame {
                code: code.into(),
                reason: "".into(),
            })
        };
        assert!(matches!(
            close_end(frame(4004)),
            End::Fatal { code: 4004, .. }
        ));
        assert!(matches!(close_end(frame(4014)), End::Fatal { .. }));
        assert!(matches!(
            close_end(frame(4009)),
            End::Reconnect { resume: false, .. }
        ));
        assert!(matches!(
            close_end(frame(4000)),
            End::Reconnect { resume: true, .. }
        ));
        assert!(matches!(
            close_end(frame(1001)),
            End::Reconnect { resume: true, .. }
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn identify_queue_spacing() {
        let queue = IdentifyQueue::new(2);
        let start = Instant::now();
        queue.wait(0).await;
        queue.wait(1).await; // other bucket: no wait
        assert!(start.elapsed() < Duration::from_secs(1));
        queue.wait(2).await; // bucket 0 again
        assert!(start.elapsed() >= IdentifyQueue::INTERVAL);
    }
}
