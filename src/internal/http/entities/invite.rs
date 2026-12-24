//! The methods of invites.

use crate::internal::error::Result;
use crate::internal::models::{Invite, InviteTargetUsersJob, Snowflake};

impl Invite {
    /// Fetches the IDs of the users who can accept the invite.
    pub async fn target_users(&self) -> Result<Vec<Snowflake>> {
        self.http()?.get_invite_target_users(&self.code).await
    }

    /// Replaces the users who can accept the invite. Discord processes them in the background.
    pub async fn edit_target_users(&self, user_ids: &[Snowflake]) -> Result<()> {
        self.http()?
            .update_invite_target_users(&self.code, user_ids)
            .await
    }

    /// Fetches the progress of the last change to the users who can accept the invite.
    pub async fn target_users_job(&self) -> Result<InviteTargetUsersJob> {
        self.http()?
            .get_invite_target_users_job_status(&self.code)
            .await
    }

    /// Allows more users to accept the invite.
    pub async fn add_target_users(&self, user_ids: &[Snowflake]) -> Result<()> {
        match user_ids {
            [user_id] => {
                self.http()?
                    .add_invite_target_user(&self.code, *user_id)
                    .await
            }
            _ => {
                self.http()?
                    .bulk_add_invite_target_users(&self.code, user_ids)
                    .await
            }
        }
    }

    /// Stops allowing users to accept the invite.
    pub async fn remove_target_users(&self, user_ids: &[Snowflake]) -> Result<()> {
        match user_ids {
            [user_id] => {
                self.http()?
                    .remove_invite_target_user(&self.code, *user_id)
                    .await
            }
            _ => {
                self.http()?
                    .bulk_delete_invite_target_users(&self.code, user_ids)
                    .await
            }
        }
    }

    /// Deletes the invite.
    pub async fn delete(&self, reason: Option<&str>) -> Result<Invite> {
        self.http()?.delete_invite(&self.code, reason).await
    }
}
