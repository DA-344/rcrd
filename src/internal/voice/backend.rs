//! What a client needs from a voice connection, so that it can be replaced.

use std::any::Any;

use futures_util::future::BoxFuture;

use super::{VoiceConnection, VoiceConnectionInfo};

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

    /// Called when Discord moves the connection to another voice server.
    fn server_changed(&self, info: &VoiceConnectionInfo);

    /// Called when the client is moved to another channel, or gets another voice session.
    fn channel_changed(&self, _info: &VoiceConnectionInfo) {}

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

    fn server_changed(&self, info: &VoiceConnectionInfo) {
        let _ = self.update_server(info.token.clone(), info.endpoint.clone());
    }

    fn disconnect(&self) -> BoxFuture<'static, ()> {
        self.disconnect();
        Box::pin(std::future::ready(()))
    }
}
