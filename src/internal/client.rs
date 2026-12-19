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
    /// The token used to authenticate.
    token: String,
    /// The HTTP client.
    #[cfg(feature = "http")]
    http: Option<Http>,
    /// The gateway intents to subscribe to.
    #[cfg(feature = "gateway")]
    intents: crate::internal::gateway::Intents,
    /// The number of shards.
    #[cfg(feature = "gateway")]
    shard_count: Option<u32>,
    /// Whether to receive compressed gateway messages.
    #[cfg(feature = "gateway")]
    compress: bool,
    /// The number of members above which a guild no longer sends its offline members.
    #[cfg(feature = "gateway")]
    large_threshold: Option<u8>,
    /// The initial presence.
    #[cfg(feature = "gateway")]
    presence: Option<crate::internal::gateway::UpdatePresence>,
    /// The cache.
    #[cfg(feature = "gateway")]
    cache: Option<Arc<dyn crate::internal::cache::Cache>>,
}

impl std::fmt::Debug for ClientBuilder {
    /// Formats the value.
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
        let http = self
            .http
            .unwrap_or_else(|| Http::builder().token(self.token.clone()).build());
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

    /// Creates the gateway state from the settings.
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

/// The state shared by every clone of a client.
pub(crate) struct ClientInner {
    /// The bot token.
    #[cfg_attr(not(feature = "gateway"), allow(dead_code))]
    token: String,
    /// The HTTP client.
    #[cfg(feature = "http")]
    http: Http,
    /// The current user, which is known after logging in.
    #[cfg(feature = "http")]
    user: std::sync::RwLock<Option<crate::internal::models::User>>,
    /// The state of the gateway connection.
    #[cfg(feature = "gateway")]
    gateway: GatewayState,
    /// The voice connections of the client.
    #[cfg(feature = "voice")]
    voice: VoiceRegistry,
}

/// A client that connects to Discord. Clones share the same connection.
#[derive(Clone)]
pub struct DiscordClient {
    /// The state shared by every clone.
    #[cfg_attr(not(any(feature = "http", feature = "gateway")), allow(dead_code))]
    pub(crate) inner: Arc<ClientInner>,
}

impl std::fmt::Debug for DiscordClient {
    /// Formats the value.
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

/// The gateway state and event stream of the client.
#[cfg(feature = "gateway")]
mod gateway_support {
    use std::sync::{OnceLock, RwLock};

    use tokio::sync::mpsc;

    use crate::internal::gateway::{Event, Intents, ShardHandle, UpdatePresence};
    use crate::internal::models::Snowflake;

    /// The settings and state of the gateway connection.
    pub(super) struct GatewayState {
        /// The gateway intents to subscribe to.
        pub intents: Intents,
        /// The number of shards.
        pub shard_count: Option<u32>,
        /// Whether to receive compressed gateway messages.
        pub compress: bool,
        /// The number of members above which a guild no longer sends its offline members.
        pub large_threshold: Option<u8>,
        /// The initial presence.
        pub presence: Option<UpdatePresence>,
        /// The handles of the running shards.
        pub shards: RwLock<Vec<ShardHandle>>,
        /// The ID of the current user.
        pub user_id: OnceLock<Snowflake>,
        /// The cache.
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

    /// The voice state of the client.
    #[cfg(feature = "voice")]
    mod voice_support {
        use std::collections::HashMap;
        use std::sync::Mutex;

        use tokio::sync::oneshot;

        use crate::internal::models::Snowflake;
        use crate::internal::voice::VoiceConnection;

        /// A voice connection that is waiting for its gateway events.
        pub(in crate::internal::client) struct PendingVoice {
            /// The ID of the voice session.
            pub session_id: Option<String>,
            /// The address of the voice server and the voice token.
            pub server: Option<(String, String)>,
            /// The channel that receives the session ID, address and token once they are known.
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

        /// The voice connections of a client, mapped by guild ID.
        #[derive(Default)]
        pub(in crate::internal::client) struct VoiceRegistry {
            /// The connections that are waiting for gateway events.
            pub pending: Mutex<HashMap<Snowflake, PendingVoice>>,
            /// The active connections.
            pub connections: Mutex<HashMap<Snowflake, VoiceConnection>>,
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

    /// Connects every shard and runs the event loop with the given spawn function.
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

    /// Returns a shared reference to the cache.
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
        for (_, connection) in self
            .inner
            .voice
            .connections
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
        {
            connection.disconnect();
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

/// Handles the events the client needs itself, then forwards them.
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
                    on_own_voice_state(&inner, guild_id, state.channel_id, &state.session_id);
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

/// Handles a voice state update of the current user.
#[cfg(feature = "voice")]
fn on_own_voice_state(
    inner: &ClientInner,
    guild_id: Snowflake,
    channel_id: Option<Snowflake>,
    session_id: &str,
) {
    let mut pending = inner
        .voice
        .pending
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(join) = pending.get_mut(&guild_id) {
        join.session_id = Some(session_id.to_owned());
        if join.try_complete() {
            pending.remove(&guild_id);
        }
        return;
    }
    drop(pending);
    if channel_id.is_none() {
        if let Some(connection) = inner
            .voice
            .connections
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&guild_id)
        {
            connection.disconnect();
        }
    }
}

/// Handles a voice server update for a pending or active connection.
#[cfg(feature = "voice")]
fn on_voice_server(inner: &ClientInner, update: &crate::internal::gateway::VoiceServerUpdate) {
    let Some(endpoint) = update.endpoint.clone() else {
        // Server going away; a new update will follow.
        return;
    };
    let mut pending = inner
        .voice
        .pending
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(join) = pending.get_mut(&update.guild_id) {
        join.server = Some((update.token.clone(), endpoint));
        if join.try_complete() {
            pending.remove(&update.guild_id);
        }
        return;
    }
    drop(pending);
    if let Some(connection) = inner
        .voice
        .connections
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&update.guild_id)
    {
        let _ = connection.update_server(update.token.clone(), endpoint);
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
        use std::time::Duration;

        use crate::internal::Error;
        use crate::internal::gateway::UpdateVoiceState;
        use crate::internal::voice::{VoiceConnection, VoiceConnectionInfo};

        let user_id = self
            .inner
            .gateway
            .user_id
            .get()
            .copied()
            .ok_or_else(|| Error::Other("client is not ready yet".into()))?;
        if let Some(old) = self
            .inner
            .voice
            .connections
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&guild_id)
        {
            old.disconnect();
        }

        let (done, wait) = tokio::sync::oneshot::channel();
        self.inner
            .voice
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                guild_id,
                PendingVoice {
                    session_id: None,
                    server: None,
                    done: Some(done),
                },
            );

        let cleanup = || {
            self.inner
                .voice
                .pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&guild_id);
        };
        if let Err(error) = self.update_voice_state(UpdateVoiceState {
            guild_id,
            channel_id: Some(channel_id),
            self_mute,
            self_deaf,
        }) {
            cleanup();
            return Err(error);
        }
        let (session_id, token, endpoint) =
            match tokio::time::timeout(Duration::from_secs(10), wait).await {
                Ok(Ok(values)) => values,
                _ => {
                    cleanup();
                    return Err(Error::Timeout(
                        "voice state/server update (channel full or missing permissions?)",
                    ));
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
        let (connection, events) = VoiceConnection::connect(info, options).await?;
        let connection = connection.with_client(self);
        self.inner
            .voice
            .connections
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(guild_id, connection.clone());
        Ok((connection, events))
    }

    /// Leaves the voice channel and closes the voice connection.
    pub async fn leave_voice(&self, guild_id: Snowflake) -> crate::internal::Result<()> {
        self.leave_voice_inner(guild_id, None)
    }

    /// Leaves the voice channel if the given connection is still the active one.
    pub(crate) fn leave_voice_connection(
        &self,
        connection: &crate::internal::voice::VoiceConnection,
    ) -> crate::internal::Result<()> {
        self.leave_voice_inner(connection.guild_id(), Some(connection))
    }

    /// Sends the update that leaves the channel and closes the voice connection.
    fn leave_voice_inner(
        &self,
        guild_id: Snowflake,
        expected: Option<&crate::internal::voice::VoiceConnection>,
    ) -> crate::internal::Result<()> {
        use crate::internal::gateway::UpdateVoiceState;

        let mut connections = self
            .inner
            .voice
            .connections
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(expected) = expected
            && !connections
                .get(&guild_id)
                .is_some_and(|active| active.same_connection(expected))
        {
            return Ok(());
        }
        let result = self.update_voice_state(UpdateVoiceState {
            guild_id,
            channel_id: None,
            self_mute: false,
            self_deaf: false,
        });
        if let Some(connection) = connections.remove(&guild_id) {
            connection.disconnect();
        }
        result
    }

    /// Returns the client's voice connection in a guild, if there is one.
    pub fn voice_connection(
        &self,
        guild_id: Snowflake,
    ) -> Option<crate::internal::voice::VoiceConnection> {
        self.inner
            .voice
            .connections
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&guild_id)
            .cloned()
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

    /// Checks guild from ready sends commands to its shard.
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
