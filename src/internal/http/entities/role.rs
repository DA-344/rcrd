//! The methods of roles.

use bon::bon;

use crate::internal::error::{Error, Result};
use crate::internal::http::{RoleParams, RolePosition};
use crate::internal::models::{Permissions, Role, RoleColors, Snowflake};

impl Role {
    /// Returns the ID of the guild the role belongs to.
    fn guild(&self) -> Result<Snowflake> {
        self.guild_id.ok_or(Error::MissingField("guild_id"))
    }
}

#[bon]
impl Role {
    /// Edits the role. Only the given parameters are changed.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn edit(
        &self,
        #[builder(into)] name: Option<String>,
        permissions: Option<Permissions>,
        colors: Option<RoleColors>,
        hoist: Option<bool>,
        mentionable: Option<bool>,
        #[builder(into)] icon: Option<String>,
        #[builder(into)] unicode_emoji: Option<String>,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Role> {
        let params = RoleParams {
            name,
            permissions,
            colors,
            hoist,
            icon: icon.map(Some),
            unicode_emoji: unicode_emoji.map(Some),
            mentionable,
            reason,
        };
        self.http()?
            .modify_guild_role(self.guild()?, self.id, &params)
            .await
    }

    /// Moves the role to another position, and returns every role of the guild.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn move_to(
        &self,
        #[builder(start_fn)] position: i64,
        #[builder(into)] reason: Option<String>,
    ) -> Result<Vec<Role>> {
        let positions = [RolePosition {
            id: self.id,
            position: Some(Some(position)),
        }];
        self.http()?
            .modify_guild_role_positions(self.guild()?, &positions, reason.as_deref())
            .await
    }

    /// Deletes the role.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn delete(&self, #[builder(into)] reason: Option<String>) -> Result<()> {
        self.http()?
            .delete_guild_role(self.guild()?, self.id, reason.as_deref())
            .await
    }
}
