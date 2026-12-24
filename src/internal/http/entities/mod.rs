//! Methods on models, discord.py style.
//!
//! Every `#[apply(api_model)]` object that came from the client (REST or
//! gateway) carries it, so it can act on itself:
//!
//! ```no_run
//! # async fn demo(message: rcrd::internal::models::Message) -> rcrd::internal::Result<()> {
//! use rcrd::internal::models::Embed;
//!
//! message.reply("pong").await?;
//! message.channel_id; // plain data stays plain fields
//! message.react("👍").await?;
//! if let Some(member) = &message.member {
//!     member.timeout("2030-01-01T00:00:00Z").reason("spam").await?;
//! }
//! let channel = message.fetch_channel().await?;
//! channel.send("").embeds(vec![Embed::new().title("hi")]).await?;
//! # Ok(()) }
//! ```
//!
//! Methods with options are builders: set what you need, then `.await`.
//! Objects built by hand need `with_client(&http)` first, otherwise
//! requests fail with `Error::NoClient`.

mod application;
mod auto_moderation;
mod channel;
mod command;
mod emoji;
mod guild;
mod integration;
mod interaction;
mod invite;
mod join_request;
mod member;
mod message;
mod monetization;
pub(crate) mod parents;
mod references;
mod role;
mod scheduled_event;
mod soundboard;
mod stage;
mod sticker;
mod template;
mod user;
mod webhook;

use std::sync::Arc;

use crate::internal::models::{
    AuditLog, AutoModerationRule, Channel, Emoji, Guild, GuildScheduledEvent,
    GuildScheduledEventSubscriber, Integration, Member, ParentGuild, Role, Snowflake,
    SoundboardSound, Sticker, Webhook,
};

// Fills in the ID of the guild, which Discord does not always send.
pub(crate) trait InGuild {
    fn in_guild(self, guild_id: Snowflake) -> Self;
}

impl InGuild for Channel {
    fn in_guild(mut self, guild_id: Snowflake) -> Self {
        self.data_mut().guild_id.get_or_insert(guild_id);
        self
    }
}

macro_rules! in_guild {
    ($($model:ident),+) => {$(
        impl InGuild for $model {
            fn in_guild(mut self, guild_id: Snowflake) -> Self {
                self.guild_id = Some(guild_id);
                self
            }
        }
    )+};
}

in_guild!(Emoji, Integration, Member, Role, SoundboardSound);

impl InGuild for GuildScheduledEventSubscriber {
    fn in_guild(mut self, guild_id: Snowflake) -> Self {
        self.member = self.member.map(|member| member.in_guild(guild_id));
        self
    }
}

impl InGuild for AuditLog {
    fn in_guild(mut self, guild_id: Snowflake) -> Self {
        for entry in &mut self.entries {
            entry.guild_id = Some(guild_id);
        }
        self
    }
}

impl<T: InGuild> InGuild for Vec<T> {
    fn in_guild(self, guild_id: Snowflake) -> Self {
        self.into_iter()
            .map(|item| item.in_guild(guild_id))
            .collect()
    }
}

// Remembers the guild an object was fetched from.
pub(crate) trait SetGuild {
    fn set_guild(&mut self, guild: &Arc<Guild>);
}

macro_rules! set_guild {
    ($($model:ident),+) => {$(
        impl SetGuild for $model {
            fn set_guild(&mut self, guild: &Arc<Guild>) {
                self.guild = ParentGuild::new(guild.clone());
            }
        }
    )+};
}

set_guild!(
    AutoModerationRule,
    Emoji,
    GuildScheduledEvent,
    Integration,
    Member,
    Role,
    SoundboardSound,
    Sticker,
    Webhook
);

impl SetGuild for Channel {
    fn set_guild(&mut self, guild: &Arc<Guild>) {
        self.data_mut().guild = ParentGuild::new(guild.clone());
    }
}

impl SetGuild for GuildScheduledEventSubscriber {
    fn set_guild(&mut self, guild: &Arc<Guild>) {
        if let Some(member) = &mut self.member {
            member.set_guild(guild);
        }
    }
}

impl SetGuild for AuditLog {
    fn set_guild(&mut self, guild: &Arc<Guild>) {
        for entry in &mut self.entries {
            entry.guild = ParentGuild::new(guild.clone());
        }
    }
}

impl<T: SetGuild> SetGuild for Vec<T> {
    fn set_guild(&mut self, guild: &Arc<Guild>) {
        self.iter_mut().for_each(|item| item.set_guild(guild));
    }
}
