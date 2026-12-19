//! Permission bitset (Topics > Permissions > Bitwise Permission Flags).

use crate::internal::macros::attachable;
use crate::internal::macros::flags;
use macro_rules_attribute::apply;

flags! {
    /// The permissions of a role, member or overwrite. Discord sends this value as a string.
    pub struct Permissions: u64 as string {
        /// Allows creating invites.
        const CREATE_INSTANT_INVITE = 1 << 0;
        /// Allows kicking members.
        const KICK_MEMBERS = 1 << 1;
        /// Allows banning members.
        const BAN_MEMBERS = 1 << 2;
        /// Grants every permission and bypasses channel permission overwrites.
        const ADMINISTRATOR = 1 << 3;
        /// Allows creating, editing and deleting channels.
        const MANAGE_CHANNELS = 1 << 4;
        /// Allows editing the guild's settings.
        const MANAGE_GUILD = 1 << 5;
        /// Allows adding new reactions to messages. Reacting with an existing emoji does not
        /// require this permission.
        const ADD_REACTIONS = 1 << 6;
        /// Allows viewing the guild's audit log.
        const VIEW_AUDIT_LOG = 1 << 7;
        /// Allows using priority speaker in voice channels.
        const PRIORITY_SPEAKER = 1 << 8;
        /// Allows streaming video in voice channels.
        const STREAM = 1 << 9;
        /// Allows viewing channels, which includes reading messages in text channels and
        /// joining voice channels.
        const VIEW_CHANNEL = 1 << 10;
        /// Allows sending messages in channels and creating posts in forums. It does not allow
        /// sending messages in threads.
        const SEND_MESSAGES = 1 << 11;
        /// Allows sending text-to-speech messages.
        const SEND_TTS_MESSAGES = 1 << 12;
        /// Allows deleting the messages of other users.
        const MANAGE_MESSAGES = 1 << 13;
        /// Allows links to show an embedded preview.
        const EMBED_LINKS = 1 << 14;
        /// Allows uploading files.
        const ATTACH_FILES = 1 << 15;
        /// Allows reading messages that were sent earlier.
        const READ_MESSAGE_HISTORY = 1 << 16;
        /// Allows using ``@everyone`` and ``@here``, and mentioning every role.
        const MENTION_EVERYONE = 1 << 17;
        /// Allows using custom emojis from other guilds.
        const USE_EXTERNAL_EMOJIS = 1 << 18;
        /// Allows viewing the guild's insights.
        const VIEW_GUILD_INSIGHTS = 1 << 19;
        /// Allows joining voice channels.
        const CONNECT = 1 << 20;
        /// Allows speaking in voice channels.
        const SPEAK = 1 << 21;
        /// Allows muting other members in voice channels.
        const MUTE_MEMBERS = 1 << 22;
        /// Allows deafening other members in voice channels.
        const DEAFEN_MEMBERS = 1 << 23;
        /// Allows moving members between voice channels.
        const MOVE_MEMBERS = 1 << 24;
        /// Allows using voice activity detection. Members without this permission must use
        /// push-to-talk.
        const USE_VAD = 1 << 25;
        /// Allows members to change their own nickname.
        const CHANGE_NICKNAME = 1 << 26;
        /// Allows changing the nicknames of other members.
        const MANAGE_NICKNAMES = 1 << 27;
        /// Allows creating, editing and deleting roles lower than the member's highest role,
        /// and editing channel permissions.
        const MANAGE_ROLES = 1 << 28;
        /// Allows creating, editing and deleting webhooks.
        const MANAGE_WEBHOOKS = 1 << 29;
        /// Allows editing and deleting emojis, stickers and soundboard sounds created by any
        /// user.
        const MANAGE_GUILD_EXPRESSIONS = 1 << 30;
        /// Allows using application commands.
        const USE_APPLICATION_COMMANDS = 1 << 31;
        /// Allows requesting to speak in stage channels.
        const REQUEST_TO_SPEAK = 1 << 32;
        /// Allows editing and deleting scheduled events created by any user.
        const MANAGE_EVENTS = 1 << 33;
        /// Allows editing and deleting threads, and viewing every private thread.
        const MANAGE_THREADS = 1 << 34;
        /// Allows creating public and announcement threads.
        const CREATE_PUBLIC_THREADS = 1 << 35;
        /// Allows creating private threads.
        const CREATE_PRIVATE_THREADS = 1 << 36;
        /// Allows using stickers from other guilds.
        const USE_EXTERNAL_STICKERS = 1 << 37;
        /// Allows sending messages in threads.
        const SEND_MESSAGES_IN_THREADS = 1 << 38;
        /// Allows using activities.
        const USE_EMBEDDED_ACTIVITIES = 1 << 39;
        /// Allows timing out members.
        const MODERATE_MEMBERS = 1 << 40;
        /// Allows viewing role subscription insights.
        const VIEW_CREATOR_MONETIZATION_ANALYTICS = 1 << 41;
        /// Allows using the soundboard in voice channels.
        const USE_SOUNDBOARD = 1 << 42;
        /// Allows creating emojis, stickers and soundboard sounds, and editing and deleting
        /// those created by the same user.
        const CREATE_GUILD_EXPRESSIONS = 1 << 43;
        /// Allows creating scheduled events, and editing and deleting those created by the same
        /// user.
        const CREATE_EVENTS = 1 << 44;
        /// Allows using soundboard sounds from other guilds.
        const USE_EXTERNAL_SOUNDS = 1 << 45;
        /// Allows sending voice messages.
        const SEND_VOICE_MESSAGES = 1 << 46;
        /// Allows setting the status of voice channels.
        const SET_VOICE_CHANNEL_STATUS = 1 << 48;
        /// Allows sending polls.
        const SEND_POLLS = 1 << 49;
        /// Allows user-installed apps to send public responses. Without this permission, their
        /// responses are ephemeral.
        const USE_EXTERNAL_APPS = 1 << 50;
        /// Allows pinning and unpinning messages.
        const PIN_MESSAGES = 1 << 51;
        /// Allows sending messages without being affected by slowmode.
        const BYPASS_SLOWMODE = 1 << 52;
    }
}

/// The computed permissions returned by Discord.
#[apply(attachable)]
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PermissionsResponse {
    /// The computed permissions.
    pub permissions: Permissions,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks permissions roundtrip as string.
    #[test]
    fn permissions_roundtrip_as_string() {
        let p: Permissions = serde_json::from_str("\"66321471\"").unwrap();
        assert!(p.contains(Permissions::SEND_MESSAGES));
        assert_eq!(serde_json::to_string(&p).unwrap(), "\"66321471\"");
        assert_eq!(Permissions::BYPASS_SLOWMODE.bits(), 0x0010_0000_0000_0000);
    }
}
