//! Gateway cache.
//!
//! [`Cache`] is the protocol the client talks to: it is handed every event
//! (after the REST client was attached, so cached objects can make requests)
//! and is queried by users. Every method has a default (store nothing,
//! return `None`), so a custom cache only implements what it needs.
//! [`InMemoryCache`] is the default, discord.py-like implementation.
//!
//! Getters return owned clones so implementations are free to store data
//! however they like (in memory, Redis, a Python object, ...).

use std::collections::{HashMap, HashSet, VecDeque};
use std::future::{Future, IntoFuture, Ready, ready};
use std::pin::Pin;
use std::sync::RwLock;

use crate::internal::gateway::Event;
use futures_util::future::Either;
use serde_json::Value;

use crate::internal::models::{Channel, Guild, Member, Message, Role, Snowflake, User, VoiceState};

/// The immediate result of a cache operation or a future that produces it.
#[must_use = "await the cache result to complete the operation"]
pub enum CacheResult<'a, T> {
    /// The operation completed and has a value available.
    Ready(T),
    /// The operation will complete when this future is awaited.
    Pending(Pin<Box<dyn Future<Output = T> + Send + 'a>>),
}

impl<'a, T> CacheResult<'a, T> {
    /// Creates a result that is available once the future completes.
    pub fn pending(future: impl Future<Output = T> + Send + 'a) -> Self {
        Self::Pending(Box::pin(future))
    }
}

impl<'a, T> IntoFuture for CacheResult<'a, T> {
    type Output = T;
    type IntoFuture = Either<Ready<T>, Pin<Box<dyn Future<Output = T> + Send + 'a>>>;

    fn into_future(self) -> Self::IntoFuture {
        match self {
            Self::Ready(value) => Either::Left(ready(value)),
            Self::Pending(future) => Either::Right(future),
        }
    }
}

/// The cache protocol. Return [`CacheResult::Ready`] for synchronous work
/// or [`CacheResult::pending`] for async work. Await either result with `.await`.
///
/// ```
/// use rcrd::internal::cache::{Cache, CacheResult};
/// use rcrd::internal::gateway::Event;
/// use rcrd::internal::models::Snowflake;
///
/// struct CustomCache;
///
/// impl Cache for CustomCache {
///     fn update<'a>(&'a self, _event: &'a Event) -> CacheResult<'a, ()> {
///         CacheResult::Ready(())
///     }
///
///     fn guild_ids(&self) -> CacheResult<'_, Vec<Snowflake>> {
///         CacheResult::pending(async {
///             tokio::task::yield_now().await;
///             vec![Snowflake(1)]
///         })
///     }
/// }
/// ```
pub trait Cache: std::any::Any + Send + Sync + 'static {
    /// Called with every gateway event before it reaches the user.
    fn update<'a>(&'a self, _event: &'a Event) -> CacheResult<'a, ()> {
        CacheResult::Ready(())
    }

    /// Returns the current user, if it is cached.
    fn current_user(&self) -> CacheResult<'_, Option<User>> {
        CacheResult::Ready(None)
    }
    /// Returns a cached user.
    fn user(&self, _user_id: Snowflake) -> CacheResult<'_, Option<User>> {
        CacheResult::Ready(None)
    }
    /// Returns a cached guild.
    fn guild(&self, _guild_id: Snowflake) -> CacheResult<'_, Option<Guild>> {
        CacheResult::Ready(None)
    }
    /// Returns the IDs of the cached guilds.
    fn guild_ids(&self) -> CacheResult<'_, Vec<Snowflake>> {
        CacheResult::Ready(Vec::new())
    }
    /// Returns a cached channel or thread.
    fn channel(&self, _channel_id: Snowflake) -> CacheResult<'_, Option<Channel>> {
        CacheResult::Ready(None)
    }
    /// Returns the cached channels and threads of a guild.
    fn guild_channels(&self, _guild_id: Snowflake) -> CacheResult<'_, Vec<Channel>> {
        CacheResult::Ready(Vec::new())
    }
    /// Returns a cached member of a guild.
    fn member(&self, _guild_id: Snowflake, _user_id: Snowflake) -> CacheResult<'_, Option<Member>> {
        CacheResult::Ready(None)
    }
    /// Returns the cached members of a guild.
    fn members(&self, _guild_id: Snowflake) -> CacheResult<'_, Vec<Member>> {
        CacheResult::Ready(Vec::new())
    }
    /// Returns a cached role of a guild.
    fn role(&self, _guild_id: Snowflake, _role_id: Snowflake) -> CacheResult<'_, Option<Role>> {
        CacheResult::Ready(None)
    }
    /// Returns a cached message.
    fn message(&self, _message_id: Snowflake) -> CacheResult<'_, Option<Message>> {
        CacheResult::Ready(None)
    }
    /// Returns the cached voice state of a member.
    fn voice_state(
        &self,
        _guild_id: Snowflake,
        _user_id: Snowflake,
    ) -> CacheResult<'_, Option<VoiceState>> {
        CacheResult::Ready(None)
    }
    /// Returns the cached voice states of a guild.
    fn voice_states(&self, _guild_id: Snowflake) -> CacheResult<'_, Vec<VoiceState>> {
        CacheResult::Ready(Vec::new())
    }

    /// Returns the data stored for a component of a message. The data comes from the component's
    /// ``cache_data`` or from ``set_component_data``.
    fn component_data<'a>(
        &'a self,
        _custom_id: &'a str,
        _message_id: Snowflake,
    ) -> CacheResult<'a, Option<Value>> {
        CacheResult::Ready(None)
    }

    /// Stores data for a component of a message.
    fn set_component_data<'a>(
        &'a self,
        _custom_id: &'a str,
        _message_id: Snowflake,
        _data: Value,
    ) -> CacheResult<'a, ()> {
        CacheResult::Ready(())
    }

    /// Stores the component data of a message that was just sent or edited.
    fn store_component_data<'a>(
        &'a self,
        custom_id: &'a str,
        message_id: Snowflake,
        data: Value,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move { self.set_component_data(custom_id, message_id, data).await })
    }

    /// Removes the data stored for a component of a message.
    fn remove_component_data<'a>(
        &'a self,
        _custom_id: &'a str,
        _message_id: Snowflake,
    ) -> CacheResult<'a, ()> {
        CacheResult::Ready(())
    }

    /// Returns the data stored for the modal a user has open.
    fn modal_data<'a>(
        &'a self,
        _custom_id: &'a str,
        _user_id: Snowflake,
    ) -> CacheResult<'a, Option<Value>> {
        CacheResult::Ready(None)
    }

    /// Stores data for the modal a user has open. Users can only have one open modal, so this can
    /// replace the data of their previous one.
    fn set_modal_data<'a>(
        &'a self,
        _custom_id: &'a str,
        _user_id: Snowflake,
        _data: Value,
    ) -> CacheResult<'a, ()> {
        CacheResult::Ready(())
    }
}

/// A cache that stores nothing.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoCache;

impl Cache for NoCache {}

/// The settings of [`InMemoryCache`].
#[derive(Debug, Clone, Copy)]
pub struct CacheConfig {
    /// Whether guilds are cached.
    pub guilds: bool,
    /// Whether channels and threads are cached.
    pub channels: bool,
    /// Whether members are cached.
    pub members: bool,
    /// Whether users are cached.
    pub users: bool,
    /// Whether voice states are cached.
    pub voice_states: bool,
    /// The number of messages to cache. A value of 0 disables the message cache.
    pub max_messages: usize,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            guilds: true,
            channels: true,
            members: true,
            users: true,
            voice_states: true,
            max_messages: 1000,
        }
    }
}

#[derive(Default)]
struct GuildEntry {
    guild: Option<Guild>,
    channels: HashSet<Snowflake>,
    members: HashMap<Snowflake, Member>,
    voice_states: HashMap<Snowflake, VoiceState>,
}

#[derive(Default)]
struct State {
    current_user: Option<User>,
    users: HashMap<Snowflake, User>,
    guilds: HashMap<Snowflake, GuildEntry>,
    channels: HashMap<Snowflake, Channel>,
    messages: HashMap<Snowflake, Message>,
    message_order: VecDeque<Snowflake>,
    // It is removed along with the message.
    component_data: HashMap<Snowflake, HashMap<String, Value>>,
    modal_data: HashMap<Snowflake, (String, Value)>,
}

/// The default cache, which stores the data received from gateway events. The available data
/// depends on the gateway intents.
#[derive(Default)]
pub struct InMemoryCache {
    config: CacheConfig,
    state: RwLock<State>,
}

impl std::fmt::Debug for InMemoryCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.read();
        f.debug_struct("InMemoryCache")
            .field("guilds", &state.guilds.len())
            .field("channels", &state.channels.len())
            .field("users", &state.users.len())
            .field("messages", &state.messages.len())
            .finish()
    }
}

impl InMemoryCache {
    /// Creates an empty cache with the given settings.
    pub fn new(config: CacheConfig) -> Self {
        Self {
            config,
            state: RwLock::default(),
        }
    }

    /// Returns the settings of the cache.
    pub fn config(&self) -> CacheConfig {
        self.config
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, State> {
        self.state.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, State> {
        self.state.write().unwrap_or_else(|e| e.into_inner())
    }
}

impl State {
    fn store_user(&mut self, config: &CacheConfig, user: &User) {
        if config.users {
            self.users.insert(user.id, user.clone());
        }
    }

    fn store_member(&mut self, config: &CacheConfig, guild_id: Snowflake, member: &Member) {
        if let Some(user) = &member.user {
            self.store_user(config, user);
            if config.members {
                let mut member = member.clone();
                member.guild_id = Some(guild_id);
                self.guilds
                    .entry(guild_id)
                    .or_default()
                    .members
                    .insert(user.id, member);
            }
        }
    }

    fn store_channel(&mut self, config: &CacheConfig, channel: &Channel) {
        if !config.channels {
            return;
        }
        if let Some(guild_id) = channel.guild_id {
            self.guilds
                .entry(guild_id)
                .or_default()
                .channels
                .insert(channel.id);
        }
        self.channels.insert(channel.id, channel.clone());
    }

    fn remove_channel(&mut self, channel_id: Snowflake, guild_id: Option<Snowflake>) {
        self.channels.remove(&channel_id);
        if let Some(entry) = guild_id.and_then(|id| self.guilds.get_mut(&id)) {
            entry.channels.remove(&channel_id);
        }
    }

    fn store_voice_state(&mut self, config: &CacheConfig, guild_id: Snowflake, state: &VoiceState) {
        if let Some(member) = &state.member {
            self.store_member(config, guild_id, member);
        }
        if !config.voice_states {
            return;
        }
        let entry = self.guilds.entry(guild_id).or_default();
        if state.channel_id.is_some() {
            let mut state = state.clone();
            state.guild_id = Some(guild_id);
            entry.voice_states.insert(state.user_id, state);
        } else {
            entry.voice_states.remove(&state.user_id);
        }
    }

    fn store_message(&mut self, config: &CacheConfig, message: &Message) {
        self.store_user(config, &message.author);
        if let Some(channel) = self.channels.get_mut(&message.channel_id) {
            channel.data_mut().last_message_id = Some(message.id);
        }
        if config.max_messages == 0 {
            return;
        }
        if self.messages.insert(message.id, message.clone()).is_none() {
            self.message_order.push_back(message.id);
            while self.message_order.len() > config.max_messages {
                if let Some(old) = self.message_order.pop_front() {
                    self.messages.remove(&old);
                }
            }
        }
    }

    fn guild_mut(&mut self, guild_id: Snowflake) -> Option<&mut Guild> {
        self.guilds
            .get_mut(&guild_id)
            .and_then(|entry| entry.guild.as_mut())
    }

    fn remove_guild(&mut self, guild_id: Snowflake) {
        if let Some(entry) = self.guilds.remove(&guild_id) {
            for channel in entry.channels {
                self.channels.remove(&channel);
            }
        }
    }
}

impl InMemoryCache {
    /// Updates the cache with a gateway event.
    pub fn update(&self, event: &Event) {
        let config = &self.config;
        let mut state = self.write();
        match event {
            Event::Ready(ready) => {
                state.current_user = Some(ready.user.clone());
                for guild in &ready.guilds {
                    state.guilds.entry(guild.id).or_default();
                }
            }
            Event::UserUpdate(user) => {
                state.store_user(config, user);
                state.current_user = Some((**user).clone());
            }
            Event::GuildCreate(create) => {
                let guild_id = create.guild.id;
                if config.guilds {
                    state.guilds.entry(guild_id).or_default().guild = Some(create.guild.clone());
                }
                for channel in create.channels.iter().chain(&create.threads) {
                    let mut channel = channel.clone();
                    channel.data_mut().guild_id = Some(guild_id);
                    state.store_channel(config, &channel);
                }
                for member in &create.members {
                    state.store_member(config, guild_id, member);
                }
                for voice in &create.voice_states {
                    state.store_voice_state(config, guild_id, voice);
                }
            }
            Event::GuildUpdate(guild) => {
                if config.guilds {
                    state.guilds.entry(guild.id).or_default().guild = Some((**guild).clone());
                }
            }
            Event::GuildUnavailable(guild) => {
                state.guilds.entry(guild.id).or_default().guild = None;
            }
            Event::GuildDelete(guild) => {
                if guild.unavailable {
                    if let Some(entry) = state.guilds.get_mut(&guild.id) {
                        entry.guild = None;
                    }
                } else {
                    state.remove_guild(guild.id);
                }
            }
            Event::GuildRoleCreate(event) | Event::GuildRoleUpdate(event) => {
                if let Some(guild) = state.guild_mut(event.guild_id) {
                    let mut role = event.role.clone();
                    role.guild_id = Some(event.guild_id);
                    match guild.roles.iter_mut().find(|r| r.id == role.id) {
                        Some(existing) => *existing = role,
                        None => guild.roles.push(role),
                    }
                }
            }
            Event::GuildRoleDelete(event) => {
                if let Some(guild) = state.guild_mut(event.guild_id) {
                    guild.roles.retain(|r| r.id != event.role_id);
                }
            }
            Event::GuildEmojisUpdate(event) => {
                if let Some(guild) = state.guild_mut(event.guild_id) {
                    guild.emojis = event.emojis.clone();
                }
            }
            Event::GuildMemberAdd(member) | Event::GuildMemberUpdate(member) => {
                if let Some(guild_id) = member.guild_id {
                    state.store_member(config, guild_id, member);
                }
            }
            Event::GuildMemberRemove(event) => {
                if let Some(entry) = state.guilds.get_mut(&event.guild_id) {
                    entry.members.remove(&event.user.id);
                }
            }
            Event::GuildMembersChunk(chunk) => {
                for member in &chunk.members {
                    state.store_member(config, chunk.guild_id, member);
                }
            }
            Event::ChannelCreate(channel)
            | Event::ChannelUpdate(channel)
            | Event::ThreadCreate(channel)
            | Event::ThreadUpdate(channel) => state.store_channel(config, channel),
            Event::ChannelDelete(channel) => state.remove_channel(channel.id, channel.guild_id),
            Event::ThreadDelete(thread) => state.remove_channel(thread.id, thread.guild_id),
            Event::ThreadListSync(sync) => {
                for thread in &sync.threads {
                    state.store_channel(config, thread);
                }
            }
            Event::MessageCreate(message) => state.store_message(config, message),
            Event::MessageUpdate(message) => {
                if state.messages.contains_key(&message.id) {
                    state.messages.insert(message.id, (**message).clone());
                }
            }
            Event::MessageDelete(event) => {
                state.messages.remove(&event.id);
                state.component_data.remove(&event.id);
            }
            Event::MessageDeleteBulk(event) => {
                for id in &event.ids {
                    state.messages.remove(id);
                    state.component_data.remove(id);
                }
            }
            Event::VoiceStateUpdate(voice) => {
                if let Some(guild_id) = voice.guild_id {
                    state.store_voice_state(config, guild_id, voice);
                }
            }
            _ => {}
        }
    }

    /// Returns the current user, if it is cached.
    pub fn current_user(&self) -> Option<User> {
        self.read().current_user.clone()
    }

    /// Returns a cached user.
    pub fn user(&self, user_id: Snowflake) -> Option<User> {
        self.read().users.get(&user_id).cloned()
    }

    /// Returns a cached guild.
    pub fn guild(&self, guild_id: Snowflake) -> Option<Guild> {
        self.read()
            .guilds
            .get(&guild_id)
            .and_then(|entry| entry.guild.clone())
    }

    /// Returns the IDs of the cached guilds.
    pub fn guild_ids(&self) -> Vec<Snowflake> {
        self.read().guilds.keys().copied().collect()
    }

    /// Returns a cached channel or thread.
    pub fn channel(&self, channel_id: Snowflake) -> Option<Channel> {
        self.read().channels.get(&channel_id).cloned()
    }

    /// Returns the cached channels and threads of a guild.
    pub fn guild_channels(&self, guild_id: Snowflake) -> Vec<Channel> {
        let state = self.read();
        let Some(entry) = state.guilds.get(&guild_id) else {
            return Vec::new();
        };
        entry
            .channels
            .iter()
            .filter_map(|id| state.channels.get(id).cloned())
            .collect()
    }

    /// Returns a cached member of a guild.
    pub fn member(&self, guild_id: Snowflake, user_id: Snowflake) -> Option<Member> {
        self.read()
            .guilds
            .get(&guild_id)
            .and_then(|entry| entry.members.get(&user_id).cloned())
    }

    /// Returns the cached members of a guild.
    pub fn members(&self, guild_id: Snowflake) -> Vec<Member> {
        self.read()
            .guilds
            .get(&guild_id)
            .map(|entry| entry.members.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Returns a cached role of a guild.
    pub fn role(&self, guild_id: Snowflake, role_id: Snowflake) -> Option<Role> {
        let state = self.read();
        let guild = state.guilds.get(&guild_id)?.guild.as_ref()?;
        let mut role = guild.roles.iter().find(|r| r.id == role_id)?.clone();
        role.guild_id = Some(guild_id);
        Some(role)
    }

    /// Returns a cached message.
    pub fn message(&self, message_id: Snowflake) -> Option<Message> {
        self.read().messages.get(&message_id).cloned()
    }

    /// Returns the cached voice state of a member.
    pub fn voice_state(&self, guild_id: Snowflake, user_id: Snowflake) -> Option<VoiceState> {
        self.read()
            .guilds
            .get(&guild_id)
            .and_then(|entry| entry.voice_states.get(&user_id).cloned())
    }

    /// Returns the cached voice states of a guild.
    pub fn voice_states(&self, guild_id: Snowflake) -> Vec<VoiceState> {
        self.read()
            .guilds
            .get(&guild_id)
            .map(|entry| entry.voice_states.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Returns the data stored for a component of a message.
    pub fn component_data(&self, custom_id: &str, message_id: Snowflake) -> Option<Value> {
        self.read()
            .component_data
            .get(&message_id)?
            .get(custom_id)
            .cloned()
    }

    /// Stores data for a component of a message.
    pub fn set_component_data(&self, custom_id: &str, message_id: Snowflake, data: Value) {
        self.write()
            .component_data
            .entry(message_id)
            .or_default()
            .insert(custom_id.to_owned(), data);
    }

    /// Removes the data stored for a component of a message.
    pub fn remove_component_data(&self, custom_id: &str, message_id: Snowflake) {
        let mut state = self.write();
        if let Some(entry) = state.component_data.get_mut(&message_id) {
            entry.remove(custom_id);
            if entry.is_empty() {
                state.component_data.remove(&message_id);
            }
        }
    }

    /// Returns the data stored for the modal a user has open.
    pub fn modal_data(&self, custom_id: &str, user_id: Snowflake) -> Option<Value> {
        self.read()
            .modal_data
            .get(&user_id)
            .filter(|(stored, _)| stored == custom_id)
            .map(|(_, data)| data.clone())
    }

    /// Stores data for the modal a user has open. This replaces the data of their previous modal.
    pub fn set_modal_data(&self, custom_id: &str, user_id: Snowflake, data: Value) {
        self.write()
            .modal_data
            .insert(user_id, (custom_id.to_owned(), data));
    }
}

macro_rules! memory_cache_methods {
    ($( $(#[$meta:meta])* fn $method:ident($($arg:ident: $ty:ty),*) -> $output:ty;)*) => {
        $(
            $(#[$meta])*
            fn $method(&self, $($arg: $ty),*) -> CacheResult<'_, $output> {
                CacheResult::Ready(InMemoryCache::$method(self, $($arg),*))
            }
        )*
    };
}

impl Cache for InMemoryCache {
    fn update<'a>(&'a self, event: &'a Event) -> CacheResult<'a, ()> {
        CacheResult::Ready(InMemoryCache::update(self, event))
    }

    memory_cache_methods! {
        /// Returns the current user, if it is cached.
        fn current_user() -> Option<User>;
        /// Returns a cached user.
        fn user(user_id: Snowflake) -> Option<User>;
        /// Returns a cached guild.
        fn guild(guild_id: Snowflake) -> Option<Guild>;
        /// Returns the IDs of the cached guilds.
        fn guild_ids() -> Vec<Snowflake>;
        /// Returns a cached channel or thread.
        fn channel(channel_id: Snowflake) -> Option<Channel>;
        /// Returns the cached channels and threads of a guild.
        fn guild_channels(guild_id: Snowflake) -> Vec<Channel>;
        /// Returns a cached member of a guild.
        fn member(guild_id: Snowflake, user_id: Snowflake) -> Option<Member>;
        /// Returns the cached members of a guild.
        fn members(guild_id: Snowflake) -> Vec<Member>;
        /// Returns a cached role of a guild.
        fn role(guild_id: Snowflake, role_id: Snowflake) -> Option<Role>;
        /// Returns a cached message.
        fn message(message_id: Snowflake) -> Option<Message>;
        /// Returns the cached voice state of a member.
        fn voice_state(guild_id: Snowflake, user_id: Snowflake) -> Option<VoiceState>;
        /// Returns the cached voice states of a guild.
        fn voice_states(guild_id: Snowflake) -> Vec<VoiceState>;
    }

    fn component_data<'a>(
        &'a self,
        custom_id: &'a str,
        message_id: Snowflake,
    ) -> CacheResult<'a, Option<Value>> {
        CacheResult::Ready(InMemoryCache::component_data(self, custom_id, message_id))
    }

    fn set_component_data<'a>(
        &'a self,
        custom_id: &'a str,
        message_id: Snowflake,
        data: Value,
    ) -> CacheResult<'a, ()> {
        CacheResult::Ready(InMemoryCache::set_component_data(
            self, custom_id, message_id, data,
        ))
    }

    fn remove_component_data<'a>(
        &'a self,
        custom_id: &'a str,
        message_id: Snowflake,
    ) -> CacheResult<'a, ()> {
        CacheResult::Ready(InMemoryCache::remove_component_data(
            self, custom_id, message_id,
        ))
    }

    fn modal_data<'a>(
        &'a self,
        custom_id: &'a str,
        user_id: Snowflake,
    ) -> CacheResult<'a, Option<Value>> {
        CacheResult::Ready(InMemoryCache::modal_data(self, custom_id, user_id))
    }

    fn set_modal_data<'a>(
        &'a self,
        custom_id: &'a str,
        user_id: Snowflake,
        data: Value,
    ) -> CacheResult<'a, ()> {
        CacheResult::Ready(InMemoryCache::set_modal_data(
            self, custom_id, user_id, data,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_one_modal_per_user() {
        let cache = InMemoryCache::default();
        cache.set_modal_data("a", Snowflake(1), serde_json::json!(1));
        cache.set_modal_data("a", Snowflake(2), serde_json::json!(2));
        cache.set_modal_data("b", Snowflake(1), serde_json::json!(3));
        assert_eq!(cache.modal_data("a", Snowflake(1)), None);
        assert_eq!(cache.modal_data("b", Snowflake(1)), Some(3.into()));
        assert_eq!(cache.modal_data("a", Snowflake(2)), Some(2.into()));
    }

    fn event(name: &str, json: &str) -> Event {
        Event::from_dispatch(name, json)
    }

    #[test]
    fn tracks_guilds_members_roles_and_messages() {
        let cache = InMemoryCache::new(CacheConfig {
            max_messages: 1,
            ..Default::default()
        });
        cache.update(&event(
            "GUILD_CREATE",
            r#"{"id":"1","name":"g","icon":null,"splash":null,"discovery_splash":null,"owner_id":"2",
                "afk_channel_id":null,"afk_timeout":300,"verification_level":0,"default_message_notifications":0,
                "explicit_content_filter":0,"roles":[],"emojis":[],"features":[],"mfa_level":0,"application_id":null,
                "system_channel_id":null,"system_channel_flags":0,"rules_channel_id":null,"vanity_url_code":null,
                "description":null,"banner":null,"premium_tier":0,"preferred_locale":"en-US",
                "public_updates_channel_id":null,"nsfw_level":0,"premium_progress_bar_enabled":false,
                "safety_alerts_channel_id":null,
                "channels":[{"id":"5","type":0,"name":"general"}],
                "members":[{"user":{"id":"2","username":"o","discriminator":"0","global_name":null,"avatar":null},
                            "roles":[],"joined_at":"2020-01-01T00:00:00Z","deaf":false,"mute":false,"flags":0}]}"#,
        ));
        assert!(matches!(cache.guild(Snowflake(1)), Some(g) if g.name == "g"));
        assert_eq!(cache.guild_channels(Snowflake(1)).len(), 1);
        assert_eq!(
            cache.channel(Snowflake(5)).unwrap().guild_id,
            Some(Snowflake(1))
        );
        assert_eq!(
            cache.member(Snowflake(1), Snowflake(2)).unwrap().guild_id,
            Some(Snowflake(1))
        );
        assert!(cache.user(Snowflake(2)).is_some());

        cache.update(&event(
            "GUILD_ROLE_CREATE",
            r#"{"guild_id":"1","role":{"id":"9","name":"mod","color":0,"hoist":false,"position":1,
                "permissions":"0","managed":false,"mentionable":false,"flags":0}}"#,
        ));
        assert_eq!(cache.role(Snowflake(1), Snowflake(9)).unwrap().name, "mod");

        cache.update(&event("GUILD_MEMBER_REMOVE", r#"{"guild_id":"1","user":{"id":"2","username":"o","discriminator":"0","global_name":null,"avatar":null}}"#));
        assert!(cache.member(Snowflake(1), Snowflake(2)).is_none());

        cache.update(&event(
            "CHANNEL_DELETE",
            r#"{"id":"5","type":0,"guild_id":"1"}"#,
        ));
        assert!(cache.channel(Snowflake(5)).is_none());
        assert!(cache.guild_channels(Snowflake(1)).is_empty());
    }

    #[tokio::test]
    async fn cache_trait_resolves_immediate_and_pending_results() {
        struct CustomCache;

        impl Cache for CustomCache {
            fn guild_ids(&self) -> CacheResult<'_, Vec<Snowflake>> {
                CacheResult::pending(async {
                    tokio::task::yield_now().await;
                    vec![Snowflake(1)]
                })
            }
        }

        let cache: &dyn Cache = &CustomCache;
        assert_eq!(cache.guild_ids().await, vec![Snowflake(1)]);
        assert!(cache.current_user().await.is_none());
    }

    #[tokio::test]
    async fn no_cache_returns_nothing() {
        let cache = NoCache;
        cache
            .update(&event(
                "USER_UPDATE",
                r#"{"id":"1","username":"u","discriminator":"0","global_name":null,"avatar":null}"#,
            ))
            .await;
        assert!(cache.current_user().await.is_none());
    }
}
