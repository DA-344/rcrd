//! The methods of members.

use bon::bon;

use crate::internal::error::{Error, Result};
use crate::internal::http::ModifyGuildMember;
use crate::internal::models::{Guild, GuildMemberFlags, Member, Permissions, Snowflake, Timestamp};

impl Member {
    /// Returns the IDs of the guild and the user.
    fn ids(&self) -> Result<(Snowflake, Snowflake)> {
        let guild_id = self.guild_id.ok_or(Error::MissingField("guild_id"))?;
        let user_id = self
            .user
            .as_ref()
            .map(|user| user.id)
            .ok_or(Error::MissingField("user"))?;
        Ok((guild_id, user_id))
    }

    /// Returns the ID of the user, if the user is known.
    pub fn user_id(&self) -> Option<Snowflake> {
        self.user.as_ref().map(|user| user.id)
    }

    /// Returns the string used to mention the member, if the user is known.
    pub fn mention(&self) -> Option<String> {
        self.user_id().map(|id| format!("<@{id}>"))
    }

    /// Edits the member with the given parameters.
    async fn modify(&self, params: ModifyGuildMember) -> Result<Member> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?
            .modify_guild_member(guild_id, user_id, &params)
            .await
    }

    /// Changes the member's nickname, or removes it if it is ``None``.
    pub async fn set_nick(&self, nick: Option<&str>) -> Result<Member> {
        self.modify(ModifyGuildMember {
            nick: Some(nick.map(str::to_owned)),
            ..Default::default()
        })
        .await
    }

    /// Fetches the permissions of the member in the guild. Channel overwrites are not included.
    pub async fn permissions(&self) -> Result<Permissions> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?
            .get_guild_member_permissions(guild_id, user_id)
            .await
    }

    /// Fetches the guild the member belongs to.
    pub async fn fetch_guild(&self) -> Result<Guild> {
        let guild_id = self.guild_id.ok_or(Error::MissingField("guild_id"))?;
        self.http()?.get_guild(guild_id, false).await
    }

    /// Fetches the member again.
    pub async fn refresh(&self) -> Result<Member> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?.get_guild_member(guild_id, user_id).await
    }
}

#[bon]
impl Member {
    /// Edits the member. Only the given parameters are changed.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] nick: Option<String>,
        /// The IDs of the member's new roles.
        roles: Option<Vec<Snowflake>>,
        mute: Option<bool>,
        deaf: Option<bool>,
        /// The ID of the voice channel to move the member to.
        channel_id: Option<Snowflake>,
        flags: Option<GuildMemberFlags>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Member> {
        self.modify(ModifyGuildMember {
            nick: nick.map(Some),
            roles,
            mute,
            deaf,
            channel_id: channel_id.map(Some),
            flags,
            reason,
            ..Default::default()
        })
        .await
    }

    /// Kicks the member from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn kick(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?
            .remove_guild_member(guild_id, user_id, reason.as_deref())
            .await
    }

    /// Bans the member from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn ban(
        &self,
        /// The number of seconds of messages to delete from the member, up to 604800 (7 days).
        delete_message_seconds: Option<u32>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?
            .create_guild_ban(guild_id, user_id, delete_message_seconds, reason.as_deref())
            .await
    }

    /// Unbans the user from the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn unban(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?
            .remove_guild_ban(guild_id, user_id, reason.as_deref())
            .await
    }

    /// Adds a role to the member.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn add_role(
        &self,
        #[builder(start_fn)] role_id: Snowflake,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?
            .add_guild_member_role(guild_id, user_id, role_id, reason.as_deref())
            .await
    }

    /// Removes a role from the member.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn remove_role(
        &self,
        #[builder(start_fn)] role_id: Snowflake,
        #[builder(into)] reason: Option<String>,
    ) -> Result<()> {
        let (guild_id, user_id) = self.ids()?;
        self.http()?
            .remove_guild_member_role(guild_id, user_id, role_id, reason.as_deref())
            .await
    }

    /// Times out the member until the given ISO 8601 timestamp, up to 28 days in the future.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn timeout(
        &self,
        #[builder(start_fn, into)] until: Timestamp,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Member> {
        self.modify(ModifyGuildMember {
            communication_disabled_until: Some(Some(until)),
            reason,
            ..Default::default()
        })
        .await
    }

    /// Removes the member's timeout.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn remove_timeout(&self, #[builder(into)] reason: Option<String>) -> Result<Member> {
        self.modify(ModifyGuildMember {
            communication_disabled_until: Some(None),
            reason,
            ..Default::default()
        })
        .await
    }

    /// Moves the member to another voice channel.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn move_to(
        &self,
        #[builder(start_fn)] channel_id: Snowflake,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Member> {
        self.modify(ModifyGuildMember {
            channel_id: Some(Some(channel_id)),
            reason,
            ..Default::default()
        })
        .await
    }

    /// Disconnects the member from voice.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn disconnect(&self, #[builder(into)] reason: Option<String>) -> Result<Member> {
        self.modify(ModifyGuildMember {
            channel_id: Some(None),
            reason,
            ..Default::default()
        })
        .await
    }
}
