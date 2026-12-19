//! Gateway Intents.

use crate::internal::macros::flags;

flags! {
    /// The groups of events the gateway sends to the client. Events that are not tied to an
    /// intent are always sent.
    ///
    /// ``GUILD_MEMBERS``, ``GUILD_PRESENCES`` and ``MESSAGE_CONTENT`` are privileged. They must
    /// be enabled in the Developer Portal, and approved for verified apps, or the connection is
    /// closed with code 4014.
    pub struct Intents: u64 as int {
        /// Events for guilds, roles, channels, threads, stage instances and voice channel
        /// statuses.
        const GUILDS = 1 << 0;
        /// Events for members joining, leaving and being updated, and for thread membership
        /// changes. This intent is privileged.
        const GUILD_MEMBERS = 1 << 1;
        /// Events for audit log entries and bans.
        const GUILD_MODERATION = 1 << 2;
        /// Events for emojis, stickers and soundboard sounds.
        const GUILD_EXPRESSIONS = 1 << 3;
        /// Events for integrations being created, updated or deleted.
        const GUILD_INTEGRATIONS = 1 << 4;
        /// Events for changes to the webhooks of a channel.
        const GUILD_WEBHOOKS = 1 << 5;
        /// Events for invites being created or deleted.
        const GUILD_INVITES = 1 << 6;
        /// Events for voice state changes and voice channel effects. This intent is required to
        /// connect to voice.
        const GUILD_VOICE_STATES = 1 << 7;
        /// Events for changes to a member's status or activities. This intent is privileged.
        const GUILD_PRESENCES = 1 << 8;
        /// Events for messages sent, edited or deleted in guild channels.
        const GUILD_MESSAGES = 1 << 9;
        /// Events for reactions added to or removed from guild messages.
        const GUILD_MESSAGE_REACTIONS = 1 << 10;
        /// Events for users who start typing in a guild channel.
        const GUILD_MESSAGE_TYPING = 1 << 11;
        /// Events for messages sent, edited or deleted in direct messages.
        const DIRECT_MESSAGES = 1 << 12;
        /// Events for reactions added to or removed from direct messages.
        const DIRECT_MESSAGE_REACTIONS = 1 << 13;
        /// Events for users who start typing in a direct message.
        const DIRECT_MESSAGE_TYPING = 1 << 14;
        /// Fills in the content, embeds, attachments, components and poll of messages that do
        /// not mention the bot. This intent is privileged.
        const MESSAGE_CONTENT = 1 << 15;
        /// Events for scheduled events and the users subscribed to them.
        const GUILD_SCHEDULED_EVENTS = 1 << 16;
        /// Events for auto moderation rules being created, updated or deleted.
        const AUTO_MODERATION_CONFIGURATION = 1 << 20;
        /// Events for actions taken by an auto moderation rule.
        const AUTO_MODERATION_EXECUTION = 1 << 21;
        /// Events for votes added to or removed from polls in guild channels.
        const GUILD_MESSAGE_POLLS = 1 << 24;
        /// Events for votes added to or removed from polls in direct messages.
        const DIRECT_MESSAGE_POLLS = 1 << 25;
    }
}

impl Intents {
    /// The privileged intents.
    pub const PRIVILEGED: Self = Self::GUILD_MEMBERS
        .union(Self::GUILD_PRESENCES)
        .union(Self::MESSAGE_CONTENT);

    /// Every intent that needs no Developer Portal toggle.
    pub const fn non_privileged() -> Self {
        Self::all().difference(Self::PRIVILEGED)
    }

    /// Whether any of the intents require privileged access.
    pub const fn is_privileged(self) -> bool {
        self.intersects(Self::PRIVILEGED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks identify example value.
    #[test]
    fn identify_example_value() {
        // The docs' identify example uses 513 = GUILDS | GUILD_MESSAGES.
        assert_eq!((Intents::GUILDS | Intents::GUILD_MESSAGES).bits(), 513);
        assert!(!Intents::non_privileged().is_privileged());
        assert_eq!(serde_json::to_string(&Intents::GUILDS).unwrap(), "1");
    }
}
