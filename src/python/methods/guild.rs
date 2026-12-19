//! The Python methods of guilds.

use pyo3::prelude::*;

use crate::internal::http::OverwriteRequest;
use crate::internal::models::{
    ChannelType, DefaultMessageNotificationLevel, ExplicitContentFilterLevel, Guild, Permissions,
    RoleColors, Snowflake, SystemChannelFlags, VerificationLevel,
};
use crate::python::convert::{Json, awaitable, json};
use crate::python::stubs::stubs;

/// Declares Python methods that call a method of the guild without any parameters.
macro_rules! simple {
    ($($(#[$doc:meta])* $py:literal => $fn:ident / $rust:ident;)*) => {
        #[pymethods]
        impl Guild {
            $(
                $(#[$doc])*
                #[pyo3(name = $py)]
                fn $fn<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
                    let guild = self.clone();
                    awaitable(py, async move { guild.$rust().await })
                }
            )*
        }
    };
}

simple! {
    /// |coro|
    ///
    /// Fetches the guild again.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the guild failed.
    ///
    /// Returns
    /// --------
    /// :class:`Guild`
    ///     The guild with up-to-date data.
    "refresh" => py_refresh / refresh;
    /// |coro|
    ///
    /// Fetches the preview of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the preview failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildPreview`
    ///     The guild's preview.
    "fetch_preview" => py_fetch_preview / preview;
    /// |coro|
    ///
    /// Leaves the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Leaving the guild failed.
    "leave" => py_leave / leave;
    /// |coro|
    ///
    /// Fetches the client's own member in the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The client's member.
    "fetch_me" => py_fetch_me / me;
    /// |coro|
    ///
    /// Fetches every member of the guild.
    /// This requires the guild members intent and makes multiple requests for large guilds.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the members failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Member`]
    ///     The members of the guild.
    "fetch_all_members" => py_fetch_all_members / members;
    /// |coro|
    ///
    /// Fetches the channels of the guild. Threads are not included.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the channels failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Channel`]
    ///     The channels of the guild.
    "fetch_channels" => py_fetch_channels / channels;
    /// |coro|
    ///
    /// Fetches the active threads of the guild that are visible to the client.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the threads failed.
    ///
    /// Returns
    /// --------
    /// :class:`ThreadList`
    ///     The active threads.
    "fetch_active_threads" => py_fetch_active_threads / active_threads;
    /// |coro|
    ///
    /// Fetches the roles of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the roles failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Role`]
    ///     The roles of the guild.
    "fetch_roles" => py_fetch_roles / roles;
    /// |coro|
    ///
    /// Fetches the number of members each role has.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the member counts failed.
    ///
    /// Returns
    /// --------
    /// dict[:class:`int`, :class:`int`]
    ///     The number of members, mapped by the ID of the role.
    "fetch_role_member_counts" => py_fetch_role_member_counts / role_member_counts;
    /// |coro|
    ///
    /// Fetches the custom emojis of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the emojis failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Emoji`]
    ///     The emojis of the guild.
    "fetch_emojis" => py_fetch_emojis / emojis;
    /// |coro|
    ///
    /// Fetches the custom stickers of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the stickers failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Sticker`]
    ///     The stickers of the guild.
    "fetch_stickers" => py_fetch_stickers / stickers;
    /// |coro|
    ///
    /// Fetches the active invites of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the invites failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Invite`]
    ///     The invites of the guild.
    "fetch_invites" => py_fetch_invites / invites;
    /// |coro|
    ///
    /// Fetches the webhooks of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the webhooks failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Webhook`]
    ///     The webhooks of the guild.
    "fetch_webhooks" => py_fetch_webhooks / webhooks;
    /// |coro|
    ///
    /// Fetches the voice regions available to the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the voice regions failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`VoiceRegion`]
    ///     The available voice regions.
    "fetch_voice_regions" => py_fetch_voice_regions / voice_regions;
}

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Fetches a member of the guild.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The requested member.
    #[pyo3(name = "fetch_member")]
    fn py_fetch_member<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move { guild.fetch_member(user_id).await })
    }

    /// |coro|
    ///
    /// Fetches the ban of a user.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the ban failed, for example because the user is not banned.
    ///
    /// Returns
    /// --------
    /// :class:`Ban`
    ///     The ban of the user.
    #[pyo3(name = "fetch_ban")]
    fn py_fetch_ban<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move { guild.fetch_ban(user_id).await })
    }

    /// |coro|
    ///
    /// Fetches the voice state of a member.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the voice state failed, for example because the member is not in a
    ///     voice channel.
    ///
    /// Returns
    /// --------
    /// :class:`VoiceState`
    ///     The voice state of the member.
    #[pyo3(name = "fetch_voice_state")]
    fn py_fetch_voice_state<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move { guild.voice_state(user_id).await })
    }

    /// |coro|
    ///
    /// Fetches a role of the guild.
    ///
    /// Parameters
    /// -----------
    /// role_id: :class:`SnowflakeLike`
    ///     The ID of the role.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the role failed.
    ///
    /// Returns
    /// --------
    /// :class:`Role`
    ///     The requested role.
    #[pyo3(name = "fetch_role")]
    fn py_fetch_role<'py>(
        &self,
        py: Python<'py>,
        role_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move { guild.fetch_role(role_id).await })
    }

    /// |coro|
    ///
    /// Fetches a custom emoji of the guild.
    ///
    /// Parameters
    /// -----------
    /// emoji_id: :class:`SnowflakeLike`
    ///     The ID of the emoji.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the emoji failed.
    ///
    /// Returns
    /// --------
    /// :class:`Emoji`
    ///     The requested emoji.
    #[pyo3(name = "fetch_emoji")]
    fn py_fetch_emoji<'py>(
        &self,
        py: Python<'py>,
        emoji_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move { guild.fetch_emoji(emoji_id).await })
    }

    /// |coro|
    ///
    /// Fetches a page of members of the guild. This requires the guild members intent.
    ///
    /// Parameters
    /// -----------
    /// limit: :class:`int` | :data:`None`
    ///     The number of members to fetch, up to 1000.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch members whose ID comes after this one.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the members failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Member`]
    ///     The members that were found.
    #[pyo3(name = "fetch_members", signature = (*, limit = None, after = None))]
    fn py_fetch_members<'py>(
        &self,
        py: Python<'py>,
        limit: Option<u16>,
        after: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .fetch_members()
                .maybe_limit(limit)
                .maybe_after(after)
                .await
        })
    }

    /// |coro|
    ///
    /// Searches for members whose username or nickname starts with the given text.
    ///
    /// Parameters
    /// -----------
    /// query: :class:`str`
    ///     The text to search for.
    /// limit: :class:`int` | :data:`None`
    ///     The maximum number of members to return, up to 1000.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Searching for members failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Member`]
    ///     The members that were found.
    #[pyo3(name = "search_members", signature = (query, *, limit = None))]
    fn py_search_members<'py>(
        &self,
        py: Python<'py>,
        query: String,
        limit: Option<u16>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild.search_members(query).maybe_limit(limit).await
        })
    }

    /// |coro|
    ///
    /// Edits the guild.
    /// Only the given parameters are changed. Images are given as data URIs.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The new name.
    /// description: :class:`str` | :data:`None`
    ///     The new description.
    /// verification_level: :class:`VerificationLevel` | :class:`int` | :data:`None`
    ///     The new verification level.
    /// default_message_notifications: :class:`DefaultMessageNotificationLevel` | :class:`int` | :data:`None`
    ///     The new default notification level.
    /// explicit_content_filter: :class:`ExplicitContentFilterLevel` | :class:`int` | :data:`None`
    ///     The new explicit content filter.
    /// afk_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the new AFK channel.
    /// afk_timeout: :class:`int` | :data:`None`
    ///     The number of seconds after which inactive members are moved to the AFK channel.
    /// icon: :class:`str` | :data:`None`
    ///     The new icon.
    /// banner: :class:`str` | :data:`None`
    ///     The new banner.
    /// splash: :class:`str` | :data:`None`
    ///     The new invite splash.
    /// system_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel where system messages are sent.
    /// system_channel_flags: :class:`SystemChannelFlags` | :class:`int` | :data:`None`
    ///     The notifications to turn off in the system channel.
    /// rules_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel that displays the guild's rules.
    /// public_updates_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel that receives community updates from Discord.
    /// safety_alerts_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel that receives safety alerts from Discord.
    /// preferred_locale: :class:`str` | :data:`None`
    ///     The new preferred locale.
    /// features: Sequence[:class:`str`] | :data:`None`
    ///     The new features of the guild.
    /// premium_progress_bar_enabled: :class:`bool` | :data:`None`
    ///     Whether the boost progress bar is displayed.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the guild failed.
    ///
    /// Returns
    /// --------
    /// :class:`Guild`
    ///     The edited guild.
    #[pyo3(name = "edit", signature = (*, name = None, description = None, verification_level = None, default_message_notifications = None, explicit_content_filter = None, afk_channel_id = None, afk_timeout = None, icon = None, banner = None, splash = None, system_channel_id = None, system_channel_flags = None, rules_channel_id = None, public_updates_channel_id = None, safety_alerts_channel_id = None, preferred_locale = None, features = None, premium_progress_bar_enabled = None, reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Option<String>,
        description: Option<String>,
        verification_level: Option<VerificationLevel>,
        default_message_notifications: Option<DefaultMessageNotificationLevel>,
        explicit_content_filter: Option<ExplicitContentFilterLevel>,
        afk_channel_id: Option<Snowflake>,
        afk_timeout: Option<u32>,
        icon: Option<String>,
        banner: Option<String>,
        splash: Option<String>,
        system_channel_id: Option<Snowflake>,
        system_channel_flags: Option<SystemChannelFlags>,
        rules_channel_id: Option<Snowflake>,
        public_updates_channel_id: Option<Snowflake>,
        safety_alerts_channel_id: Option<Snowflake>,
        preferred_locale: Option<String>,
        features: Option<Vec<String>>,
        premium_progress_bar_enabled: Option<bool>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .edit()
                .maybe_name(name)
                .maybe_description(description)
                .maybe_verification_level(verification_level)
                .maybe_default_message_notifications(default_message_notifications)
                .maybe_explicit_content_filter(explicit_content_filter)
                .maybe_afk_channel_id(afk_channel_id)
                .maybe_afk_timeout(afk_timeout)
                .maybe_icon(icon)
                .maybe_banner(banner)
                .maybe_splash(splash)
                .maybe_system_channel_id(system_channel_id)
                .maybe_system_channel_flags(system_channel_flags)
                .maybe_rules_channel_id(rules_channel_id)
                .maybe_public_updates_channel_id(public_updates_channel_id)
                .maybe_safety_alerts_channel_id(safety_alerts_channel_id)
                .maybe_preferred_locale(preferred_locale)
                .maybe_features(features)
                .maybe_premium_progress_bar_enabled(premium_progress_bar_enabled)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Edits the client's own member in the guild.
    /// Only the given parameters are changed. Images are given as data URIs.
    ///
    /// Parameters
    /// -----------
    /// nick: :class:`str` | :data:`None`
    ///     The new nickname.
    /// avatar: :class:`str` | :data:`None`
    ///     The new guild avatar.
    /// banner: :class:`str` | :data:`None`
    ///     The new guild banner.
    /// bio: :class:`str` | :data:`None`
    ///     The new guild bio.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the member failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member`
    ///     The edited member.
    #[pyo3(name = "edit_me", signature = (*, nick = None, avatar = None, banner = None, bio = None, reason = None))]
    fn py_edit_me<'py>(
        &self,
        py: Python<'py>,
        nick: Option<String>,
        avatar: Option<String>,
        banner: Option<String>,
        bio: Option<String>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .edit_me()
                .maybe_nick(nick)
                .maybe_avatar(avatar)
                .maybe_banner(banner)
                .maybe_bio(bio)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Creates a channel in the guild.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the channel.
    /// kind: :class:`ChannelType` | :class:`int`
    ///     The type of the channel.
    /// topic: :class:`str` | :data:`None`
    ///     The topic of the channel.
    /// parent_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the category to create the channel in.
    /// position: :class:`int` | :data:`None`
    ///     The position of the channel in the channel list.
    /// nsfw: :class:`bool` | :data:`None`
    ///     Whether the channel is age-restricted.
    /// bitrate: :class:`int` | :data:`None`
    ///     The bitrate of the voice channel, in bits per second.
    /// user_limit: :class:`int` | :data:`None`
    ///     The maximum number of users in the voice channel.
    /// rate_limit_per_user: :class:`int` | :data:`None`
    ///     The number of seconds a user has to wait between messages.
    /// permission_overwrites: Sequence[:class:`PermissionOverwrite` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The permission overwrites of the channel.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the channel failed.
    ///
    /// Returns
    /// --------
    /// :class:`Channel`
    ///     The created channel.
    #[pyo3(name = "create_channel", signature = (name, kind = ChannelType::GuildText, *, topic = None, parent_id = None, position = None, nsfw = None, bitrate = None, user_limit = None, rate_limit_per_user = None, permission_overwrites = None, reason = None))]
    fn py_create_channel<'py>(
        &self,
        py: Python<'py>,
        name: String,
        kind: ChannelType,
        topic: Option<String>,
        parent_id: Option<Snowflake>,
        position: Option<i64>,
        nsfw: Option<bool>,
        bitrate: Option<u32>,
        user_limit: Option<u32>,
        rate_limit_per_user: Option<u32>,
        permission_overwrites: Option<Json<Vec<OverwriteRequest>>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .create_channel(name, kind)
                .maybe_topic(topic)
                .maybe_parent_id(parent_id)
                .maybe_position(position)
                .maybe_nsfw(nsfw)
                .maybe_bitrate(bitrate)
                .maybe_user_limit(user_limit)
                .maybe_rate_limit_per_user(rate_limit_per_user)
                .maybe_permission_overwrites(json(permission_overwrites))
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Creates a role in the guild.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The name of the role.
    /// permissions: :class:`Permissions` | :class:`int` | :data:`None`
    ///     The permissions of the role.
    /// colors: :class:`RoleColors` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The colours of the role.
    /// hoist: :class:`bool` | :data:`None`
    ///     Whether the role is displayed separately in the member list.
    /// mentionable: :class:`bool` | :data:`None`
    ///     Whether the role can be mentioned by anyone.
    /// icon: :class:`str` | :data:`None`
    ///     The icon of the role, as a data URI.
    /// unicode_emoji: :class:`str` | :data:`None`
    ///     The Unicode emoji shown as the role's icon.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the role failed.
    ///
    /// Returns
    /// --------
    /// :class:`Role`
    ///     The created role.
    #[pyo3(name = "create_role", signature = (*, name = None, permissions = None, colors = None, hoist = None, mentionable = None, icon = None, unicode_emoji = None, reason = None))]
    fn py_create_role<'py>(
        &self,
        py: Python<'py>,
        name: Option<String>,
        permissions: Option<Permissions>,
        colors: Option<Json<RoleColors>>,
        hoist: Option<bool>,
        mentionable: Option<bool>,
        icon: Option<String>,
        unicode_emoji: Option<String>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .create_role()
                .maybe_name(name)
                .maybe_permissions(permissions)
                .maybe_colors(json(colors))
                .maybe_hoist(hoist)
                .maybe_mentionable(mentionable)
                .maybe_icon(icon)
                .maybe_unicode_emoji(unicode_emoji)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Creates a custom emoji in the guild.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the emoji.
    /// image: :class:`str`
    ///     The image of the emoji, as a data URI.
    /// roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the roles that can use the emoji.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the emoji failed.
    ///
    /// Returns
    /// --------
    /// :class:`Emoji`
    ///     The created emoji.
    #[pyo3(name = "create_emoji", signature = (name, image, *, roles = None, reason = None))]
    fn py_create_emoji<'py>(
        &self,
        py: Python<'py>,
        name: String,
        image: String,
        roles: Option<Vec<Snowflake>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .create_emoji(name, image)
                .maybe_roles(roles)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Bans a user from the guild.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// delete_message_seconds: :class:`int` | :data:`None`
    ///     The number of seconds of messages to delete from the user, up to 604800 (7
    ///     days).
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Banning the user failed.
    #[pyo3(name = "ban", signature = (user_id, *, delete_message_seconds = None, reason = None))]
    fn py_ban<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        delete_message_seconds: Option<u32>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .ban(user_id)
                .maybe_delete_message_seconds(delete_message_seconds)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Bans multiple users from the guild.
    ///
    /// Parameters
    /// -----------
    /// user_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the users to ban, up to 200.
    /// delete_message_seconds: :class:`int` | :data:`None`
    ///     The number of seconds of messages to delete from the users, up to 604800 (7
    ///     days).
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Banning the users failed.
    ///
    /// Returns
    /// --------
    /// :class:`BulkBanResponse`
    ///     The users that were and were not banned.
    #[pyo3(name = "bulk_ban", signature = (user_ids, *, delete_message_seconds = None, reason = None))]
    fn py_bulk_ban<'py>(
        &self,
        py: Python<'py>,
        user_ids: Vec<Snowflake>,
        delete_message_seconds: Option<u32>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .bulk_ban(user_ids)
                .maybe_delete_message_seconds(delete_message_seconds)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Unbans a user from the guild.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Unbanning the user failed.
    #[pyo3(name = "unban", signature = (user_id, *, reason = None))]
    fn py_unban<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild.unban(user_id).maybe_reason(reason).await
        })
    }

    /// |coro|
    ///
    /// Kicks a member from the guild.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Kicking the member failed.
    #[pyo3(name = "kick", signature = (user_id, *, reason = None))]
    fn py_kick<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(
            py,
            async move { guild.kick(user_id).maybe_reason(reason).await },
        )
    }

    /// |coro|
    ///
    /// Fetches a page of bans of the guild.
    ///
    /// Parameters
    /// -----------
    /// limit: :class:`int` | :data:`None`
    ///     The number of bans to fetch, up to 1000.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch bans of users whose ID comes before this one.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     Fetch bans of users whose ID comes after this one.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the bans failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Ban`]
    ///     The bans that were found.
    #[pyo3(name = "fetch_bans", signature = (*, limit = None, before = None, after = None))]
    fn py_fetch_bans<'py>(
        &self,
        py: Python<'py>,
        limit: Option<u16>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .bans()
                .maybe_limit(limit)
                .maybe_before(before)
                .maybe_after(after)
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the number of members that would be removed by a prune.
    ///
    /// Parameters
    /// -----------
    /// days: :class:`int` | :data:`None`
    ///     The number of days a member must have been inactive for, up to 30.
    /// include_roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of roles to include. Members with other roles are never pruned.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the prune count failed.
    ///
    /// Returns
    /// --------
    /// :class:`PruneCount`
    ///     The number of members that would be removed.
    #[pyo3(name = "prune_count", signature = (*, days = None, include_roles = None))]
    fn py_prune_count<'py>(
        &self,
        py: Python<'py>,
        days: Option<u8>,
        include_roles: Option<Vec<Snowflake>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .prune_count()
                .maybe_days(days)
                .maybe_include_roles(include_roles)
                .await
        })
    }

    /// |coro|
    ///
    /// Removes inactive members from the guild.
    ///
    /// Parameters
    /// -----------
    /// days: :class:`int`
    ///     The number of days a member must have been inactive for, up to 30.
    /// compute_prune_count: :class:`bool`
    ///     Whether to return the number of removed members. This is discouraged for large
    ///     guilds.
    /// include_roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of roles to include. Members with other roles are never pruned.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Pruning the members failed.
    ///
    /// Returns
    /// --------
    /// :class:`PruneCount`
    ///     The number of members that were removed.
    #[pyo3(name = "prune", signature = (*, days = 7, compute_prune_count = true, include_roles = None, reason = None))]
    fn py_prune<'py>(
        &self,
        py: Python<'py>,
        days: u8,
        compute_prune_count: bool,
        include_roles: Option<Vec<Snowflake>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .prune()
                .days(days)
                .compute_prune_count(compute_prune_count)
                .maybe_include_roles(include_roles)
                .maybe_reason(reason)
                .await
        })
    }
}

stubs! {
    "Guild" => r#"
    async def refresh(self) -> Guild: ...
    async def fetch_preview(self) -> GuildPreview: ...
    async def leave(self) -> None: ...
    async def fetch_me(self) -> Member: ...
    async def fetch_all_members(self) -> list[Member]: ...
    async def fetch_channels(self) -> list[Channel]: ...
    async def fetch_active_threads(self) -> ThreadList: ...
    async def fetch_roles(self) -> list[Role]: ...
    async def fetch_role_member_counts(self) -> dict[int, int]: ...
    async def fetch_emojis(self) -> list[Emoji]: ...
    async def fetch_stickers(self) -> list[Sticker]: ...
    async def fetch_invites(self) -> list[Invite]: ...
    async def fetch_webhooks(self) -> list[Webhook]: ...
    async def fetch_voice_regions(self) -> list[VoiceRegion]: ...
    async def fetch_member(self, user_id: SnowflakeLike) -> Member: ...
    async def fetch_ban(self, user_id: SnowflakeLike) -> Ban: ...
    async def fetch_voice_state(self, user_id: SnowflakeLike) -> VoiceState: ...
    async def fetch_role(self, role_id: SnowflakeLike) -> Role: ...
    async def fetch_emoji(self, emoji_id: SnowflakeLike) -> Emoji: ...
    async def fetch_members(self, *, limit: int | None = None, after: SnowflakeLike | None = None) -> list[Member]: ...
    async def search_members(self, query: str, *, limit: int | None = None) -> list[Member]: ...
    async def edit(
        self,
        *,
        name: str | None = None,
        description: str | None = None,
        verification_level: VerificationLevel | int | None = None,
        default_message_notifications: DefaultMessageNotificationLevel | int | None = None,
        explicit_content_filter: ExplicitContentFilterLevel | int | None = None,
        afk_channel_id: SnowflakeLike | None = None,
        afk_timeout: int | None = None,
        icon: str | None = None,
        banner: str | None = None,
        splash: str | None = None,
        system_channel_id: SnowflakeLike | None = None,
        system_channel_flags: SystemChannelFlags | int | None = None,
        rules_channel_id: SnowflakeLike | None = None,
        public_updates_channel_id: SnowflakeLike | None = None,
        safety_alerts_channel_id: SnowflakeLike | None = None,
        preferred_locale: str | None = None,
        features: Sequence[str] | None = None,
        premium_progress_bar_enabled: bool | None = None,
        reason: str | None = None,
    ) -> Guild: ...
    async def edit_me(self, *, nick: str | None = None, avatar: str | None = None, banner: str | None = None, bio: str | None = None, reason: str | None = None) -> Member: ...
    async def create_channel(
        self,
        name: str,
        kind: ChannelType | int = ...,
        *,
        topic: str | None = None,
        parent_id: SnowflakeLike | None = None,
        position: int | None = None,
        nsfw: bool | None = None,
        bitrate: int | None = None,
        user_limit: int | None = None,
        rate_limit_per_user: int | None = None,
        permission_overwrites: Sequence[PermissionOverwrite | Mapping[str, Any]] | None = None,
        reason: str | None = None,
    ) -> Channel: ...
    async def create_role(
        self,
        *,
        name: str | None = None,
        permissions: Permissions | int | None = None,
        colors: RoleColors | Mapping[str, Any] | None = None,
        hoist: bool | None = None,
        mentionable: bool | None = None,
        icon: str | None = None,
        unicode_emoji: str | None = None,
        reason: str | None = None,
    ) -> Role: ...
    async def create_emoji(self, name: str, image: str, *, roles: Sequence[SnowflakeLike] | None = None, reason: str | None = None) -> Emoji: ...
    async def ban(self, user_id: SnowflakeLike, *, delete_message_seconds: int | None = None, reason: str | None = None) -> None: ...
    async def bulk_ban(self, user_ids: Sequence[SnowflakeLike], *, delete_message_seconds: int | None = None, reason: str | None = None) -> BulkBanResponse: ...
    async def unban(self, user_id: SnowflakeLike, *, reason: str | None = None) -> None: ...
    async def kick(self, user_id: SnowflakeLike, *, reason: str | None = None) -> None: ...
    async def fetch_bans(self, *, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None) -> list[Ban]: ...
    async def prune_count(self, *, days: int | None = None, include_roles: Sequence[SnowflakeLike] | None = None) -> PruneCount: ...
    async def prune(self, *, days: int = 7, compute_prune_count: bool = True, include_roles: Sequence[SnowflakeLike] | None = None, reason: str | None = None) -> PruneCount: ...
"#
}
