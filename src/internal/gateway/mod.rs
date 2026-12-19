//! Gateway (websocket) layer, enabled by the `gateway` feature.
//!
//! * [`Intents`] choose which events are received.
//! * [`Event`] is everything a shard emits.
//! * [`Command`] is everything that can be sent (presence, voice state,
//!   member requests, ...).
//! * [`Shard`] runs one connection; `DiscordClient` runs all shards of a bot.

pub mod command;
pub mod event;
pub mod inflater;
pub mod intents;
pub mod opcode;
pub mod shard;

pub use command::{
    Command, GuildMemberRequest, Identify, IdentifyProperties, MAX_PAYLOAD_SIZE,
    RequestChannelInfo, RequestGuildMembers, RequestSoundboardSounds, Resume, UpdatePresence,
    UpdateVoiceState,
};
pub use event::*;
pub use intents::Intents;
pub use opcode::{CloseCode, OpCode};
pub use shard::{IdentifyQueue, Shard, ShardConfig, ShardHandle, ShardStage};

use crate::internal::models::Snowflake;

/// The gateway URL used when it cannot be fetched from the API.
pub const DEFAULT_GATEWAY_URL: &str = "wss://gateway.discord.gg";

/// Returns the ID of the shard that receives the events of a guild, which is ``(guild_id >> 22) %
/// num_shards``.
pub fn shard_for_guild(guild_id: Snowflake, num_shards: u32) -> u32 {
    ((guild_id.0 >> 22) % u64::from(num_shards.max(1))) as u32
}

/// Returns a random integer. It is not suitable for cryptography.
pub(crate) fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    hasher.write_u64(nanos);
    hasher.finish()
}

/// Returns a random number from 0 up to, but not including, 1.
pub(crate) fn random_unit() -> f64 {
    (random_u64() >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks sharding formula.
    #[test]
    fn sharding_formula() {
        // 41771983423143937 >> 22 = 9959267186 (example guild ID from the docs)
        assert_eq!(shard_for_guild(Snowflake(41771983423143937), 1), 0);
        assert_eq!(
            shard_for_guild(Snowflake(41771983423143937), 2),
            ((41771983423143937u64 >> 22) % 2) as u32
        );
        let r = random_unit();
        assert!((0.0..1.0).contains(&r));
    }
}
