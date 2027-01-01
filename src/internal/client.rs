//! [`DiscordClient`]: the entry point tying the enabled layers together.
//!
//! ```no_run
//! # async fn demo() -> rcrd::internal::Result<()> {
//! use rcrd::internal::DiscordClient;
//! use rcrd::internal::gateway::{Event, Intents};
//!
//! let client = DiscordClient::builder("TOKEN")
//!     .intents(Intents::non_privileged() | Intents::MESSAGE_CONTENT)
//!     .build();
//! let mut events = client.start().await?;
//! while let Some(event) = events.next_event().await {
//!     if let Event::MessageCreate(message) = event {
//!         // Objects from events carry the client: act on them directly.
//!         if message.content == "!ping" {
//!             message.reply("pong").mention_author(false).await?;
//!         }
//!         if message.content == "!kickme" {
//!             if let Some(member) = &message.member {
//!                 member.kick().reason("asked for it").await?;
//!             }
//!         }
//!     }
//! }
//! # Ok(()) }
//! ```

use std::sync::Arc;

#[cfg(feature = "http")]
use crate::internal::http::Http;

#[cfg(feature = "gateway")]
use gateway_support::*;

/// Builder for [`DiscordClient`].
pub struct ClientBuilder {
    token: String,
    #[cfg(feature = "http")]
    http: Option<Http>,
    #[cfg(feature = "http")]
    rate_limiter: Option<Arc<dyn crate::internal::http::RateLimiter>>,
    #[cfg(feature = "gateway")]
    intents: crate::internal::gateway::Intents,
    #[cfg(feature = "gateway")]
    shard_count: Option<u32>,
    #[cfg(feature = "gateway")]
    compress: bool,
    #[cfg(feature = "gateway")]
    large_threshold: Option<u8>,
    #[cfg(feature = "gateway")]
    presence: Option<crate::internal::gateway::UpdatePresence>,
    #[cfg(feature = "gateway")]
    cache: Option<Arc<dyn crate::internal::cache::Cache>>,
}

impl std::fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClientBuilder").finish_non_exhaustive()
    }
}

impl ClientBuilder {
    /// Sets the cache. The default is [`InMemoryCache`](crate::internal::cache::InMemoryCache), and
    /// [`NoCache`](crate::internal::cache::NoCache) disables caching.
    #[cfg(feature = "gateway")]
    pub fn cache(mut self, cache: impl crate::internal::cache::Cache) -> Self {
        self.cache = Some(Arc::new(cache));
        self
    }

    /// Sets a cache that is shared with other code.
    #[cfg(feature = "gateway")]
    pub fn cache_arc(mut self, cache: Arc<dyn crate::internal::cache::Cache>) -> Self {
        self.cache = Some(cache);
        self
    }

    /// Sets an HTTP client that was configured separately.
    #[cfg(feature = "http")]
    pub fn http(mut self, http: Http) -> Self {
        self.http = Some(http);
        self
    }

    /// Sets the rate limiter. The default is
    /// [`InMemoryRateLimiter`](crate::internal::http::InMemoryRateLimiter), and
    /// [`NoRateLimiter`](crate::internal::http::NoRateLimiter) sends requests without waiting. This
    /// is ignored if an HTTP client is set.
    #[cfg(feature = "http")]
    pub fn rate_limiter(mut self, limiter: Arc<dyn crate::internal::http::RateLimiter>) -> Self {
        self.rate_limiter = Some(limiter);
        self
    }

    /// Sets the gateway intents. The default is every intent that is not privileged.
    #[cfg(feature = "gateway")]
    pub fn intents(mut self, intents: crate::internal::gateway::Intents) -> Self {
        self.intents = intents;
        self
    }

    /// Sets the number of shards. The default is the number recommended by Discord, or 1 without
    /// the ``http`` feature.
    #[cfg(feature = "gateway")]
    pub fn shard_count(mut self, shards: u32) -> Self {
        self.shard_count = Some(shards.max(1));
        self
    }

    /// Sets whether to receive compressed gateway messages. This is enabled by default.
    #[cfg(feature = "gateway")]
    pub fn compress(mut self, compress: bool) -> Self {
        self.compress = compress;
        self
    }

    /// Sets the number of members above which a guild no longer sends its offline members, between
    /// 50 and 250.
    #[cfg(feature = "gateway")]
    pub fn large_threshold(mut self, threshold: u8) -> Self {
        self.large_threshold = Some(threshold);
        self
    }

    /// Sets the initial presence.
    #[cfg(feature = "gateway")]
    pub fn presence(mut self, presence: crate::internal::gateway::UpdatePresence) -> Self {
        self.presence = Some(presence);
        self
    }

    /// Creates the client.
    pub fn build(self) -> DiscordClient {
        #[cfg(feature = "gateway")]
        let gateway = self.gateway_state();
        #[cfg(feature = "http")]
        let http = self.http.unwrap_or_else(|| {
            Http::builder()
                .token(self.token.clone())
                .maybe_rate_limiter(self.rate_limiter)
                .build()
        });
        #[cfg(all(feature = "http", feature = "gateway"))]
        let inner = Arc::new_cyclic(|client| ClientInner {
            http: http.with_gateway(client.clone()),
            user: Default::default(),
            gateway,
            #[cfg(feature = "voice")]
            voice: Default::default(),
            token: self.token,
        });
        #[cfg(not(all(feature = "http", feature = "gateway")))]
        let inner = Arc::new(ClientInner {
            #[cfg(feature = "http")]
            http,
            #[cfg(feature = "http")]
            user: Default::default(),
            #[cfg(feature = "gateway")]
            gateway,
            #[cfg(feature = "voice")]
            voice: Default::default(),
            token: self.token,
        });
        DiscordClient { inner }
    }

    #[cfg(feature = "gateway")]
    fn gateway_state(&self) -> GatewayState {
        GatewayState {
            intents: self.intents,
            shard_count: self.shard_count,
            compress: self.compress,
            large_threshold: self.large_threshold,
            presence: self.presence.clone(),
            shards: Default::default(),
            user_id: Default::default(),
            cache: self
                .cache
                .clone()
                .unwrap_or_else(|| Arc::new(crate::internal::cache::InMemoryCache::default())),
        }
    }
}

pub(crate) struct ClientInner {
    #[cfg_attr(not(feature = "gateway"), allow(dead_code))]
    token: String,
    #[cfg(feature = "http")]
    http: Http,
    #[cfg(feature = "http")]
    user: std::sync::RwLock<Option<crate::internal::models::User>>,
    #[cfg(feature = "gateway")]
    gateway: GatewayState,
    #[cfg(feature = "voice")]
    voice: VoiceRegistry,
}

/// A client that connects to Discord. Clones share the same connection.
#[derive(Clone)]
pub struct DiscordClient {
    #[cfg_attr(not(any(feature = "http", feature = "gateway")), allow(dead_code))]
    pub(crate) inner: Arc<ClientInner>,
}

impl std::fmt::Debug for DiscordClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiscordClient").finish_non_exhaustive()
    }
}

impl DiscordClient {
    /// Creates a builder for a client with the given token.
    pub fn builder(token: impl Into<String>) -> ClientBuilder {
        ClientBuilder {
            token: token.into(),
            #[cfg(feature = "http")]
            http: None,
            #[cfg(feature = "http")]
            rate_limiter: None,
            #[cfg(feature = "gateway")]
            intents: crate::internal::gateway::Intents::non_privileged(),
            #[cfg(feature = "gateway")]
            shard_count: None,
            #[cfg(feature = "gateway")]
            compress: true,
            #[cfg(feature = "gateway")]
            large_threshold: None,
            #[cfg(feature = "gateway")]
            presence: None,
            #[cfg(feature = "gateway")]
            cache: None,
        }
    }

    /// Creates a client with the default settings.
    pub fn new(token: impl Into<String>) -> Self {
        Self::builder(token).build()
    }

    /// Returns the HTTP client.
    #[cfg(feature = "http")]
    pub fn http(&self) -> &Http {
        &self.inner.http
    }

    /// Logs in without connecting to the gateway, and returns the current user.
    #[cfg(feature = "http")]
    pub async fn login(&self) -> crate::internal::Result<crate::internal::models::User> {
        let user = self.http().get_current_user().await?;
        let mut current = self.inner.user.write().unwrap_or_else(|e| e.into_inner());
        // A READY received during the HTTP request supplies the newer snapshot.
        #[cfg(feature = "gateway")]
        if self.is_ready() {
            return Ok(current.clone().unwrap_or(user));
        }
        *current = Some(user.clone());
        Ok(user)
    }

    /// Returns the current user. This is ``None`` until the client has logged in.
    #[cfg(feature = "http")]
    pub fn user(&self) -> Option<crate::internal::models::User> {
        self.inner
            .user
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Creates a reference to a guild that only holds its ID. This does not make a request.
    #[cfg(feature = "http")]
    pub fn guild(
        &self,
        id: crate::internal::models::Snowflake,
    ) -> crate::internal::models::GuildRef {
        crate::internal::models::GuildRef::new(id).with_client(self.http())
    }
}

#[cfg(feature = "gateway")]
mod gateway_support {
    use std::sync::{OnceLock, RwLock};

    use tokio::sync::mpsc;

    use crate::internal::gateway::{Event, Intents, ShardHandle, UpdatePresence};
    use crate::internal::models::Snowflake;

    pub(super) struct GatewayState {
        pub intents: Intents,
        pub shard_count: Option<u32>,
        pub compress: bool,
        pub large_threshold: Option<u8>,
        pub presence: Option<UpdatePresence>,
        pub shards: RwLock<Vec<ShardHandle>>,
        pub user_id: OnceLock<Snowflake>,
        pub cache: std::sync::Arc<dyn crate::internal::cache::Cache>,
    }

    /// The stream of events received by every shard.
    #[derive(Debug)]
    pub struct EventStream(pub(super) mpsc::UnboundedReceiver<(u32, Event)>);

    impl EventStream {
        /// Waits for the next event and the ID of its shard. Returns ``None`` once every shard has
        /// stopped.
        pub async fn recv(&mut self) -> Option<(u32, Event)> {
            self.0.recv().await
        }

        /// Waits for the next event. Returns ``None`` once every shard has stopped.
        pub async fn next_event(&mut self) -> Option<Event> {
            self.0.recv().await.map(|(_, event)| event)
        }
    }

    #[cfg(feature = "voice")]
    pub(super) use voice_support::*;

    #[cfg(feature = "voice")]
    mod voice_support {
        use std::collections::HashMap;
        use std::sync::atomic::AtomicU64;
        use std::sync::{Arc, Mutex, MutexGuard};

        use tokio::sync::oneshot;

        use crate::internal::gateway::VoiceServerUpdate;
        use crate::internal::models::{Snowflake, VoiceState};
        use crate::internal::voice::{VoiceBackend, VoiceConnectionInfo};

        pub(in crate::internal::client) struct PendingVoice {
            /// The attempt to join that this belongs to.
            pub id: u64,
            pub session_id: Option<String>,
            pub server: Option<(String, String)>,
            pub done: Option<oneshot::Sender<(String, String, String)>>,
        }

        impl PendingVoice {
            /// Completes the pending connection once both events have arrived. Returns whether it
            /// was completed.
            pub fn try_complete(&mut self) -> bool {
                if let (Some(session_id), Some((token, endpoint))) =
                    (&self.session_id, &self.server)
                {
                    if let Some(done) = self.done.take() {
                        let _ = done.send((session_id.clone(), token.clone(), endpoint.clone()));
                    }
                    return true;
                }
                false
            }
        }

        pub(in crate::internal::client) struct ActiveVoice {
            /// The attempt to join that this belongs to.
            pub id: u64,
            pub info: VoiceConnectionInfo,
            /// This is not set while the backend is connecting.
            pub backend: Option<Arc<dyn VoiceBackend>>,
            /// What was received while the backend is connecting.
            pub missed: Vec<(VoiceUpdate, VoiceConnectionInfo)>,
        }

        pub(in crate::internal::client) enum VoiceUpdate {
            State(Box<VoiceState>),
            Server(VoiceServerUpdate),
        }

        impl VoiceUpdate {
            pub fn send(&self, backend: &dyn VoiceBackend, info: &VoiceConnectionInfo) {
                match self {
                    Self::State(state) => backend.state_updated(state, info),
                    Self::Server(update) => backend.server_updated(update, info),
                }
            }
        }

        impl ActiveVoice {
            pub fn update(&mut self, update: VoiceUpdate) {
                match &self.backend {
                    Some(backend) => update.send(&**backend, &self.info),
                    None => self.missed.push((update, self.info.clone())),
                }
            }
        }

        #[derive(Default)]
        pub(in crate::internal::client) struct VoiceRegistry {
            pub next_id: AtomicU64,
            pending: Mutex<HashMap<Snowflake, PendingVoice>>,
            connections: Mutex<HashMap<Snowflake, ActiveVoice>>,
        }

        // Backends must be dropped after unlocking, because that can run code of the user.
        impl VoiceRegistry {
            pub fn pending(&self) -> MutexGuard<'_, HashMap<Snowflake, PendingVoice>> {
                self.pending.lock().unwrap_or_else(|e| e.into_inner())
            }

            pub fn connections(&self) -> MutexGuard<'_, HashMap<Snowflake, ActiveVoice>> {
                self.connections.lock().unwrap_or_else(|e| e.into_inner())
            }
        }
    }
}

#[cfg(feature = "gateway")]
pub use gateway_support::EventStream;

#[cfg(feature = "gateway")]
impl DiscordClient {
    /// Connects all shards and returns the event stream.
    ///
    /// With the `http` feature the gateway URL, recommended shard count and
    /// identify concurrency come from Get Gateway Bot.
    pub async fn start(&self) -> crate::internal::Result<EventStream> {
        self.start_with_dispatch(|dispatch| {
            tokio::spawn(dispatch);
        })
        .await
    }

    pub(crate) async fn start_with_dispatch(
        &self,
        spawn: impl FnOnce(futures_util::future::BoxFuture<'static, ()>) + Send,
    ) -> crate::internal::Result<EventStream> {
        use tokio::sync::mpsc;

        use crate::internal::gateway::{DEFAULT_GATEWAY_URL, IdentifyQueue, Shard, ShardConfig};

        let state = &self.inner.gateway;
        if !state
            .shards
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
        {
            return Err(crate::internal::Error::Other(
                "client already started".into(),
            ));
        }

        #[allow(unused_mut)]
        let (mut url, mut shard_count, mut max_concurrency) = (
            DEFAULT_GATEWAY_URL.to_owned(),
            state.shard_count.unwrap_or(1),
            1,
        );
        #[cfg(feature = "http")]
        if self.inner.http.has_token() {
            let info = self.inner.http.get_gateway_bot().await?;
            url = info.url;
            shard_count = state.shard_count.unwrap_or(info.shards.max(1));
            max_concurrency = info.session_start_limit.max_concurrency;
            if info.session_start_limit.remaining < shard_count {
                return Err(crate::internal::Error::Other(format!(
                    "identify limit reached ({} left, resets in {} ms)",
                    info.session_start_limit.remaining, info.session_start_limit.reset_after
                )));
            }
        }

        let queue = std::sync::Arc::new(IdentifyQueue::new(max_concurrency));
        let (raw_tx, raw_rx) = mpsc::unbounded_channel();
        let (user_tx, user_rx) = mpsc::unbounded_channel();

        let mut shards = state.shards.write().unwrap_or_else(|e| e.into_inner());
        for shard_id in 0..shard_count {
            let mut config = ShardConfig::new(self.inner.token.clone(), state.intents);
            config.shard_id = shard_id;
            config.shard_count = shard_count;
            config.gateway_url = url.clone();
            config.compress = state.compress;
            config.large_threshold = state.large_threshold;
            config.presence = state.presence.clone();
            config.identify_queue = queue.clone();
            shards.push(Shard::spawn(config, raw_tx.clone()));
        }
        drop(shards);

        spawn(Box::pin(dispatch(
            std::sync::Arc::downgrade(&self.inner),
            raw_rx,
            user_tx,
        )));
        Ok(EventStream(user_rx))
    }

    /// Returns the handles of the running shards.
    pub fn shards(&self) -> Vec<crate::internal::gateway::ShardHandle> {
        self.inner
            .gateway
            .shards
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Returns the handle of a shard, if it is running.
    pub fn shard(&self, shard_id: u32) -> Option<crate::internal::gateway::ShardHandle> {
        self.inner
            .gateway
            .shards
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(shard_id as usize)
            .cloned()
    }

    /// Returns the handle of the shard that receives the events of a guild.
    pub fn shard_for_guild(
        &self,
        guild_id: Snowflake,
    ) -> Option<crate::internal::gateway::ShardHandle> {
        let shards = self
            .inner
            .gateway
            .shards
            .read()
            .unwrap_or_else(|e| e.into_inner());
        let id = crate::internal::gateway::shard_for_guild(guild_id, shards.len() as u32);
        shards.get(id as usize).cloned()
    }

    /// Returns the cache.
    pub fn cache(&self) -> &dyn crate::internal::cache::Cache {
        &*self.inner.gateway.cache
    }

    #[cfg(feature = "http")]
    pub(crate) fn cache_arc(&self) -> Arc<dyn crate::internal::cache::Cache> {
        self.inner.gateway.cache.clone()
    }

    /// Returns the ID of the current user. This is ``None`` until the client has logged in.
    pub fn current_user_id(&self) -> Option<Snowflake> {
        #[cfg(feature = "http")]
        if let Some(user) = self
            .inner
            .user
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            return Some(user.id);
        }
        self.inner.gateway.user_id.get().copied()
    }

    /// Whether the connection is ready.
    pub fn is_ready(&self) -> bool {
        self.inner.gateway.user_id.get().is_some()
    }

    /// Changes the presence on every shard.
    pub fn update_presence(
        &self,
        presence: crate::internal::gateway::UpdatePresence,
    ) -> crate::internal::Result<()> {
        use crate::internal::gateway::Command;
        for shard in self.shards() {
            shard.send(Command::UpdatePresence(presence.clone()))?;
        }
        Ok(())
    }

    /// Requests members of a guild. They are received as guild members chunk events.
    pub fn request_guild_members(
        &self,
        request: crate::internal::gateway::RequestGuildMembers,
    ) -> crate::internal::Result<()> {
        use crate::internal::gateway::Command;
        let shard = self
            .shard_for_guild(request.guild_id)
            .ok_or(crate::internal::Error::Closed)?;
        shard.send(Command::RequestGuildMembers(request))
    }

    /// Sends a voice state update. This can join, move or leave a voice channel without a voice
    /// connection, or change whether the client is muted or deafened.
    pub fn update_voice_state(
        &self,
        update: crate::internal::gateway::UpdateVoiceState,
    ) -> crate::internal::Result<()> {
        use crate::internal::gateway::Command;
        let shard = self
            .shard_for_guild(update.guild_id)
            .ok_or(crate::internal::Error::Closed)?;
        shard.send(Command::UpdateVoiceState(update))
    }

    /// Closes every shard and voice connection.
    pub fn shutdown(&self) {
        #[cfg(feature = "voice")]
        {
            let connections = std::mem::take(&mut *self.inner.voice.connections());
            for backend in connections
                .into_values()
                .filter_map(|active| active.backend)
            {
                // It is closed without waiting for it.
                drop(backend.disconnect());
            }
        }
        for shard in self
            .inner
            .gateway
            .shards
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
        {
            shard.shutdown();
        }
    }
}

#[cfg(feature = "gateway")]
use crate::internal::models::Snowflake;

#[cfg(feature = "gateway")]
async fn dispatch(
    inner: std::sync::Weak<ClientInner>,
    mut raw: tokio::sync::mpsc::UnboundedReceiver<(u32, crate::internal::gateway::Event)>,
    user: tokio::sync::mpsc::UnboundedSender<(u32, crate::internal::gateway::Event)>,
) {
    use crate::internal::gateway::Event;

    #[cfg_attr(not(feature = "http"), allow(unused_mut))]
    while let Some((shard_id, mut event)) = raw.recv().await {
        let Some(inner) = inner.upgrade() else { return };
        // Objects in events can make requests themselves (`message.reply(..)`).
        #[cfg(feature = "http")]
        crate::internal::models::Attach::attach(&mut event, &inner.http);
        inner.gateway.cache.update(&event).await;
        match &event {
            Event::Ready(ready) => {
                #[cfg(feature = "http")]
                {
                    let mut user = inner.user.write().unwrap_or_else(|e| e.into_inner());
                    *user = Some(ready.user.clone());
                    inner.http.set_application_id(ready.application.id);
                    let _ = inner.gateway.user_id.set(ready.user.id);
                }
                #[cfg(not(feature = "http"))]
                let _ = inner.gateway.user_id.set(ready.user.id);
            }
            #[cfg(feature = "http")]
            Event::UserUpdate(user) => {
                *inner.user.write().unwrap_or_else(|e| e.into_inner()) = Some((**user).clone());
            }
            #[cfg(feature = "voice")]
            Event::VoiceStateUpdate(state) => {
                if Some(state.user_id) == inner.gateway.user_id.get().copied()
                    && let Some(guild_id) = state.guild_id
                {
                    on_own_voice_state(&inner, guild_id, state);
                }
            }
            #[cfg(feature = "voice")]
            Event::VoiceServerUpdate(update) => on_voice_server(&inner, update),
            _ => {}
        }
        drop(inner);
        // A dropped EventStream is fine: the client keeps handling voice.
        let _ = user.send((shard_id, event));
    }
}

#[cfg(feature = "voice")]
fn on_own_voice_state(
    inner: &ClientInner,
    guild_id: Snowflake,
    state: &crate::internal::models::VoiceState,
) {
    let mut pending = inner.voice.pending();
    if let Some(join) = pending.get_mut(&guild_id) {
        join.session_id = Some(state.session_id.clone());
        if join.try_complete() {
            pending.remove(&guild_id);
        }
        return;
    }
    drop(pending);
    if state.channel_id.is_none() {
        let left = inner.voice.connections().remove(&guild_id);
        if let Some(backend) = left.and_then(|active| active.backend) {
            // It is closed without waiting for it.
            drop(backend.disconnect());
        }
        return;
    }
    if let Some(active) = inner.voice.connections().get_mut(&guild_id) {
        active.info.channel_id = state.channel_id;
        active.info.session_id.clone_from(&state.session_id);
        active.update(VoiceUpdate::State(Box::new(state.clone())));
    }
}

#[cfg(feature = "voice")]
fn on_voice_server(inner: &ClientInner, update: &crate::internal::gateway::VoiceServerUpdate) {
    let mut pending = inner.voice.pending();
    if let Some(join) = pending.get_mut(&update.guild_id) {
        // Without an endpoint, the server is going away and a new update will follow.
        if let Some(endpoint) = update.endpoint.clone() {
            join.server = Some((update.token.clone(), endpoint));
        }
        if join.try_complete() {
            pending.remove(&update.guild_id);
        }
        return;
    }
    drop(pending);
    if let Some(active) = inner.voice.connections().get_mut(&update.guild_id) {
        if let Some(endpoint) = &update.endpoint {
            active.info.token.clone_from(&update.token);
            active.info.endpoint.clone_from(endpoint);
        }
        active.update(VoiceUpdate::Server(update.clone()));
    }
}

/// Leaves the voice channel if joining it fails or is cancelled.
#[cfg(feature = "voice")]
struct JoinGuard<'a> {
    client: &'a DiscordClient,
    guild_id: Snowflake,
    id: u64,
}

#[cfg(feature = "voice")]
impl Drop for JoinGuard<'_> {
    fn drop(&mut self) {
        let voice = &self.client.inner.voice;
        let mut pending = voice.pending();
        let was_pending = pending
            .get(&self.guild_id)
            .is_some_and(|join| join.id == self.id);
        if was_pending {
            pending.remove(&self.guild_id);
        }
        drop(pending);
        let mut connections = voice.connections();
        // The backend is only set once the channel was joined.
        let was_connecting = connections
            .get(&self.guild_id)
            .is_some_and(|active| active.id == self.id && active.backend.is_none());
        if was_connecting {
            connections.remove(&self.guild_id);
        }
        drop(connections);
        // Otherwise, the client was disconnected or is joining another channel.
        if was_pending || was_connecting {
            let _ = self.client.send_voice_leave(self.guild_id);
        }
    }
}

#[cfg(feature = "voice")]
impl DiscordClient {
    /// Joins a voice channel and opens a voice connection.
    ///
    /// Needs the `GUILDS` and `GUILD_VOICE_STATES` intents and a started
    /// client that received READY.
    pub async fn join_voice(
        &self,
        guild_id: Snowflake,
        channel_id: Snowflake,
        self_mute: bool,
        self_deaf: bool,
        options: crate::internal::voice::VoiceOptions,
    ) -> crate::internal::Result<(
        crate::internal::voice::VoiceConnection,
        crate::internal::voice::VoiceEvents,
    )> {
        use crate::internal::voice::VoiceConnection;

        let mut events = None;
        let received = &mut events;
        let connection = self
            .join_voice_with::<_, crate::internal::Error, _>(
                guild_id,
                channel_id,
                self_mute,
                self_deaf,
                |info| async {
                    let (connection, events) = VoiceConnection::connect(info, options).await?;
                    connection.set_deafened(self_deaf);
                    *received = Some(events);
                    Ok(Arc::new(connection.with_client(self)))
                },
            )
            .await?;
        let events = events.ok_or(crate::internal::Error::Closed)?;
        Ok(((*connection).clone(), events))
    }

    /// Joins a voice channel with another kind of voice connection.
    ///
    /// `connect` is called with the voice server to connect to. The client keeps the backend it
    /// returns until it leaves the channel, and leaves the channel if it fails.
    pub async fn join_voice_with<B, E, F>(
        &self,
        guild_id: Snowflake,
        channel_id: Snowflake,
        self_mute: bool,
        self_deaf: bool,
        connect: impl FnOnce(crate::internal::voice::VoiceConnectionInfo) -> F,
    ) -> Result<Arc<B>, E>
    where
        B: crate::internal::voice::VoiceBackend,
        E: From<crate::internal::Error>,
        F: Future<Output = Result<Arc<B>, E>>,
    {
        use std::sync::atomic::Ordering;
        use std::time::Duration;

        use crate::internal::Error;
        use crate::internal::gateway::UpdateVoiceState;
        use crate::internal::voice::{VoiceBackend, VoiceConnectionInfo};

        let voice = &self.inner.voice;
        let user_id = self
            .inner
            .gateway
            .user_id
            .get()
            .copied()
            .ok_or_else(|| Error::Other("client is not ready yet".into()))?;
        let old = voice.connections().remove(&guild_id);
        if let Some(old) = old.and_then(|active| active.backend) {
            old.disconnect().await;
        }

        let id = voice.next_id.fetch_add(1, Ordering::Relaxed);
        let (done, wait) = tokio::sync::oneshot::channel();
        voice.pending().insert(
            guild_id,
            PendingVoice {
                id,
                session_id: None,
                server: None,
                done: Some(done),
            },
        );
        let _guard = JoinGuard {
            client: self,
            guild_id,
            id,
        };
        self.update_voice_state(UpdateVoiceState {
            guild_id,
            channel_id: Some(channel_id),
            self_mute,
            self_deaf,
        })?;
        let (session_id, token, endpoint) =
            match tokio::time::timeout(Duration::from_secs(10), wait).await {
                Ok(Ok(values)) => values,
                _ => {
                    return Err(Error::Timeout(
                        "voice state/server update (channel full or missing permissions?)",
                    )
                    .into());
                }
            };

        let info = VoiceConnectionInfo {
            guild_id,
            channel_id: Some(channel_id),
            user_id,
            session_id,
            token,
            endpoint,
        };
        // Changes that are received while the backend connects are kept here.
        let replaced = voice.connections().insert(
            guild_id,
            ActiveVoice {
                id,
                info: info.clone(),
                backend: None,
                missed: Vec::new(),
            },
        );
        if let Some(replaced) = replaced.and_then(|active| active.backend) {
            replaced.disconnect().await;
        }
        let backend = connect(info.clone()).await?;

        let is_active = match voice.connections().get_mut(&guild_id) {
            Some(active) if active.id == id => {
                for (update, info) in std::mem::take(&mut active.missed) {
                    update.send(&*backend, &info);
                }
                active.backend = Some(backend.clone());
                true
            }
            _ => false,
        };
        if !is_active {
            VoiceBackend::disconnect(&*backend).await;
            return Err(
                Error::Voice("the client left the channel while it was connecting".into()).into(),
            );
        }
        Ok(backend)
    }

    /// Leaves the voice channel and closes the voice connection.
    pub async fn leave_voice(&self, guild_id: Snowflake) -> crate::internal::Result<()> {
        self.leave_voice_if(
            guild_id,
            None::<fn(&dyn crate::internal::voice::VoiceBackend) -> bool>,
        )
        .await
    }

    /// Leaves the voice channel, if the client still uses the connection that `expected` accepts.
    pub(crate) async fn leave_voice_if(
        &self,
        guild_id: Snowflake,
        expected: Option<impl FnOnce(&dyn crate::internal::voice::VoiceBackend) -> bool + Send>,
    ) -> crate::internal::Result<()> {
        let active = {
            let mut connections = self.inner.voice.connections();
            if let Some(expected) = expected {
                let active = connections.get(&guild_id);
                let backend = active.and_then(|active| active.backend.as_deref());
                if !backend.is_some_and(expected) {
                    return Ok(());
                }
            }
            connections.remove(&guild_id)
        };
        let result = self.send_voice_leave(guild_id);
        if let Some(backend) = active.and_then(|active| active.backend) {
            backend.disconnect().await;
        }
        result
    }

    fn send_voice_leave(&self, guild_id: Snowflake) -> crate::internal::Result<()> {
        self.update_voice_state(crate::internal::gateway::UpdateVoiceState {
            guild_id,
            channel_id: None,
            self_mute: false,
            self_deaf: false,
        })
    }

    /// Returns what the client uses for its voice connection in a guild, if there is one.
    pub fn voice_backend(
        &self,
        guild_id: Snowflake,
    ) -> Option<Arc<dyn crate::internal::voice::VoiceBackend>> {
        let connections = self.inner.voice.connections();
        let backend = connections.get(&guild_id)?.backend.clone()?;
        drop(connections);
        (!backend.is_closed()).then_some(backend)
    }

    /// Returns what the client uses for each of its voice connections.
    pub fn voice_backends(&self) -> Vec<Arc<dyn crate::internal::voice::VoiceBackend>> {
        let mut backends: Vec<_> = self
            .inner
            .voice
            .connections()
            .values()
            .filter_map(|active| active.backend.clone())
            .collect();
        backends.retain(|backend| !backend.is_closed());
        backends
    }

    /// Returns the client's voice connection in a guild, if there is one. This is ``None`` for
    /// backends that do not use the connection of the library.
    pub fn voice_connection(
        &self,
        guild_id: Snowflake,
    ) -> Option<crate::internal::voice::VoiceConnection> {
        self.voice_backend(guild_id)?.connection().cloned()
    }
}

#[cfg(all(test, feature = "http", feature = "voice"))]
mod tests {
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio_tungstenite::{accept_async, tungstenite::Message};

    use super::*;
    use crate::internal::gateway::{Event, GuildMemberRequest};

    #[tokio::test]
    async fn guild_from_ready_sends_commands_to_its_shard() {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            let gateway = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let gateway_url = format!("ws://{}", gateway.local_addr().unwrap());
            let rest = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let http = Http::builder().token("test".into())
                .base_url(format!("http://{}", rest.local_addr().unwrap())).build();

            let rest_task = tokio::spawn(async move {
                let (mut stream, _) = rest.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(stream.read_u8().await.unwrap());
                }
                assert!(request.starts_with(b"GET /gateway/bot "));
                let body = json!({
                    "url": gateway_url, "shards": 1,
                    "session_start_limit": {"total": 10, "remaining": 10, "reset_after": 0, "max_concurrency": 1},
                }).to_string();
                let response = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                stream.write_all(response.as_bytes()).await.unwrap();
            });

            let gateway_task = tokio::spawn(async move {
                let (socket, _) = gateway.accept().await.unwrap();
                let mut ws = accept_async(socket).await.unwrap();
                ws.send(Message::Text(r#"{"op":10,"d":{"heartbeat_interval":60000}}"#.into())).await.unwrap();
                // Heartbeat may precede Identify.
                loop {
                    let frame = ws.next().await.unwrap().unwrap();
                    let payload: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
                    if payload["op"] == 2 {
                        break;
                    }
                }
                let ready = json!({
                    "op": 0, "s": 1, "t": "READY", "d": {
                        "v": 10, "user": {"id": "40", "username": "bot"},
                        "guilds": [{"id": "30", "unavailable": true}],
                        "session_id": "test", "resume_gateway_url": "ws://localhost",
                        "application": {"id": "50"},
                    },
                });
                ws.send(Message::Text(ready.to_string().into())).await.unwrap();

                for expected in [
                    json!({"op": 8, "d": {"guild_id": "30", "query": "", "limit": 0, "nonce": "request"}}),
                    json!({"op": 4, "d": {"guild_id": "30", "channel_id": null, "self_mute": false, "self_deaf": false}}),
                ] {
                    let frame = ws.next().await.unwrap().unwrap();
                    let payload: Value = serde_json::from_str(frame.to_text().unwrap()).unwrap();
                    assert_eq!(payload, expected);
                }
            });

            let client = DiscordClient::builder("test").http(http).compress(false).build();
            let mut events = client.start().await.unwrap();
            let Event::Ready(ready) = events.next_event().await.unwrap() else { panic!("expected READY") };
            assert_eq!(client.user().unwrap().id, Snowflake(40));
            let guild = &ready.guilds[0];
            guild.request_members(GuildMemberRequest { nonce: Some("request".into()), ..Default::default() }).unwrap();
            guild.leave_voice().await.unwrap();
            gateway_task.await.unwrap();
            rest_task.await.unwrap();
            client.shutdown();
        }).await.unwrap();
    }
}
