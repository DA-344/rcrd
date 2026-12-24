//! The Python methods of guilds.

use pyo3::exceptions::{PyKeyError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3::{Borrowed, PyTypeInfo};
use serde_json::Value;

use crate::internal::http::{
    AddGuildMember, ChannelPosition, GetGuildJoinRequests, ModifyCurrentUserVoiceState,
    ModifyGuildWidget, ModifyOnboarding, ModifyWelcomeScreen, OverwriteRequest, RolePosition,
    SearchMessages,
};
use crate::internal::models::{
    ChannelType, DefaultMessageNotificationLevel, DefaultReaction, ExplicitContentFilterLevel,
    ForumLayoutType, ForumTag, ForumTagSetting, Guild, GuildJoinRequestStatus, GuildWidgetStyle,
    OnboardingMode, Permissions, RoleColors, Snowflake, SortOrderType, SystemChannelFlags,
    VerificationLevel, WelcomeScreenChannel,
};
use crate::python::convert::{Bytes, Json, Maybe, Unset, awaitable, json};
use crate::python::http::PyFile;
use crate::python::stubs::stubs;

// Reads the fields of a dictionary. A field that is not there is not changed, unlike one that is
// `None`.
struct Position<'py>(Bound<'py, PyDict>);

impl<'py> Position<'py> {
    fn new(value: Borrowed<'_, 'py, PyAny>, fields: &[&str]) -> PyResult<Self> {
        let dict = PyDict::type_object(value.py()).call1((value,))?;
        let dict = dict.cast_into::<PyDict>()?;
        for key in dict.keys() {
            let key: String = key.extract()?;
            if !fields.contains(&&*key) {
                return Err(PyValueError::new_err(format!(
                    "unknown field {key:?}, expected one of {fields:?}"
                )));
            }
        }
        Ok(Self(dict))
    }

    fn id(&self) -> PyResult<Snowflake> {
        let id = self.0.get_item("id")?;
        id.ok_or_else(|| PyKeyError::new_err("id"))?.extract()
    }

    fn get<T: for<'a> FromPyObject<'a, 'py, Error = PyErr>>(
        &self,
        field: &str,
    ) -> PyResult<Option<Option<T>>> {
        match self.0.get_item(field)? {
            None => Ok(None),
            Some(value) if value.is_instance_of::<Unset>() => Ok(None),
            Some(value) if value.is_none() => Ok(Some(None)),
            Some(value) => value.extract().map(|value| Some(Some(value))),
        }
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for ChannelPosition {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let fields = Position::new(obj, &["id", "position", "parent_id", "lock_permissions"])?;
        Ok(Self {
            id: fields.id()?,
            position: fields.get("position")?,
            lock_permissions: fields.get("lock_permissions")?,
            parent_id: fields.get("parent_id")?,
        })
    }
}

impl<'a, 'py> FromPyObject<'a, 'py> for RolePosition {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let fields = Position::new(obj, &["id", "position"])?;
        Ok(Self {
            id: fields.id()?,
            position: fields.get("position")?,
        })
    }
}

fn now(py: Python<'_>) -> PyResult<String> {
    let datetime = py.import("datetime")?;
    let utc = datetime.getattr("UTC")?;
    let now = datetime.getattr("datetime")?.call_method1("now", (utc,))?;
    now.call_method0("isoformat")?.extract()
}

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
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    /// Images are given as data URIs.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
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
    /// afk_timeout: :class:`int`
    ///     The number of seconds after which inactive members are moved to the AFK channel.
    /// icon: :class:`str` | :data:`None`
    ///     The new icon.
    /// banner: :class:`str` | :data:`None`
    ///     The new banner.
    /// splash: :class:`str` | :data:`None`
    ///     The new invite splash.
    /// system_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel where system messages are sent.
    /// system_channel_flags: :class:`SystemChannelFlags` | :class:`int`
    ///     The notifications to turn off in the system channel.
    /// rules_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel that displays the guild's rules.
    /// public_updates_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel that receives community updates from Discord.
    /// safety_alerts_channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel that receives safety alerts from Discord.
    /// preferred_locale: :class:`str` | :data:`None`
    ///     The new preferred locale.
    /// features: Sequence[:class:`str`]
    ///     The new features of the guild.
    /// premium_progress_bar_enabled: :class:`bool`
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
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), description = Maybe(None), verification_level = Maybe(None), default_message_notifications = Maybe(None), explicit_content_filter = Maybe(None), afk_channel_id = Maybe(None), afk_timeout = Maybe(None), icon = Maybe(None), banner = Maybe(None), splash = Maybe(None), system_channel_id = Maybe(None), system_channel_flags = Maybe(None), rules_channel_id = Maybe(None), public_updates_channel_id = Maybe(None), safety_alerts_channel_id = Maybe(None), preferred_locale = Maybe(None), features = Maybe(None), premium_progress_bar_enabled = Maybe(None), reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        description: Maybe<Option<String>>,
        verification_level: Maybe<Option<VerificationLevel>>,
        default_message_notifications: Maybe<Option<DefaultMessageNotificationLevel>>,
        explicit_content_filter: Maybe<Option<ExplicitContentFilterLevel>>,
        afk_channel_id: Maybe<Option<Snowflake>>,
        afk_timeout: Maybe<u32>,
        icon: Maybe<Option<String>>,
        banner: Maybe<Option<String>>,
        splash: Maybe<Option<String>>,
        system_channel_id: Maybe<Option<Snowflake>>,
        system_channel_flags: Maybe<SystemChannelFlags>,
        rules_channel_id: Maybe<Option<Snowflake>>,
        public_updates_channel_id: Maybe<Option<Snowflake>>,
        safety_alerts_channel_id: Maybe<Option<Snowflake>>,
        preferred_locale: Maybe<Option<String>>,
        features: Maybe<Vec<String>>,
        premium_progress_bar_enabled: Maybe<bool>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .edit()
                .maybe_name(name.0)
                .maybe_description(description.0)
                .maybe_verification_level(verification_level.0)
                .maybe_default_message_notifications(default_message_notifications.0)
                .maybe_explicit_content_filter(explicit_content_filter.0)
                .maybe_afk_channel_id(afk_channel_id.0)
                .maybe_afk_timeout(afk_timeout.0)
                .maybe_icon(icon.0)
                .maybe_banner(banner.0)
                .maybe_splash(splash.0)
                .maybe_system_channel_id(system_channel_id.0)
                .maybe_system_channel_flags(system_channel_flags.0)
                .maybe_rules_channel_id(rules_channel_id.0)
                .maybe_public_updates_channel_id(public_updates_channel_id.0)
                .maybe_safety_alerts_channel_id(safety_alerts_channel_id.0)
                .maybe_preferred_locale(preferred_locale.0)
                .maybe_features(features.0)
                .maybe_premium_progress_bar_enabled(premium_progress_bar_enabled.0)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Edits the client's own member in the guild.
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    /// Images are given as data URIs.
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
    #[pyo3(name = "edit_me", signature = (*, nick = Maybe(None), avatar = Maybe(None), banner = Maybe(None), bio = Maybe(None), reason = None))]
    fn py_edit_me<'py>(
        &self,
        py: Python<'py>,
        nick: Maybe<Option<String>>,
        avatar: Maybe<Option<String>>,
        banner: Maybe<Option<String>>,
        bio: Maybe<Option<String>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        awaitable(py, async move {
            guild
                .edit_me()
                .maybe_nick(nick.0)
                .maybe_avatar(avatar.0)
                .maybe_banner(banner.0)
                .maybe_bio(bio.0)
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
    /// available_tags: Sequence[:class:`ForumTag` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The tags that can be used in a forum or media channel. When editing, tags that are not
    ///     in the list are deleted.
    /// default_reaction_emoji: :class:`DefaultReaction` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The emoji of the reaction button of posts, with an ``emoji_id`` or ``emoji_name``.
    /// default_sort_order: :class:`SortOrderType` | :class:`int` | :data:`None`
    ///     The default order of posts.
    /// default_forum_layout: :class:`ForumLayoutType` | :class:`int` | :data:`None`
    ///     The default layout of posts.
    /// default_tag_setting: :class:`ForumTagSetting` | :class:`str` | :data:`None`
    ///     Which posts are shown when tags are selected.
    /// default_thread_rate_limit_per_user: :class:`int` | :data:`None`
    ///     The number of seconds a user has to wait between messages in new threads.
    /// default_auto_archive_duration: :class:`int` | :data:`None`
    ///     The number of minutes of inactivity after which new threads are archived by default.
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
    #[pyo3(name = "create_channel", signature = (name, kind = ChannelType::GuildText, *, topic = None, parent_id = None, position = None, nsfw = None, bitrate = None, user_limit = None, rate_limit_per_user = None, permission_overwrites = None, available_tags = None, default_reaction_emoji = None, default_sort_order = None, default_forum_layout = None, default_tag_setting = None, default_thread_rate_limit_per_user = None, default_auto_archive_duration = None, reason = None))]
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
        available_tags: Option<Json<Vec<ForumTag>>>,
        default_reaction_emoji: Option<Json<DefaultReaction>>,
        default_sort_order: Option<SortOrderType>,
        default_forum_layout: Option<ForumLayoutType>,
        default_tag_setting: Option<ForumTagSetting>,
        default_thread_rate_limit_per_user: Option<u32>,
        default_auto_archive_duration: Option<u32>,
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
                .maybe_available_tags(json(available_tags))
                .maybe_default_reaction_emoji(json(default_reaction_emoji))
                .maybe_default_sort_order(default_sort_order)
                .maybe_default_forum_layout(default_forum_layout)
                .maybe_default_tag_setting(default_tag_setting)
                .maybe_default_thread_rate_limit_per_user(default_thread_rate_limit_per_user)
                .maybe_default_auto_archive_duration(default_auto_archive_duration)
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

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Changes the positions of multiple channels at once, and moves them to other categories.
    ///
    /// Channels that are not in the list are not changed.
    ///
    /// Parameters
    /// -----------
    /// positions: Sequence[:class:`ChannelPosition`]
    ///     The changes, as dictionaries with the ``id`` of a channel and any of ``position``,
    ///     ``parent_id`` and ``lock_permissions``. A ``parent_id`` of :data:`None` removes the
    ///     channel from its category, and ``lock_permissions`` copies the permissions of the new
    ///     category.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the channels failed.
    #[pyo3(name = "edit_channel_positions", signature = (positions, *, reason = None))]
    fn py_edit_channel_positions<'py>(
        &self,
        py: Python<'py>,
        positions: Vec<ChannelPosition>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild
                .edit_channel_positions(&positions, reason.as_deref())
                .await
        })
    }

    /// |coro|
    ///
    /// Changes the positions of multiple roles at once.
    ///
    /// Parameters
    /// -----------
    /// positions: Sequence[:class:`RolePosition`]
    ///     The changes, as dictionaries with the ``id`` of a role and its new ``position``.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the roles failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`Role`]
    ///     The roles of the guild.
    #[pyo3(name = "edit_role_positions", signature = (positions, *, reason = None))]
    fn py_edit_role_positions<'py>(
        &self,
        py: Python<'py>,
        positions: Vec<RolePosition>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild
                .edit_role_positions(&positions, reason.as_deref())
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the permissions of a role in the guild, including the ones it has through the default
    /// role.
    ///
    /// Parameters
    /// -----------
    /// role_id: :class:`SnowflakeLike`
    ///     The ID of the role.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the permissions failed.
    ///
    /// Returns
    /// --------
    /// :class:`Permissions`
    ///     The permissions of the role.
    #[pyo3(name = "fetch_role_permissions")]
    fn py_fetch_role_permissions<'py>(
        &self,
        py: Python<'py>,
        role_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.role_permissions(role_id).await })
    }

    /// |coro|
    ///
    /// Fetches a custom sticker of the guild.
    ///
    /// Parameters
    /// -----------
    /// sticker_id: :class:`SnowflakeLike`
    ///     The ID of the sticker.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the sticker failed.
    ///
    /// Returns
    /// --------
    /// :class:`Sticker`
    ///     The requested sticker.
    #[pyo3(name = "fetch_sticker")]
    fn py_fetch_sticker<'py>(
        &self,
        py: Python<'py>,
        sticker_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.fetch_sticker(sticker_id).await })
    }

    /// |coro|
    ///
    /// Creates a custom sticker in the guild.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name, between 2 and 30 characters.
    /// file: :class:`File`
    ///     The image, which is a PNG, APNG, GIF or Lottie file of up to 512 KiB.
    /// tags: :class:`str`
    ///     The autocomplete tags of the sticker, separated by commas.
    /// description: :class:`str`
    ///     The description, between 2 and 100 characters, or an empty string.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the sticker failed.
    ///
    /// Returns
    /// --------
    /// :class:`Sticker`
    ///     The created sticker.
    #[pyo3(name = "create_sticker", signature = (name, file, *, tags, description = String::new(), reason = None))]
    fn py_create_sticker<'py>(
        &self,
        py: Python<'py>,
        name: String,
        file: PyFile,
        tags: String,
        description: String,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild
                .create_sticker(&name, file.0, &tags, &description, reason.as_deref())
                .await
        })
    }

    /// |coro|
    ///
    /// Fetches the voice state of the client.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the voice state failed.
    ///
    /// Returns
    /// --------
    /// :class:`VoiceState`
    ///     The voice state of the client.
    #[pyo3(name = "fetch_my_voice_state")]
    fn py_fetch_my_voice_state<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.my_voice_state().await })
    }

    /// |coro|
    ///
    /// Edits the voice state of the client in a stage channel, for example to speak.
    ///
    /// Only the given parameters are changed.
    ///
    /// Parameters
    /// -----------
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the stage channel the client is in.
    /// suppress: :class:`bool`
    ///     Whether the client is in the audience. Leaving it requires the permission to mute
    ///     members.
    /// request_to_speak: :class:`bool`
    ///     Whether to ask to speak, or to withdraw the request.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the voice state failed.
    #[pyo3(name = "edit_my_voice_state", signature = (*, channel_id = Maybe(None), suppress = Maybe(None), request_to_speak = Maybe(None)))]
    fn py_edit_my_voice_state<'py>(
        &self,
        py: Python<'py>,
        channel_id: Maybe<Snowflake>,
        suppress: Maybe<bool>,
        request_to_speak: Maybe<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        let request_to_speak_timestamp = match request_to_speak.0 {
            Some(true) => Some(Some(now(py)?)),
            Some(false) => Some(None),
            None => None,
        };
        let params = ModifyCurrentUserVoiceState {
            channel_id: channel_id.0,
            suppress: suppress.0,
            request_to_speak_timestamp,
        };
        awaitable(py, async move { guild.edit_my_voice_state(&params).await })
    }

    /// |coro|
    ///
    /// Edits the voice state of a member in a stage channel.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the stage channel the user is in.
    /// suppress: :class:`bool`
    ///     Whether the user is in the audience.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the voice state failed.
    #[pyo3(name = "edit_voice_state", signature = (user_id, channel_id, *, suppress = Maybe(None)))]
    fn py_edit_voice_state<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        channel_id: Snowflake,
        suppress: Maybe<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild
                .edit_voice_state(user_id, channel_id, suppress.0)
                .await
        })
    }

    /// |coro|
    ///
    /// Searches the messages of the guild. The bot must be able to read them.
    ///
    /// A message has to match one value of each list. If Discord has to index the messages of the guild
    /// first, this waits for it.
    ///
    /// Parameters
    /// -----------
    /// content: :class:`str` | :data:`None`
    ///     The text to search for.
    /// channel_ids: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the channels.
    /// author_ids: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the authors.
    /// author_types: Sequence[:class:`str`] | :data:`None`
    ///     The types of the authors: ``user``, ``bot`` or ``webhook``. A ``-`` before a type
    ///     excludes it.
    /// mentions: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the users who are mentioned.
    /// has: Sequence[:class:`str`] | :data:`None`
    ///     What the messages contain: ``link``, ``embed``, ``file``, ``image``, ``video``,
    ///     ``sound``, ``sticker``, ``poll`` or ``snapshot``. A ``-`` before a type excludes it.
    /// pinned: :class:`bool` | :data:`None`
    ///     Whether the messages are pinned.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     Search for messages whose ID comes before this one.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     Search for messages whose ID comes after this one.
    /// include_nsfw: :class:`bool` | :data:`None`
    ///     Whether to include age-restricted channels.
    /// sort_by: :class:`str` | :data:`None`
    ///     What the messages are sorted by: ``timestamp`` or ``relevance``.
    /// sort_order: :class:`str` | :data:`None`
    ///     The order of the results: ``asc`` or ``desc``.
    /// limit: :class:`int` | :data:`None`
    ///     The number of messages to return, up to 25.
    /// offset: :class:`int` | :data:`None`
    ///     The number of messages to skip, up to 9975.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Searching the messages failed, for example because Discord did not finish indexing them,
    ///     which is the status 202.
    ///
    /// Returns
    /// --------
    /// :class:`MessageSearch`
    ///     The messages that were found.
    #[pyo3(name = "search_messages", signature = (content = None, *, channel_ids = None, author_ids = None, author_types = None, mentions = None, has = None, pinned = None, before = None, after = None, include_nsfw = None, sort_by = None, sort_order = None, limit = None, offset = None))]
    fn py_search_messages<'py>(
        &self,
        py: Python<'py>,
        content: Option<String>,
        channel_ids: Option<Vec<Snowflake>>,
        author_ids: Option<Vec<Snowflake>>,
        author_types: Option<Vec<String>>,
        mentions: Option<Vec<Snowflake>>,
        has: Option<Vec<String>>,
        pinned: Option<bool>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
        include_nsfw: Option<bool>,
        sort_by: Option<String>,
        sort_order: Option<String>,
        limit: Option<u8>,
        offset: Option<u16>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        let params = SearchMessages {
            content,
            channel_ids: channel_ids.unwrap_or_default(),
            author_ids: author_ids.unwrap_or_default(),
            author_types: author_types.unwrap_or_default(),
            mentions: mentions.unwrap_or_default(),
            has: has.unwrap_or_default(),
            pinned,
            min_id: after,
            max_id: before,
            include_nsfw,
            sort_by,
            sort_order,
            limit,
            offset,
        };
        awaitable(py, async move { guild.search_messages(&params).await })
    }

    /// |coro|
    ///
    /// Fetches the templates of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the templates failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`GuildTemplate`]
    ///     The templates of the guild.
    #[pyo3(name = "fetch_templates")]
    fn py_fetch_templates<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.templates().await })
    }

    /// |coro|
    ///
    /// Creates a template of the guild. A guild can only have one.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the template.
    /// description: :class:`str` | :data:`None`
    ///     The description of the template.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the template failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildTemplate`
    ///     The created template.
    #[pyo3(name = "create_template", signature = (name, *, description = None))]
    fn py_create_template<'py>(
        &self,
        py: Python<'py>,
        name: String,
        description: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild.create_template(&name, description.as_deref()).await
        })
    }

    /// |coro|
    ///
    /// Fetches the onboarding of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the onboarding failed.
    ///
    /// Returns
    /// --------
    /// :class:`Onboarding`
    ///     The onboarding of the guild.
    #[pyo3(name = "fetch_onboarding")]
    fn py_fetch_onboarding<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.onboarding().await })
    }

    /// |coro|
    ///
    /// Edits the onboarding of the guild.
    ///
    /// Only the given parameters are changed.
    ///
    /// Parameters
    /// -----------
    /// prompts: Sequence[:class:`OnboardingPrompt` | Mapping[:class:`str`, Any]]
    ///     The questions, in Discord's format. The ones that are not in the list are deleted. New
    ///     questions need an ``id`` too, which can be any number.
    /// default_channel_ids: Sequence[:class:`SnowflakeLike`]
    ///     The IDs of the channels every member sees.
    /// enabled: :class:`bool`
    ///     Whether onboarding is enabled.
    /// mode: :class:`OnboardingMode` | :class:`int`
    ///     What counts towards the number of channels Discord requires.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the onboarding failed.
    ///
    /// Returns
    /// --------
    /// :class:`Onboarding`
    ///     The edited onboarding.
    #[pyo3(name = "edit_onboarding", signature = (*, prompts = Maybe(None), default_channel_ids = Maybe(None), enabled = Maybe(None), mode = Maybe(None), reason = None))]
    fn py_edit_onboarding<'py>(
        &self,
        py: Python<'py>,
        prompts: Maybe<Json<Vec<Value>>>,
        default_channel_ids: Maybe<Vec<Snowflake>>,
        enabled: Maybe<bool>,
        mode: Maybe<OnboardingMode>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        let params = ModifyOnboarding {
            prompts: json(prompts.0),
            default_channel_ids: default_channel_ids.0,
            enabled: enabled.0,
            mode: mode.0,
            reason,
        };
        awaitable(py, async move { guild.edit_onboarding(&params).await })
    }

    /// |coro|
    ///
    /// Fetches the welcome screen of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the welcome screen failed.
    ///
    /// Returns
    /// --------
    /// :class:`WelcomeScreen`
    ///     The welcome screen of the guild.
    #[pyo3(name = "fetch_welcome_screen")]
    fn py_fetch_welcome_screen<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.welcome_screen().await })
    }

    /// |coro|
    ///
    /// Edits the welcome screen of the guild.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// description: :class:`str` | :data:`None`
    ///     The description of the guild shown on the screen.
    /// welcome_channels: Sequence[:class:`WelcomeScreenChannel` | Mapping[:class:`str`, Any]]
    ///     The channels shown on the screen, up to 5.
    /// enabled: :class:`bool`
    ///     Whether the welcome screen is enabled.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the welcome screen failed.
    ///
    /// Returns
    /// --------
    /// :class:`WelcomeScreen`
    ///     The edited welcome screen.
    #[pyo3(name = "edit_welcome_screen", signature = (*, description = Maybe(None), welcome_channels = Maybe(None), enabled = Maybe(None), reason = None))]
    fn py_edit_welcome_screen<'py>(
        &self,
        py: Python<'py>,
        description: Maybe<Option<String>>,
        welcome_channels: Maybe<Json<Vec<WelcomeScreenChannel>>>,
        enabled: Maybe<bool>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        let params = ModifyWelcomeScreen {
            enabled: enabled.0,
            welcome_channels: json(welcome_channels.0),
            description: description.0,
            reason,
        };
        awaitable(py, async move { guild.edit_welcome_screen(&params).await })
    }

    /// |coro|
    ///
    /// Fetches the settings of the guild's widget.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the settings failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildWidgetSettings`
    ///     The settings of the widget.
    #[pyo3(name = "fetch_widget_settings")]
    fn py_fetch_widget_settings<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.widget_settings().await })
    }

    /// |coro|
    ///
    /// Edits the guild's widget.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// enabled: :class:`bool`
    ///     Whether the widget is enabled.
    /// channel_id: :class:`SnowflakeLike` | :data:`None`
    ///     The ID of the channel the widget creates invites to.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the widget failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildWidgetSettings`
    ///     The new settings of the widget.
    #[pyo3(name = "edit_widget", signature = (*, enabled = Maybe(None), channel_id = Maybe(None), reason = None))]
    fn py_edit_widget<'py>(
        &self,
        py: Python<'py>,
        enabled: Maybe<bool>,
        channel_id: Maybe<Option<Snowflake>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        let params = ModifyGuildWidget {
            enabled: enabled.0,
            channel_id: channel_id.0,
            reason,
        };
        awaitable(py, async move { guild.edit_widget(&params).await })
    }

    /// |coro|
    ///
    /// Fetches the vanity invite of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the invite failed.
    ///
    /// Returns
    /// --------
    /// :class:`VanityInvite`
    ///     The vanity invite.
    #[pyo3(name = "fetch_vanity_invite")]
    fn py_fetch_vanity_invite<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.vanity_invite().await })
    }

    /// |coro|
    ///
    /// Disables the invites of the guild, or direct messages between its members, for up to 24 hours.
    ///
    /// Only the given parameters are changed. :data:`None` enables them again.
    ///
    /// Parameters
    /// -----------
    /// invites_disabled_until: :class:`str` | :data:`None`
    ///     The ISO 8601 timestamp until which invites are disabled.
    /// dms_disabled_until: :class:`str` | :data:`None`
    ///     The ISO 8601 timestamp until which direct messages are disabled.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the settings failed.
    ///
    /// Returns
    /// --------
    /// :class:`IncidentsData`
    ///     The new settings.
    #[pyo3(name = "edit_incident_actions", signature = (*, invites_disabled_until = Maybe(None), dms_disabled_until = Maybe(None)))]
    fn py_edit_incident_actions<'py>(
        &self,
        py: Python<'py>,
        invites_disabled_until: Maybe<Option<String>>,
        dms_disabled_until: Maybe<Option<String>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild
                .edit_incident_actions(invites_disabled_until.0, dms_disabled_until.0)
                .await
        })
    }
}

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Fetches the requests to join the guild.
    ///
    /// Members have to apply to join a guild if it has this setting. The bot needs the permission to
    /// kick members.
    ///
    /// Parameters
    /// -----------
    /// status: :class:`GuildJoinRequestStatus` | :class:`str` | :data:`None`
    ///     The status of the requests.
    /// limit: :class:`int` | :data:`None`
    ///     The maximum number of requests to return, up to 100.
    /// before: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the requests must come before.
    /// after: :class:`SnowflakeLike` | :data:`None`
    ///     The ID the requests must come after.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the requests failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildJoinRequests`
    ///     The requests that were found.
    #[pyo3(name = "fetch_join_requests", signature = (*, status = None, limit = None, before = None, after = None))]
    fn py_fetch_join_requests<'py>(
        &self,
        py: Python<'py>,
        status: Option<GuildJoinRequestStatus>,
        limit: Option<u8>,
        before: Option<Snowflake>,
        after: Option<Snowflake>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        let params = GetGuildJoinRequests {
            status,
            limit,
            before,
            after,
        };
        awaitable(py, async move { guild.join_requests(&params).await })
    }

    /// |coro|
    ///
    /// Approves a request to join the guild.
    ///
    /// Parameters
    /// -----------
    /// request_id: :class:`SnowflakeLike`
    ///     The ID of the request.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Approving the request failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildJoinRequest`
    ///     The approved request.
    #[pyo3(name = "approve_join_request")]
    fn py_approve_join_request<'py>(
        &self,
        py: Python<'py>,
        request_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(
            py,
            async move { guild.approve_join_request(request_id).await },
        )
    }

    /// |coro|
    ///
    /// Rejects a request to join the guild.
    ///
    /// Parameters
    /// -----------
    /// request_id: :class:`SnowflakeLike`
    ///     The ID of the request.
    /// reason: :class:`str` | :data:`None`
    ///     The reason why the request is rejected, up to 160 characters. The user can see it.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Rejecting the request failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildJoinRequest`
    ///     The rejected request.
    #[pyo3(name = "reject_join_request", signature = (request_id, *, reason = None))]
    fn py_reject_join_request<'py>(
        &self,
        py: Python<'py>,
        request_id: Snowflake,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild
                .reject_join_request(request_id, reason.as_deref())
                .await
        })
    }

    /// |coro|
    ///
    /// Adds a user to the guild with their access token.
    ///
    /// Parameters
    /// -----------
    /// user_id: :class:`SnowflakeLike`
    ///     The ID of the user.
    /// access_token: :class:`str`
    ///     The access token of the user, with the scope ``guilds.join``.
    /// nick: :class:`str` | :data:`None`
    ///     The nickname of the member.
    /// roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the roles the member gets.
    /// mute: :class:`bool` | :data:`None`
    ///     Whether the member is muted in voice channels.
    /// deaf: :class:`bool` | :data:`None`
    ///     Whether the member is deafened in voice channels.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Adding the user failed.
    ///
    /// Returns
    /// --------
    /// :class:`Member` | :data:`None`
    ///     The new member, or :data:`None` if the user is already a member.
    #[pyo3(name = "add_member", signature = (user_id, access_token, *, nick = None, roles = None, mute = None, deaf = None))]
    fn py_add_member<'py>(
        &self,
        py: Python<'py>,
        user_id: Snowflake,
        access_token: String,
        nick: Option<String>,
        roles: Option<Vec<Snowflake>>,
        mute: Option<bool>,
        deaf: Option<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();
        let params = AddGuildMember {
            access_token,
            nick,
            roles,
            mute,
            deaf,
        };
        awaitable(py, async move { guild.add_member(user_id, &params).await })
    }

    /// |coro|
    ///
    /// Fetches the guild's public widget, which must be enabled.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the widget failed.
    ///
    /// Returns
    /// --------
    /// :class:`GuildWidget`
    ///     The widget.
    #[pyo3(name = "fetch_widget")]
    fn py_fetch_widget<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.widget().await })
    }

    /// |coro|
    ///
    /// Downloads the image of the guild's widget, which must be enabled.
    ///
    /// Parameters
    /// -----------
    /// style: :class:`GuildWidgetStyle` | :class:`str` | :data:`None`
    ///     The style of the image.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the image failed.
    ///
    /// Returns
    /// --------
    /// :class:`bytes`
    ///     The image as a PNG.
    #[pyo3(name = "fetch_widget_image", signature = (style = None))]
    fn py_fetch_widget_image<'py>(
        &self,
        py: Python<'py>,
        style: Option<GuildWidgetStyle>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move {
            guild.widget_image(style.as_ref()).await.map(Bytes)
        })
    }

    /// |coro|
    ///
    /// Fetches the guide shown to new members of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the guide failed.
    ///
    /// Returns
    /// --------
    /// :class:`NewMemberWelcome` | :data:`None`
    ///     The guide, or :data:`None` if there is none.
    #[pyo3(name = "fetch_new_member_welcome")]
    fn py_fetch_new_member_welcome<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let guild = self.clone();

        awaitable(py, async move { guild.new_member_welcome().await })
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
        name: str | Unset = UNSET,
        description: str | None | Unset = UNSET,
        verification_level: VerificationLevel | int | None | Unset = UNSET,
        default_message_notifications: DefaultMessageNotificationLevel | int | None | Unset = UNSET,
        explicit_content_filter: ExplicitContentFilterLevel | int | None | Unset = UNSET,
        afk_channel_id: SnowflakeLike | None | Unset = UNSET,
        afk_timeout: int | Unset = UNSET,
        icon: str | None | Unset = UNSET,
        banner: str | None | Unset = UNSET,
        splash: str | None | Unset = UNSET,
        system_channel_id: SnowflakeLike | None | Unset = UNSET,
        system_channel_flags: SystemChannelFlags | int | Unset = UNSET,
        rules_channel_id: SnowflakeLike | None | Unset = UNSET,
        public_updates_channel_id: SnowflakeLike | None | Unset = UNSET,
        safety_alerts_channel_id: SnowflakeLike | None | Unset = UNSET,
        preferred_locale: str | None | Unset = UNSET,
        features: Sequence[str] | Unset = UNSET,
        premium_progress_bar_enabled: bool | Unset = UNSET,
        reason: str | None = None,
    ) -> Guild: ...
    async def edit_me(self, *, nick: str | None | Unset = UNSET, avatar: str | None | Unset = UNSET, banner: str | None | Unset = UNSET, bio: str | None | Unset = UNSET, reason: str | None = None) -> Member: ...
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
        available_tags: Sequence[ForumTag | Mapping[str, Any]] | None = None,
        default_reaction_emoji: DefaultReaction | Mapping[str, Any] | None = None,
        default_sort_order: SortOrderType | int | None = None,
        default_forum_layout: ForumLayoutType | int | None = None,
        default_tag_setting: ForumTagSetting | str | None = None,
        default_thread_rate_limit_per_user: int | None = None,
        default_auto_archive_duration: int | None = None,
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
    async def edit_channel_positions(self, positions: Sequence[ChannelPosition], *, reason: str | None = None) -> None: ...
    async def edit_role_positions(self, positions: Sequence[RolePosition], *, reason: str | None = None) -> list[Role]: ...
    async def fetch_role_permissions(self, role_id: SnowflakeLike) -> Permissions: ...
    async def fetch_sticker(self, sticker_id: SnowflakeLike) -> Sticker: ...
    async def create_sticker(self, name: str, file: File, *, tags: str, description: str = "", reason: str | None = None) -> Sticker: ...
    async def fetch_my_voice_state(self) -> VoiceState: ...
    async def edit_my_voice_state(self, *, channel_id: SnowflakeLike | Unset = UNSET, suppress: bool | Unset = UNSET, request_to_speak: bool | Unset = UNSET) -> None: ...
    async def edit_voice_state(self, user_id: SnowflakeLike, channel_id: SnowflakeLike, *, suppress: bool | Unset = UNSET) -> None: ...
    async def search_messages(self, content: str | None = None, *, channel_ids: Sequence[SnowflakeLike] | None = None, author_ids: Sequence[SnowflakeLike] | None = None, author_types: Sequence[str] | None = None, mentions: Sequence[SnowflakeLike] | None = None, has: Sequence[str] | None = None, pinned: bool | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None, include_nsfw: bool | None = None, sort_by: Literal["timestamp", "relevance"] | None = None, sort_order: Literal["asc", "desc"] | None = None, limit: int | None = None, offset: int | None = None) -> MessageSearch: ...
    async def fetch_templates(self) -> list[GuildTemplate]: ...
    async def create_template(self, name: str, *, description: str | None = None) -> GuildTemplate: ...
    async def fetch_onboarding(self) -> Onboarding: ...
    async def edit_onboarding(self, *, prompts: Sequence[OnboardingPrompt | Mapping[str, Any]] | Unset = UNSET, default_channel_ids: Sequence[SnowflakeLike] | Unset = UNSET, enabled: bool | Unset = UNSET, mode: OnboardingMode | int | Unset = UNSET, reason: str | None = None) -> Onboarding: ...
    async def fetch_welcome_screen(self) -> WelcomeScreen: ...
    async def edit_welcome_screen(self, *, description: str | None | Unset = UNSET, welcome_channels: Sequence[WelcomeScreenChannel | Mapping[str, Any]] | Unset = UNSET, enabled: bool | Unset = UNSET, reason: str | None = None) -> WelcomeScreen: ...
    async def fetch_widget_settings(self) -> GuildWidgetSettings: ...
    async def edit_widget(self, *, enabled: bool | Unset = UNSET, channel_id: SnowflakeLike | None | Unset = UNSET, reason: str | None = None) -> GuildWidgetSettings: ...
    async def fetch_vanity_invite(self) -> VanityInvite: ...
    async def edit_incident_actions(self, *, invites_disabled_until: str | None | Unset = UNSET, dms_disabled_until: str | None | Unset = UNSET) -> IncidentsData: ...
    async def fetch_join_requests(self, *, status: GuildJoinRequestStatus | str | None = None, limit: int | None = None, before: SnowflakeLike | None = None, after: SnowflakeLike | None = None) -> GuildJoinRequests: ...
    async def approve_join_request(self, request_id: SnowflakeLike) -> GuildJoinRequest: ...
    async def reject_join_request(self, request_id: SnowflakeLike, *, reason: str | None = None) -> GuildJoinRequest: ...
    async def add_member(self, user_id: SnowflakeLike, access_token: str, *, nick: str | None = None, roles: Sequence[SnowflakeLike] | None = None, mute: bool | None = None, deaf: bool | None = None) -> Member | None: ...
    async def fetch_widget(self) -> GuildWidget: ...
    async def fetch_widget_image(self, style: GuildWidgetStyle | str | None = None) -> bytes: ...
    async def fetch_new_member_welcome(self) -> NewMemberWelcome | None: ...
"#
}
