//! What a client needs from a voice connection, so that it can be replaced.

use std::any::Any;

use futures_util::future::BoxFuture;

use super::{VoiceConnection, VoiceConnectionInfo};
use crate::internal::gateway::VoiceServerUpdate;
use crate::internal::models::VoiceState;

/// A connection that a client keeps while it is in a voice channel.
///
/// [`VoiceConnection`] is the one of the library. Other implementations can give the
/// [`VoiceConnectionInfo`] to something else, such as a Lavalink server. They are used with
/// [`DiscordClient::join_voice_with`](crate::internal::DiscordClient::join_voice_with).
///
/// The methods are called while events are handled, so they must not block.
pub trait VoiceBackend: Any + Send + Sync {
    /// Returns the connection of the library, if this uses one.
    fn connection(&self) -> Option<&VoiceConnection> {
        None
    }

    /// Whether the connection ended and cannot be used anymore.
    fn is_closed(&self) -> bool {
        false
    }

    /// Called for every voice server update that is received after connecting. `info` is the
    /// current state of the connection, which includes the update.
    ///
    /// The update has no endpoint if the voice server is not available anymore. Another update
    /// follows when there is a new one.
    fn server_updated(&self, update: &VoiceServerUpdate, info: &VoiceConnectionInfo);

    /// Called for every voice state of the client that is received after connecting, for example
    /// because it was moved to another channel or muted. `info` is the current state of the
    /// connection, which includes the update. [`Self::disconnect`] is called instead when the
    /// client leaves.
    fn state_updated(&self, _state: &VoiceState, _info: &VoiceConnectionInfo) {}

    /// Closes the connection, because the client left the voice channel. This has to start
    /// immediately. The future completes when the connection is closed.
    fn disconnect(&self) -> BoxFuture<'static, ()>;
}

impl VoiceBackend for VoiceConnection {
    fn connection(&self) -> Option<&VoiceConnection> {
        Some(self)
    }

    fn is_closed(&self) -> bool {
        self.is_closed()
    }

    fn server_updated(&self, update: &VoiceServerUpdate, _info: &VoiceConnectionInfo) {
        if let Some(endpoint) = &update.endpoint {
            let _ = self.update_server(update.token.clone(), endpoint.clone());
        }
    }

    fn state_updated(&self, state: &VoiceState, _info: &VoiceConnectionInfo) {
        self.set_deafened(state.deaf || state.self_deaf);
        let _ = self.update_state(state.channel_id, state.session_id.clone());
    }

    fn disconnect(&self) -> BoxFuture<'static, ()> {
        self.disconnect();
        Box::pin(std::future::ready(()))
    }
}
