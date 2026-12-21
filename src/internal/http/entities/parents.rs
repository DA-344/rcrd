//! The objects a model belongs to, such as the guild of a member.
//!
//! * `guild()`, `channel()`, ... return the object if it is available right away. This is the
//!   guild the model was fetched from, or an object of a cache that does not have to wait, such as
//!   the default one.
//! * `get_guild()`, `get_channel()`, ... also wait for a cache that is asynchronous.
//!
//! Neither makes a request. Methods that do are named `fetch_*`.
//!
//! [`parents!`] is the list of models and the objects they belong to. The Python methods are
//! generated from the same list.

use std::sync::Arc;

use crate::internal::http::Http;
use crate::internal::models::*;

#[cfg(feature = "gateway")]
use crate::internal::cache::{Cache, CacheResult};
#[cfg(feature = "gateway")]
use crate::internal::gateway::event::*;

trait KnownId {
    fn known(&self) -> Option<Snowflake>;
}

impl KnownId for Snowflake {
    fn known(&self) -> Option<Snowflake> {
        Some(*self)
    }
}

impl KnownId for Option<Snowflake> {
    fn known(&self) -> Option<Snowflake> {
        *self
    }
}

#[cfg(feature = "gateway")]
fn cached<T>(
    http: Option<&Http>,
    find: impl FnOnce(&dyn Cache) -> CacheResult<'_, Option<T>>,
) -> Option<T> {
    let cache = http?.cache()?;
    match find(&*cache) {
        CacheResult::Ready(value) => value,
        CacheResult::Pending(_) => None,
    }
}

#[cfg(feature = "gateway")]
fn cached_guild(http: Option<&Http>, id: Option<Snowflake>) -> Option<Arc<Guild>> {
    let id = id?;
    cached(http, |cache| cache.guild(id)).map(Arc::new)
}

#[cfg(not(feature = "gateway"))]
fn cached_guild(_: Option<&Http>, _: Option<Snowflake>) -> Option<Arc<Guild>> {
    None
}

#[cfg(feature = "gateway")]
async fn find_guild(http: Option<&Http>, id: Option<Snowflake>) -> Option<Arc<Guild>> {
    let id = id?;
    http?.cache()?.guild(id).await.map(Arc::new)
}

#[cfg(not(feature = "gateway"))]
async fn find_guild(_: Option<&Http>, _: Option<Snowflake>) -> Option<Arc<Guild>> {
    None
}

// `child` is the guild of a model that remembers it. The `get_` ones are for models with a field
// of the same name.
macro_rules! parents {
    ($callback:ident) => {
        $callback! {
            AuditLogEntry: child, member;
            AutoModerationRule: child;
            ChannelData: child, parent;
            Emoji: child;
            Entitlement: child, user;
            GuildScheduledEvent: child, channel;
            Integration: child;
            Member: child;
            Role: child;
            SoundboardSound: child;
            Sticker: child;
            Webhook: child, channel;

            ApplicationCommand: guild;
            AutoModerationActionExecution: guild, channel, message, user, member;
            GuildApplicationCommandPermissions: guild;
            Interaction: get_guild, get_channel;
            InviteCreate: guild, channel;
            Message: guild, channel;
            Presence: guild;
            StageInstance: guild, channel;
            Subscription: user;
            ThreadMember: guild, user;
            VoiceChannelRef: guild;
            VoiceState: guild, channel, user;

            ChannelInfo: guild;
            ChannelPinsUpdate: guild, channel;
            GuildEmojisUpdate: guild;
            GuildIdOnly: guild;
            GuildMembersChunk: guild;
            GuildRole: guild;
            GuildRoleDelete: guild;
            GuildScheduledEventUser: guild, user, member;
            GuildSoundboardSoundDelete: guild;
            GuildStickersUpdate: guild;
            GuildUser: guild;
            IntegrationDelete: guild;
            InviteDelete: guild, channel;
            MessageDelete: guild, channel;
            MessageDeleteBulk: guild, channel;
            MessagePollVote: guild, channel, message, user, member;
            MessageReaction: guild, channel, message, user;
            MessageReactionRemoveAll: guild, channel, message;
            MessageReactionRemoveEmoji: guild, channel, message;
            SoundboardSounds: guild;
            ThreadDelete: guild, parent;
            ThreadListSync: guild;
            ThreadMembersUpdate: guild;
            TypingStart: guild, channel, user;
            VoiceChannelEffectSend: guild, channel, user, member;
            VoiceChannelStartTimeUpdate: guild;
            VoiceChannelStatusUpdate: guild;
            VoiceServerUpdate: guild;
            WebhooksUpdate: guild, channel;
        }
    };
}
#[allow(unused_imports)]
pub(crate) use parents;

macro_rules! implement {
    ($($model:ident: $($kind:ident),+;)*) => {
        $($(implement!(@$kind $model);)+)*
    };

    (@child $model:ident) => {
        impl $model {
            /// Sets the guild the object belongs to, which is returned by ``guild``.
            pub fn with_guild(mut self, guild: Arc<Guild>) -> Self {
                self.guild = ParentGuild::new(guild);
                self
            }

            /// Returns the guild the object belongs to. This is the guild it was fetched from, or
            /// else the guild in the cache, if the cache is not asynchronous.
            pub fn guild(&self) -> Option<Arc<Guild>> {
                self.guild.get().or_else(|| cached_guild(self.http.as_ref(), self.guild_id.known()))
            }

            /// Returns the guild the object belongs to. This is the guild it was fetched from, or
            /// else the guild in the cache.
            pub async fn get_guild(&self) -> Option<Arc<Guild>> {
                match self.guild.get() {
                    Some(guild) => Some(guild),
                    None => find_guild(self.http.as_ref(), self.guild_id.known()).await,
                }
            }
        }
    };
    (@guild $model:ident) => {
        #[cfg(feature = "gateway")]
        impl $model {
            /// Returns the guild the object belongs to from the cache, if the cache is not
            /// asynchronous.
            pub fn guild(&self) -> Option<Arc<Guild>> {
                cached_guild(self.http.as_ref(), self.guild_id.known())
            }
        }
        implement!(@get_guild $model);
    };
    (@get_guild $model:ident) => {
        #[cfg(feature = "gateway")]
        impl $model {
            /// Returns the guild the object belongs to from the cache.
            pub async fn get_guild(&self) -> Option<Arc<Guild>> {
                find_guild(self.http.as_ref(), self.guild_id.known()).await
            }
        }
    };
    (@channel $model:ident) => {
        implement!(@lookup $model channel "channel the object belongs to" channel(channel_id) -> Channel);
        implement!(@get_channel $model);
    };
    (@get_channel $model:ident) => {
        implement!(@lookup_async $model get_channel "channel the object belongs to" channel(channel_id) -> Channel);
    };
    (@parent $model:ident) => {
        implement!(@lookup $model parent "category of the channel, or the channel of the thread," channel(parent_id) -> Channel);
        implement!(@lookup_async $model get_parent "category of the channel, or the channel of the thread," channel(parent_id) -> Channel);
    };
    (@message $model:ident) => {
        implement!(@lookup $model message "message the object belongs to" message(message_id) -> Message);
        implement!(@lookup_async $model get_message "message the object belongs to" message(message_id) -> Message);
    };
    (@user $model:ident) => {
        implement!(@lookup $model user "user of the object" user(user_id) -> User);
        implement!(@lookup_async $model get_user "user of the object" user(user_id) -> User);
    };
    (@member $model:ident) => {
        implement!(@lookup $model member "member of the guild" member(guild_id, user_id) -> Member);
        implement!(@lookup_async $model get_member "member of the guild" member(guild_id, user_id) -> Member);
    };

    (@lookup $model:ident $name:ident $doc:literal $find:ident($($id:ident),+) -> $ty:ty) => {
        #[cfg(feature = "gateway")]
        impl $model {
            #[doc = concat!("Returns the ", $doc, " from the cache, if the cache is not asynchronous.")]
            pub fn $name(&self) -> Option<$ty> {
                $(let $id = self.$id.known()?;)+
                cached(self.http.as_ref(), |cache| cache.$find($($id),+))
            }
        }
    };
    (@lookup_async $model:ident $name:ident $doc:literal $find:ident($($id:ident),+) -> $ty:ty) => {
        #[cfg(feature = "gateway")]
        impl $model {
            #[doc = concat!("Returns the ", $doc, " from the cache.")]
            pub async fn $name(&self) -> Option<$ty> {
                $(let $id = self.$id.known()?;)+
                self.http.as_ref()?.cache()?.$find($($id),+).await
            }
        }
    };
}

parents!(implement);

impl Channel {
    /// Sets the guild the channel belongs to, which is returned by ``guild``.
    pub fn with_guild(mut self, guild: Arc<Guild>) -> Self {
        self.data_mut().guild = ParentGuild::new(guild);
        self
    }
}

// Finds the target of an entry in its guild or the cache. `$wait` gets the value of a result.
macro_rules! find_target {
    ($entry:ident, $guild:expr, |$result:ident| $wait:expr) => {{
        use AuditLogTarget as Target;
        use AuditLogTargetType as T;
        let kind = $entry.target_type()?;
        if kind == T::Guild {
            return $guild.map(Target::Guild);
        }
        let id = $entry.target_id?;
        match kind {
            T::Role => {
                let guild = $guild?;
                let role = guild.roles.iter().find(|role| role.id == id)?;
                return Some(Target::Role(Box::new(role.clone())));
            }
            T::Emoji => {
                let guild = $guild?;
                let emoji = guild.emojis.iter().find(|emoji| emoji.id == Some(id))?;
                return Some(Target::Emoji(Box::new(emoji.clone())));
            }
            T::Sticker => {
                let guild = $guild?;
                let sticker = guild.stickers.iter().find(|sticker| sticker.id == id)?;
                return Some(Target::Sticker(Box::new(sticker.clone())));
            }
            _ => {}
        }
        #[cfg(feature = "gateway")]
        {
            let cache = $entry.http.as_ref()?.cache()?;
            match kind {
                T::Channel | T::Thread => {
                    let $result = cache.channel(id);
                    return $wait.map(|channel| Target::Channel(Box::new(channel)));
                }
                T::User => {
                    if let Some(guild_id) = $entry.guild_id {
                        let $result = cache.member(guild_id, id);
                        if let Some(member) = $wait {
                            return Some(Target::Member(Box::new(member)));
                        }
                    }
                    let $result = cache.user(id);
                    return $wait.map(|user| Target::User(Box::new(user)));
                }
                _ => {}
            }
        }
        None
    }};
}

impl AuditLogEntry {
    /// Returns the user who did the action. This is the one sent with the audit log, or else the
    /// one in the cache, if the cache is not asynchronous.
    pub fn user(&self) -> Option<User> {
        if let Some(user) = &self.known_user {
            return Some(User::clone(user));
        }
        #[cfg(feature = "gateway")]
        if let Some(id) = self.user_id {
            return cached(self.http.as_ref(), |cache| cache.user(id));
        }
        None
    }

    /// Returns the user who did the action. This is the one sent with the audit log, or else the
    /// one in the cache.
    pub async fn get_user(&self) -> Option<User> {
        if let Some(user) = &self.known_user {
            return Some(User::clone(user));
        }
        #[cfg(feature = "gateway")]
        if let Some(id) = self.user_id {
            return self.http.as_ref()?.cache()?.user(id).await;
        }
        None
    }

    /// Returns the object that was affected. This is the one sent with the audit log, or else the
    /// one in the cache, if the cache is not asynchronous.
    pub fn target(&self) -> Option<AuditLogTarget> {
        if let Some(target) = &self.known_target {
            return Some(AuditLogTarget::clone(target));
        }
        find_target!(self, self.guild(), |result| match result {
            CacheResult::Ready(value) => value,
            CacheResult::Pending(_) => None,
        })
    }

    /// Returns the object that was affected. This is the one sent with the audit log, or else the
    /// one in the cache.
    pub async fn get_target(&self) -> Option<AuditLogTarget> {
        if let Some(target) = &self.known_target {
            return Some(AuditLogTarget::clone(target));
        }
        find_target!(self, self.get_guild().await, |result| result.await)
    }
}

#[cfg(all(test, feature = "gateway"))]
mod tests {
    use super::*;
    use crate::internal::cache::InMemoryCache;
    use crate::internal::gateway::Event;
    use serde_json::json;

    fn guild_json() -> serde_json::Value {
        json!({
            "id": "1", "name": "g", "icon": null, "splash": null, "discovery_splash": null,
            "owner_id": "2", "afk_channel_id": null, "afk_timeout": 300, "verification_level": 0,
            "default_message_notifications": 0, "explicit_content_filter": 0,
            "roles": [{"id": "9", "name": "mod", "color": 0, "hoist": false, "position": 1,
                "permissions": "0", "managed": false, "mentionable": false, "flags": 0}],
            "emojis": [], "features": [], "mfa_level": 0, "application_id": null,
            "system_channel_id": null, "system_channel_flags": 0, "rules_channel_id": null,
            "vanity_url_code": null, "description": null, "banner": null, "premium_tier": 0,
            "preferred_locale": "en-US", "public_updates_channel_id": null, "nsfw_level": 0,
            "premium_progress_bar_enabled": false, "safety_alerts_channel_id": null,
            "channels": [{"id": "5", "type": 0, "name": "general", "parent_id": "6"},
                {"id": "6", "type": 4, "name": "category"}],
            "members": [{"user": {"id": "2", "username": "o", "discriminator": "0"},
                "roles": [], "joined_at": "2020-01-01T00:00:00Z", "deaf": false, "mute": false,
                "flags": 0}]
        })
    }

    fn event<T: Attach>(mut value: T, http: &Http) -> T {
        value.attach(http);
        value
    }

    fn entry(json: serde_json::Value, http: &Http) -> AuditLogEntry {
        event(serde_json::from_value(json).unwrap(), http)
    }

    #[tokio::test]
    async fn parents_come_from_the_cache() {
        let http = Http::without_token();
        let cache: Arc<dyn Cache> = Arc::new(InMemoryCache::default());
        http.set_cache(&cache);
        let create = Event::from_dispatch("GUILD_CREATE", &guild_json().to_string());
        cache.update(&create).await;

        let member = cache.member(Snowflake(1), Snowflake(2)).await.unwrap();
        // Without a client, the cache is not known.
        assert!(member.guild().is_none());
        let member = member.with_client(&http);
        assert_eq!(member.guild().unwrap().name, "g");
        assert_eq!(member.get_guild().await.unwrap().name, "g");

        let channel = cache.channel(Snowflake(5)).await.unwrap();
        let channel = channel.with_client(&http);
        assert_eq!(channel.parent().unwrap().id, Snowflake(6));
        assert_eq!(channel.get_parent().await.unwrap().id, Snowflake(6));
        assert_eq!(channel.guild().unwrap().id, Snowflake(1));

        let deleted: MessageDelete =
            serde_json::from_value(json!({"id": "7", "channel_id": "5", "guild_id": "1"})).unwrap();
        let deleted = event(deleted, &http);
        assert_eq!(deleted.channel().unwrap().id, Snowflake(5));
        assert_eq!(deleted.guild().unwrap().id, Snowflake(1));

        let data = json!({"id": "1", "guild_id": "1", "action_type": 31, "target_id": "9",
            "user_id": "2"});
        let role = entry(data, &http);
        assert!(matches!(role.target(), Some(AuditLogTarget::Role(role)) if role.name == "mod"));
        assert_eq!(role.user().unwrap().username, "o");
        let data = json!({"id": "1", "guild_id": "1", "action_type": 24, "target_id": "2",
            "user_id": "2"});
        let member = entry(data, &http);
        let target = member.get_target().await;
        assert!(matches!(target, Some(AuditLogTarget::Member(_))));
    }

    struct AsyncCache;

    impl Cache for AsyncCache {
        fn guild(&self, _: Snowflake) -> CacheResult<'_, Option<Guild>> {
            CacheResult::pending(async {
                tokio::task::yield_now().await;
                serde_json::from_value(guild_json()).ok()
            })
        }
    }

    #[tokio::test]
    async fn asynchronous_caches_are_awaited() {
        let http = Http::without_token();
        let cache: Arc<dyn Cache> = Arc::new(AsyncCache);
        http.set_cache(&cache);
        let guild: Guild = serde_json::from_value(guild_json()).unwrap();
        let role = guild.roles[0].clone().with_client(&http);
        let role = Role {
            guild_id: Some(Snowflake(1)),
            ..role
        };
        assert!(role.guild().is_none());
        assert_eq!(role.get_guild().await.unwrap().name, "g");

        // The guild an object was given is used first.
        let named = Arc::new(Guild {
            name: "given".into(),
            ..guild
        });
        let role = role.with_guild(named);
        assert_eq!(role.guild().unwrap().name, "given");
        assert_eq!(role.get_guild().await.unwrap().name, "given");
        assert!(serde_json::to_value(&role).unwrap().get("guild").is_none());
    }

    #[tokio::test]
    async fn audit_logs_have_the_objects_of_their_entries() {
        let mut log: AuditLog = serde_json::from_value(json!({
            "audit_log_entries": [
                {"id": "1", "action_type": 22, "target_id": "3", "user_id": "2"},
                {"id": "2", "action_type": 80, "target_id": "4", "user_id": "8"}
            ],
            "users": [{"id": "2", "username": "mod", "discriminator": "0"},
                {"id": "3", "username": "spam", "discriminator": "0"}],
            "integrations": [{"id": "4", "name": "app", "type": "discord",
                "account": {"id": "4", "name": "app"}}]
        }))
        .unwrap();
        log.attach(&Http::without_token());
        let [ban, integration] = &log.entries[..] else {
            panic!()
        };
        assert_eq!(ban.user().unwrap().username, "mod");
        assert!(matches!(ban.target(), Some(AuditLogTarget::User(u)) if u.username == "spam"));
        assert!(integration.user().is_none());
        let target = integration.get_target().await;
        assert!(matches!(target, Some(AuditLogTarget::Integration(i)) if i.name == "app"));
    }

    // Answers each request with the next response, and returns the requested paths.
    async fn serve(
        responses: &'static [&'static str],
    ) -> (Http, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let http = Http::builder().token("test".into()).base_url(url).build();
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for body in responses {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    head.push(stream.read_u8().await.unwrap());
                }
                let head = String::from_utf8(head).unwrap();
                requests.push(head.split(" HTTP").next().unwrap().to_owned());
                let length = body.len();
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
                );
                stream.write_all(response.as_bytes()).await.unwrap();
            }
            requests
        });
        (http, server)
    }

    #[tokio::test]
    async fn fetched_objects_remember_their_guild() {
        let (http, server) = serve(&[
            r#"{"audit_log_entries": [{"id": "1", "action_type": 1, "target_id": "1", "user_id": "2",
                "changes": [{"key": "icon_hash", "new_value": "i"}]}]}"#,
            r#"{"items": [{"sound_id": "3", "name": "s", "volume": 1.0, "available": true}]}"#,
            r#"[{"id": "4", "name": "i", "type": "discord", "account": {"id": "a", "name": "a"}}]"#,
        ])
        .await;
        let guild: Guild = serde_json::from_value(guild_json()).unwrap();
        let guild = guild.with_client(&http);

        let log = guild
            .audit_log()
            .action_type(AuditLogAction::GuildUpdate)
            .limit(5)
            .await
            .unwrap();
        let entry = &log.entries[0];
        assert_eq!(entry.guild_id, Some(Snowflake(1)));
        assert!(matches!(entry.target(), Some(AuditLogTarget::Guild(g)) if g.name == "g"));
        let icon = entry.after().get::<Asset>("icon").unwrap();
        assert!(icon.url.contains("/icons/1/i."));

        let sounds = guild.soundboard_sounds().await.unwrap();
        assert_eq!(sounds[0].guild_id, Some(Snowflake(1)));
        assert_eq!(sounds[0].guild().unwrap().name, "g");
        let integrations = guild.integrations().await.unwrap();
        assert_eq!(integrations[0].guild().unwrap().name, "g");

        assert_eq!(
            server.await.unwrap(),
            [
                "GET /guilds/1/audit-logs?action_type=1&limit=5",
                "GET /guilds/1/soundboard-sounds",
                "GET /guilds/1/integrations"
            ]
        );
    }
}
