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
mod channel;
mod command;
mod emoji;
mod guild;
mod interaction;
mod member;
mod message;
mod references;
mod role;
mod stage;
mod user;
mod webhook;

use crate::internal::models::{Channel, Emoji, Member, Role, Snowflake};

/// Sets the guild ID of objects that Discord sends without one.
pub(crate) trait InGuild {
    /// Sets the guild ID of the value and everything inside it.
    fn in_guild(self, guild_id: Snowflake) -> Self;
}

impl InGuild for Channel {
    /// Sets the guild ID of the value and everything inside it.
    fn in_guild(mut self, guild_id: Snowflake) -> Self {
        self.data_mut().guild_id.get_or_insert(guild_id);
        self
    }
}

impl InGuild for Member {
    /// Sets the guild ID of the value and everything inside it.
    fn in_guild(mut self, guild_id: Snowflake) -> Self {
        self.guild_id = Some(guild_id);
        self
    }
}

impl InGuild for Role {
    /// Sets the guild ID of the value and everything inside it.
    fn in_guild(mut self, guild_id: Snowflake) -> Self {
        self.guild_id = Some(guild_id);
        self
    }
}

impl InGuild for Emoji {
    /// Sets the guild ID of the value and everything inside it.
    fn in_guild(mut self, guild_id: Snowflake) -> Self {
        self.guild_id = Some(guild_id);
        self
    }
}

impl<T: InGuild> InGuild for Vec<T> {
    /// Sets the guild ID of the value and everything inside it.
    fn in_guild(self, guild_id: Snowflake) -> Self {
        self.into_iter()
            .map(|item| item.in_guild(guild_id))
            .collect()
    }
}
