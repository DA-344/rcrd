//! Guild Resource endpoints: guilds, channels listing, members, bans, roles,
//! prune, regions and invites.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::entities::InGuild;
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::{
    Ban, BulkBanResponse, Channel, ChannelType, DefaultMessageNotificationLevel, DefaultReaction,
    ExplicitContentFilterLevel, ForumLayoutType, ForumTag, ForumTagSetting, Guild,
    GuildMemberFlags, GuildPreview, Invite, Member, Permissions, PermissionsResponse, PruneCount,
    Role, RoleColors, Snowflake, SortOrderType, SystemChannelFlags, ThreadList, Timestamp,
    VerificationLevel, VideoQualityMode, VoiceRegion,
};

/// The parameters used to edit a guild.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyGuild {
    /// The name.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The verification level.
    #[serde(skip_serializing_if = "is_none")]
    pub verification_level: Option<Option<VerificationLevel>>,
    /// The default notification level.
    #[serde(skip_serializing_if = "is_none")]
    pub default_message_notifications: Option<Option<DefaultMessageNotificationLevel>>,
    /// The explicit content filter.
    #[serde(skip_serializing_if = "is_none")]
    pub explicit_content_filter: Option<Option<ExplicitContentFilterLevel>>,
    /// The ID of the AFK channel.
    #[serde(skip_serializing_if = "is_none")]
    pub afk_channel_id: Option<Option<Snowflake>>,
    /// The number of seconds after which inactive members are moved to the AFK channel, which
    /// is 60, 300, 900, 1800 or 3600.
    #[serde(skip_serializing_if = "is_none")]
    pub afk_timeout: Option<u32>,
    /// The icon, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub icon: Option<Option<String>>,
    /// The invite splash, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub splash: Option<Option<String>>,
    /// The discovery splash, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub discovery_splash: Option<Option<String>>,
    /// The banner, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub banner: Option<Option<String>>,
    /// The ID of the system channel.
    #[serde(skip_serializing_if = "is_none")]
    pub system_channel_id: Option<Option<Snowflake>>,
    /// The notifications to turn off in the system channel.
    #[serde(skip_serializing_if = "is_none")]
    pub system_channel_flags: Option<SystemChannelFlags>,
    /// The ID of the rules channel.
    #[serde(skip_serializing_if = "is_none")]
    pub rules_channel_id: Option<Option<Snowflake>>,
    /// The ID of the public updates channel.
    #[serde(skip_serializing_if = "is_none")]
    pub public_updates_channel_id: Option<Option<Snowflake>>,
    /// The preferred locale.
    #[serde(skip_serializing_if = "is_none")]
    pub preferred_locale: Option<Option<String>>,
    /// The features of the guild.
    #[serde(skip_serializing_if = "is_none")]
    pub features: Option<Vec<String>>,
    /// The description.
    #[serde(skip_serializing_if = "is_none")]
    pub description: Option<Option<String>>,
    /// Whether the guild boost progress bar is displayed.
    #[serde(skip_serializing_if = "is_none")]
    pub premium_progress_bar_enabled: Option<bool>,
    /// The ID of the safety alerts channel.
    #[serde(skip_serializing_if = "is_none")]
    pub safety_alerts_channel_id: Option<Option<Snowflake>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// A permission overwrite used when a channel is created or edited.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OverwriteRequest {
    /// The ID of the role or user.
    pub id: Snowflake,
    /// Whether the overwrite applies to a role or a member.
    #[serde(rename = "type")]
    pub kind: crate::internal::models::OverwriteType,
    /// The permissions to allow.
    #[serde(default, skip_serializing_if = "is_none")]
    pub allow: Option<Permissions>,
    /// The permissions to deny.
    #[serde(default, skip_serializing_if = "is_none")]
    pub deny: Option<Permissions>,
}

/// The parameters used to create a channel.
#[derive(Debug, Clone, Serialize)]
pub struct CreateGuildChannel {
    /// The name.
    pub name: String,
    /// The type of the channel.
    #[serde(rename = "type", skip_serializing_if = "is_none")]
    pub kind: Option<ChannelType>,
    /// The description shown in the channel header.
    #[serde(skip_serializing_if = "is_none")]
    pub topic: Option<String>,
    /// The audio bitrate in bits per second.
    #[serde(skip_serializing_if = "is_none")]
    pub bitrate: Option<u32>,
    /// The maximum number of users allowed in the voice channel.
    #[serde(skip_serializing_if = "is_none")]
    pub user_limit: Option<u32>,
    /// The time between messages for each user, in seconds.
    #[serde(skip_serializing_if = "is_none")]
    pub rate_limit_per_user: Option<u32>,
    /// The position in the list.
    #[serde(skip_serializing_if = "is_none")]
    pub position: Option<i64>,
    /// The channel-specific permissions for members and roles.
    #[serde(skip_serializing_if = "is_none")]
    pub permission_overwrites: Option<Vec<OverwriteRequest>>,
    /// The ID of the parent channel or category.
    #[serde(skip_serializing_if = "is_none")]
    pub parent_id: Option<Snowflake>,
    /// Whether Discord marks this channel as age-restricted.
    #[serde(skip_serializing_if = "is_none")]
    pub nsfw: Option<bool>,
    /// The voice region override. A missing value leaves region selection automatic.
    #[serde(skip_serializing_if = "is_none")]
    pub rtc_region: Option<Option<String>>,
    /// The video quality setting for this voice channel.
    #[serde(skip_serializing_if = "is_none")]
    pub video_quality_mode: Option<VideoQualityMode>,
    /// The default time before inactive threads archive, in minutes.
    #[serde(skip_serializing_if = "is_none")]
    pub default_auto_archive_duration: Option<u32>,
    /// The emoji shown as the default reaction of posts.
    #[serde(skip_serializing_if = "is_none")]
    pub default_reaction_emoji: Option<DefaultReaction>,
    /// The tags that can be applied to posts in this channel.
    #[serde(skip_serializing_if = "is_none")]
    pub available_tags: Option<Vec<ForumTag>>,
    /// The default order of posts.
    #[serde(skip_serializing_if = "is_none")]
    pub default_sort_order: Option<SortOrderType>,
    /// The default layout of posts.
    #[serde(skip_serializing_if = "is_none")]
    pub default_forum_layout: Option<ForumLayoutType>,
    /// Which posts are shown when tags are selected.
    #[serde(skip_serializing_if = "is_none")]
    pub default_tag_setting: Option<ForumTagSetting>,
    /// The default slow mode of new threads, in seconds.
    #[serde(skip_serializing_if = "is_none")]
    pub default_thread_rate_limit_per_user: Option<u32>,
    /// The flags to set.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<crate::internal::models::ChannelFlags>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

impl CreateGuildChannel {
    /// Creates the parameters for a channel with the given name and type.
    pub fn new(name: impl Into<String>, kind: ChannelType) -> Self {
        Self {
            name: name.into(),
            kind: Some(kind),
            topic: None,
            bitrate: None,
            user_limit: None,
            rate_limit_per_user: None,
            position: None,
            permission_overwrites: None,
            parent_id: None,
            nsfw: None,
            rtc_region: None,
            video_quality_mode: None,
            default_auto_archive_duration: None,
            default_reaction_emoji: None,
            available_tags: None,
            default_sort_order: None,
            default_forum_layout: None,
            default_tag_setting: None,
            default_thread_rate_limit_per_user: None,
            flags: None,
            reason: None,
        }
    }
}

/// The new position of a channel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ChannelPosition {
    /// The ID of the channel.
    pub id: Snowflake,
    /// The position in the list.
    #[serde(skip_serializing_if = "is_none")]
    pub position: Option<Option<i64>>,
    /// Whether the channel copies the target category's permission overwrites.
    #[serde(skip_serializing_if = "is_none")]
    pub lock_permissions: Option<Option<bool>>,
    /// The ID of the parent channel or category.
    #[serde(skip_serializing_if = "is_none")]
    pub parent_id: Option<Option<Snowflake>>,
}

/// The parameters used to edit a member.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyGuildMember {
    /// The nickname. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub nick: Option<Option<String>>,
    /// The IDs of the member's new roles.
    #[serde(skip_serializing_if = "is_none")]
    pub roles: Option<Vec<Snowflake>>,
    /// Whether the member was muted by the server.
    #[serde(skip_serializing_if = "is_none")]
    pub mute: Option<bool>,
    /// Whether the member was deafened by the server.
    #[serde(skip_serializing_if = "is_none")]
    pub deaf: Option<bool>,
    /// The ID of the voice channel to move the member to. ``Some(None)`` disconnects the
    /// member.
    #[serde(skip_serializing_if = "is_none")]
    pub channel_id: Option<Option<Snowflake>>,
    /// When the timeout expires, up to 28 days in the future. ``Some(None)`` removes the
    /// timeout.
    #[serde(skip_serializing_if = "is_none")]
    pub communication_disabled_until: Option<Option<Timestamp>>,
    /// The flags to set.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<GuildMemberFlags>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to edit the client's own member.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyCurrentMember {
    /// The nickname.
    #[serde(skip_serializing_if = "is_none")]
    pub nick: Option<Option<String>>,
    /// The guild banner, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub banner: Option<Option<String>>,
    /// The guild avatar, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub avatar: Option<Option<String>>,
    /// The guild bio.
    #[serde(skip_serializing_if = "is_none")]
    pub bio: Option<Option<String>>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The parameters used to fetch bans. Only ``before`` is used if both ``before`` and ``after``
/// are set.
#[derive(Debug, Clone, Default)]
pub struct GetGuildBans {
    /// The number of bans to fetch, up to 1000.
    pub limit: Option<u16>,
    /// Only return results whose ID comes before this one.
    pub before: Option<Snowflake>,
    /// Only return results whose ID comes after this one.
    pub after: Option<Snowflake>,
}

/// The parameters used to create or edit a role.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RoleParams {
    /// The name.
    #[serde(skip_serializing_if = "is_none")]
    pub name: Option<String>,
    /// The permissions.
    #[serde(skip_serializing_if = "is_none")]
    pub permissions: Option<Permissions>,
    /// The colours used to display the role.
    #[serde(skip_serializing_if = "is_none")]
    pub colors: Option<RoleColors>,
    /// Whether members with this role are shown separately in the member list.
    #[serde(skip_serializing_if = "is_none")]
    pub hoist: Option<bool>,
    /// The icon of the role, as a data URI.
    #[serde(skip_serializing_if = "is_none")]
    pub icon: Option<Option<String>>,
    /// The Unicode emoji shown as the role's icon.
    #[serde(skip_serializing_if = "is_none")]
    pub unicode_emoji: Option<Option<String>>,
    /// Whether Discord allows users to mention this role.
    #[serde(skip_serializing_if = "is_none")]
    pub mentionable: Option<bool>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

/// The new position of a role.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RolePosition {
    /// The ID of the role.
    pub id: Snowflake,
    /// The position in the list.
    #[serde(skip_serializing_if = "is_none")]
    pub position: Option<Option<i64>>,
}

/// The parameters used to prune members.
#[derive(Debug, Clone, Serialize)]
pub struct BeginGuildPrune {
    /// The number of days a member must have been inactive for, between 1 and 30.
    pub days: u8,
    /// Whether to return the number of removed members. This is discouraged for large guilds.
    pub compute_prune_count: bool,
    /// The IDs of roles to include. Members with other roles are never pruned.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub include_roles: Vec<Snowflake>,
    /// The reason that shows up on the audit log.
    #[serde(skip)]
    pub reason: Option<String>,
}

impl Default for BeginGuildPrune {
    fn default() -> Self {
        Self {
            days: 7,
            compute_prune_count: true,
            include_roles: Vec::new(),
            reason: None,
        }
    }
}

/// The parameters used to add a user to a guild.
#[derive(Clone, Default, Serialize)]
pub struct AddGuildMember {
    /// The access token of the user, with the scope ``guilds.join``.
    pub access_token: String,
    /// The nickname.
    #[serde(skip_serializing_if = "is_none")]
    pub nick: Option<String>,
    /// The IDs of the roles the member gets.
    #[serde(skip_serializing_if = "is_none")]
    pub roles: Option<Vec<Snowflake>>,
    /// Whether the member is muted in voice channels.
    #[serde(skip_serializing_if = "is_none")]
    pub mute: Option<bool>,
    /// Whether the member is deafened in voice channels.
    #[serde(skip_serializing_if = "is_none")]
    pub deaf: Option<bool>,
}

impl Http {
    /// Fetches a guild.
    ///
    /// `GET /guilds/{guild.id}`; `with_counts` adds approximate member/presence counts.
    pub async fn get_guild(&self, guild_id: Snowflake, with_counts: bool) -> Result<Guild> {
        let request = Request::get(format!("/guilds/{guild_id}"))
            .query_opt("with_counts", with_counts.then_some(true));
        self.request(request).await
    }

    /// Fetches the preview of a guild.
    ///
    /// `GET /guilds/{guild.id}/preview`
    pub async fn get_guild_preview(&self, guild_id: Snowflake) -> Result<GuildPreview> {
        self.request(Request::get(format!("/guilds/{guild_id}/preview")))
            .await
    }

    /// Edits a guild.
    ///
    /// `PATCH /guilds/{guild.id}` (`MANAGE_GUILD`).
    pub async fn modify_guild(&self, guild_id: Snowflake, params: &ModifyGuild) -> Result<Guild> {
        let request = Request::patch(format!("/guilds/{guild_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Fetches the channels of a guild.
    ///
    /// `GET /guilds/{guild.id}/channels` (threads not included).
    pub async fn get_guild_channels(&self, guild_id: Snowflake) -> Result<Vec<Channel>> {
        let channels: Vec<Channel> = self
            .request(Request::get(format!("/guilds/{guild_id}/channels")))
            .await?;
        Ok(channels.in_guild(guild_id))
    }

    /// Creates a channel in a guild.
    ///
    /// `POST /guilds/{guild.id}/channels` (`MANAGE_CHANNELS`).
    pub async fn create_guild_channel(
        &self,
        guild_id: Snowflake,
        params: &CreateGuildChannel,
    ) -> Result<Channel> {
        let request = Request::post(format!("/guilds/{guild_id}/channels"))
            .json(params)?
            .reason(params.reason.clone());
        let channel: Channel = self.request(request).await?;
        Ok(channel.in_guild(guild_id))
    }

    /// Changes the positions of the channels of a guild.
    ///
    /// `PATCH /guilds/{guild.id}/channels` (`MANAGE_CHANNELS`).
    pub async fn modify_guild_channel_positions(
        &self,
        guild_id: Snowflake,
        positions: &[ChannelPosition],
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::patch(format!("/guilds/{guild_id}/channels"))
            .json(positions)?
            .reason(reason);
        self.request(request).await
    }

    /// Fetches the active threads of a guild.
    ///
    /// `GET /guilds/{guild.id}/threads/active`
    pub async fn list_active_guild_threads(&self, guild_id: Snowflake) -> Result<ThreadList> {
        self.request(Request::get(format!("/guilds/{guild_id}/threads/active")))
            .await
    }

    /// Fetches a member of a guild.
    ///
    /// `GET /guilds/{guild.id}/members/{user.id}`
    pub async fn get_guild_member(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
    ) -> Result<Member> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/members/{user_id}"
        )))
        .await
        .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Fetches a page of members of a guild.
    ///
    /// `GET /guilds/{guild.id}/members`: one page (`limit` 1-1000, default 1),
    /// after the given user ID. Needs the `GUILD_MEMBERS` intent enabled.
    pub async fn list_guild_members(
        &self,
        guild_id: Snowflake,
        limit: Option<u16>,
        after: Option<Snowflake>,
    ) -> Result<Vec<Member>> {
        let request = Request::get(format!("/guilds/{guild_id}/members"))
            .query_opt("limit", limit)
            .query_opt("after", after);
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Fetches every member of a guild. This makes multiple requests for large guilds.
    pub async fn list_all_guild_members(&self, guild_id: Snowflake) -> Result<Vec<Member>> {
        let mut members = Vec::new();
        let mut after = None;
        loop {
            let page = self.list_guild_members(guild_id, Some(1000), after).await?;
            let count = page.len();
            after = page
                .iter()
                .filter_map(|m| m.user.as_ref().map(|u| u.id))
                .max();
            members.extend(page);
            if count < 1000 || after.is_none() {
                return Ok(members);
            }
        }
    }

    /// Searches for members whose username or nickname starts with the given text.
    ///
    /// `GET /guilds/{guild.id}/members/search`: username/nickname prefix match.
    pub async fn search_guild_members(
        &self,
        guild_id: Snowflake,
        query: &str,
        limit: Option<u16>,
    ) -> Result<Vec<Member>> {
        let request = Request::get(format!("/guilds/{guild_id}/members/search"))
            .query("query", query)
            .query_opt("limit", limit);
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Fetches the permissions of a member in a guild.
    ///
    /// `GET /guilds/{guild.id}/permissions/member/{user.id}`: guild-level
    /// permissions (roles + `@everyone`).
    pub async fn get_guild_member_permissions(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
    ) -> Result<Permissions> {
        let response: PermissionsResponse = self
            .request(Request::get(format!(
                "/guilds/{guild_id}/permissions/member/{user_id}"
            )))
            .await?;
        Ok(response.permissions)
    }

    /// Edits a member of a guild.
    ///
    /// `PATCH /guilds/{guild.id}/members/{user.id}`
    pub async fn modify_guild_member(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        params: &ModifyGuildMember,
    ) -> Result<Member> {
        let request = Request::patch(format!("/guilds/{guild_id}/members/{user_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Edits the client's own member in a guild.
    ///
    /// `PATCH /guilds/{guild.id}/members/@me`
    pub async fn modify_current_member(
        &self,
        guild_id: Snowflake,
        params: &ModifyCurrentMember,
    ) -> Result<Member> {
        let request = Request::patch(format!("/guilds/{guild_id}/members/@me"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Adds a role to a member.
    ///
    /// `PUT /guilds/{guild.id}/members/{user.id}/roles/{role.id}` (`MANAGE_ROLES`).
    pub async fn add_guild_member_role(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        role_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::put(format!(
            "/guilds/{guild_id}/members/{user_id}/roles/{role_id}"
        ))
        .reason(reason);
        self.request(request).await
    }

    /// Removes a role from a member.
    ///
    /// `DELETE /guilds/{guild.id}/members/{user.id}/roles/{role.id}` (`MANAGE_ROLES`).
    pub async fn remove_guild_member_role(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        role_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!(
            "/guilds/{guild_id}/members/{user_id}/roles/{role_id}"
        ))
        .reason(reason);
        self.request(request).await
    }

    /// Kicks a member from a guild.
    ///
    /// `DELETE /guilds/{guild.id}/members/{user.id}`: kick (`KICK_MEMBERS`).
    pub async fn remove_guild_member(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request =
            Request::delete(format!("/guilds/{guild_id}/members/{user_id}")).reason(reason);
        self.request(request).await
    }

    /// Fetches a page of bans of a guild.
    ///
    /// `GET /guilds/{guild.id}/bans`
    pub async fn get_guild_bans(
        &self,
        guild_id: Snowflake,
        params: &GetGuildBans,
    ) -> Result<Vec<Ban>> {
        let request = Request::get(format!("/guilds/{guild_id}/bans"))
            .query_opt("limit", params.limit)
            .query_opt("before", params.before)
            .query_opt("after", params.after);
        self.request(request).await
    }

    /// Fetches the ban of a user.
    ///
    /// `GET /guilds/{guild.id}/bans/{user.id}`
    pub async fn get_guild_ban(&self, guild_id: Snowflake, user_id: Snowflake) -> Result<Ban> {
        self.request(Request::get(format!("/guilds/{guild_id}/bans/{user_id}")))
            .await
    }

    /// Bans a user from a guild.
    ///
    /// `PUT /guilds/{guild.id}/bans/{user.id}` (`BAN_MEMBERS`).
    /// `delete_message_seconds`: 0-604800.
    pub async fn create_guild_ban(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        delete_message_seconds: Option<u32>,
        reason: Option<&str>,
    ) -> Result<()> {
        let mut body = serde_json::Map::new();
        if let Some(seconds) = delete_message_seconds {
            body.insert("delete_message_seconds".into(), seconds.into());
        }
        let request = Request::put(format!("/guilds/{guild_id}/bans/{user_id}"))
            .json(&body)?
            .reason(reason);
        self.request(request).await
    }

    /// Unbans a user from a guild.
    ///
    /// `DELETE /guilds/{guild.id}/bans/{user.id}`
    pub async fn remove_guild_ban(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!("/guilds/{guild_id}/bans/{user_id}")).reason(reason);
        self.request(request).await
    }

    /// Bans multiple users from a guild.
    ///
    /// `POST /guilds/{guild.id}/bulk-ban`: up to 200 users (`BAN_MEMBERS` and
    /// `MANAGE_GUILD`).
    pub async fn bulk_guild_ban(
        &self,
        guild_id: Snowflake,
        user_ids: &[Snowflake],
        delete_message_seconds: Option<u32>,
        reason: Option<&str>,
    ) -> Result<BulkBanResponse> {
        let mut body = json_map!({ "user_ids": user_ids });
        if let Some(seconds) = delete_message_seconds {
            body.insert("delete_message_seconds".into(), seconds.into());
        }
        let request = Request::post(format!("/guilds/{guild_id}/bulk-ban"))
            .json(&body)?
            .reason(reason);
        self.request(request).await
    }

    /// Fetches the roles of a guild.
    ///
    /// `GET /guilds/{guild.id}/roles`
    pub async fn get_guild_roles(&self, guild_id: Snowflake) -> Result<Vec<Role>> {
        self.request(Request::get(format!("/guilds/{guild_id}/roles")))
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Fetches a role of a guild.
    ///
    /// `GET /guilds/{guild.id}/roles/{role.id}`
    pub async fn get_guild_role(&self, guild_id: Snowflake, role_id: Snowflake) -> Result<Role> {
        self.request(Request::get(format!("/guilds/{guild_id}/roles/{role_id}")))
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Fetches the number of members each role has.
    ///
    /// `GET /guilds/{guild.id}/roles/member-counts` (excludes `@everyone`).
    pub async fn get_guild_role_member_counts(
        &self,
        guild_id: Snowflake,
    ) -> Result<HashMap<Snowflake, u64>> {
        self.request(Request::get(format!(
            "/guilds/{guild_id}/roles/member-counts"
        )))
        .await
    }

    /// Fetches the permissions of a role.
    ///
    /// `GET /guilds/{guild.id}/permissions/role/{role.id}`
    pub async fn get_guild_role_permissions(
        &self,
        guild_id: Snowflake,
        role_id: Snowflake,
    ) -> Result<Permissions> {
        let response: PermissionsResponse = self
            .request(Request::get(format!(
                "/guilds/{guild_id}/permissions/role/{role_id}"
            )))
            .await?;
        Ok(response.permissions)
    }

    /// Creates a role in a guild.
    ///
    /// `POST /guilds/{guild.id}/roles` (`MANAGE_ROLES`).
    pub async fn create_guild_role(
        &self,
        guild_id: Snowflake,
        params: &RoleParams,
    ) -> Result<Role> {
        let request = Request::post(format!("/guilds/{guild_id}/roles"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Changes the positions of the roles of a guild.
    ///
    /// `PATCH /guilds/{guild.id}/roles`: returns every role of the guild.
    pub async fn modify_guild_role_positions(
        &self,
        guild_id: Snowflake,
        positions: &[RolePosition],
        reason: Option<&str>,
    ) -> Result<Vec<Role>> {
        let request = Request::patch(format!("/guilds/{guild_id}/roles"))
            .json(positions)?
            .reason(reason);
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Edits a role.
    ///
    /// `PATCH /guilds/{guild.id}/roles/{role.id}`
    pub async fn modify_guild_role(
        &self,
        guild_id: Snowflake,
        role_id: Snowflake,
        params: &RoleParams,
    ) -> Result<Role> {
        let request = Request::patch(format!("/guilds/{guild_id}/roles/{role_id}"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request)
            .await
            .map(|value| InGuild::in_guild(value, guild_id))
    }

    /// Deletes a role.
    ///
    /// `DELETE /guilds/{guild.id}/roles/{role.id}`
    pub async fn delete_guild_role(
        &self,
        guild_id: Snowflake,
        role_id: Snowflake,
        reason: Option<&str>,
    ) -> Result<()> {
        let request = Request::delete(format!("/guilds/{guild_id}/roles/{role_id}")).reason(reason);
        self.request(request).await
    }

    /// Fetches the number of members that would be removed by a prune.
    ///
    /// `GET /guilds/{guild.id}/prune`
    pub async fn get_guild_prune_count(
        &self,
        guild_id: Snowflake,
        days: Option<u8>,
        include_roles: &[Snowflake],
    ) -> Result<PruneCount> {
        let roles = include_roles
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let request = Request::get(format!("/guilds/{guild_id}/prune"))
            .query_opt("days", days)
            .query_opt("include_roles", (!roles.is_empty()).then_some(roles));
        self.request(request).await
    }

    /// Removes inactive members from a guild.
    ///
    /// `POST /guilds/{guild.id}/prune`
    pub async fn begin_guild_prune(
        &self,
        guild_id: Snowflake,
        params: &BeginGuildPrune,
    ) -> Result<PruneCount> {
        let request = Request::post(format!("/guilds/{guild_id}/prune"))
            .json(params)?
            .reason(params.reason.clone());
        self.request(request).await
    }

    /// Fetches the voice regions available to a guild.
    ///
    /// `GET /guilds/{guild.id}/regions`
    pub async fn get_guild_voice_regions(&self, guild_id: Snowflake) -> Result<Vec<VoiceRegion>> {
        self.request(Request::get(format!("/guilds/{guild_id}/regions")))
            .await
    }

    /// Fetches the invites of a guild.
    ///
    /// `GET /guilds/{guild.id}/invites`
    pub async fn get_guild_invites(&self, guild_id: Snowflake) -> Result<Vec<Invite>> {
        self.request(Request::get(format!("/guilds/{guild_id}/invites")))
            .await
    }

    /// Adds a user to a guild with their access token, which needs the scope ``guilds.join``. Returns ``None`` if they are already a member.
    ///
    /// `PUT /guilds/{guild.id}/members/{user.id}`
    pub async fn add_guild_member(
        &self,
        guild_id: Snowflake,
        user_id: Snowflake,
        params: &AddGuildMember,
    ) -> Result<Option<Member>> {
        let member: Option<Member> = self
            .request(Request::put(format!("/guilds/{guild_id}/members/{user_id}")).json(params)?)
            .await?;
        Ok(member.map(|member| member.in_guild(guild_id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nullable_fields() {
        let params = ModifyGuildMember {
            nick: Some(None),
            roles: Some(vec![Snowflake(1)]),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(&params).unwrap(),
            serde_json::json!({"nick": null, "roles": ["1"]})
        );
    }
}
