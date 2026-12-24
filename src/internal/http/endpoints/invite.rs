//! Invite Resource endpoints.

use crate::internal::error::Result;
use crate::internal::http::route::{Body, FileField, FileUpload};
use crate::internal::http::{Http, Request};
use crate::internal::macros::json_map;
use crate::internal::models::emoji::percent_encode;
use crate::internal::models::{Invite, InviteTargetUsersJob, Snowflake};

impl Http {
    /// Fetches an invite.
    ///
    /// `GET /invites/{invite.code}`
    pub async fn get_invite(&self, code: &str, with_counts: bool) -> Result<Invite> {
        let request = Request::get(format!("/invites/{}", percent_encode(code)))
            .query("with_counts", with_counts);
        self.request(request).await
    }

    /// Deletes an invite.
    ///
    /// `DELETE /invites/{invite.code}`
    pub async fn delete_invite(&self, code: &str, reason: Option<&str>) -> Result<Invite> {
        let request = Request::delete(format!("/invites/{}", percent_encode(code))).reason(reason);
        self.request(request).await
    }

    /// Fetches the IDs of the users who can accept an invite.
    ///
    /// `GET /invites/{invite.code}/target-users`
    pub async fn get_invite_target_users(&self, code: &str) -> Result<Vec<Snowflake>> {
        let request = Request::get(format!("/invites/{}/target-users", percent_encode(code)));
        let body = self.request_bytes(request).await?;
        // The body is a CSV file. Its first line is the name of the column.
        Ok(String::from_utf8_lossy(&body)
            .lines()
            .filter_map(|line| line.trim().trim_matches('"').parse().ok().map(Snowflake))
            .collect())
    }

    /// Replaces the users who can accept an invite. Discord processes them in the background.
    ///
    /// `PUT /invites/{invite.code}/target-users`
    pub async fn update_invite_target_users(
        &self,
        code: &str,
        user_ids: &[Snowflake],
    ) -> Result<()> {
        let mut request = Request::put(format!("/invites/{}/target-users", percent_encode(code)));
        let mut csv = String::from("user_id\n");
        for id in user_ids {
            csv.push_str(&format!("{id}\n"));
        }
        request.body = Body::Multipart {
            payload_json: None,
            fields: Vec::new(),
            files: vec![FileUpload::new("users.csv", csv).content_type("text/csv")],
            file_field: FileField::Named("target_users_file"),
        };
        self.request(request).await
    }

    /// Fetches the progress of the last change to the users who can accept an invite.
    ///
    /// `GET /invites/{invite.code}/target-users/job-status`
    pub async fn get_invite_target_users_job_status(
        &self,
        code: &str,
    ) -> Result<InviteTargetUsersJob> {
        let request = Request::get(format!(
            "/invites/{}/target-users/job-status",
            percent_encode(code)
        ));
        self.request(request).await
    }

    /// Allows more users to accept an invite.
    ///
    /// `POST /invites/{invite.code}/target-users/bulk-add`
    pub async fn bulk_add_invite_target_users(
        &self,
        code: &str,
        user_ids: &[Snowflake],
    ) -> Result<()> {
        let request = Request::post(format!(
            "/invites/{}/target-users/bulk-add",
            percent_encode(code)
        )); // Adding a user again does not do anything.
        self.request(
            request
                .json(&json_map!({ "user_ids": user_ids }))?
                .retry(true),
        )
        .await
    }

    /// Stops allowing users to accept an invite.
    ///
    /// `POST /invites/{invite.code}/target-users/bulk-delete`
    pub async fn bulk_delete_invite_target_users(
        &self,
        code: &str,
        user_ids: &[Snowflake],
    ) -> Result<()> {
        let request = Request::post(format!(
            "/invites/{}/target-users/bulk-delete",
            percent_encode(code)
        ));
        self.request(
            request
                .json(&json_map!({ "user_ids": user_ids }))?
                .retry(true),
        )
        .await
    }

    /// Allows a user to accept an invite.
    ///
    /// `PUT /invites/{invite.code}/target-users/{user.id}`
    pub async fn add_invite_target_user(&self, code: &str, user_id: Snowflake) -> Result<()> {
        let request = Request::put(format!(
            "/invites/{}/target-users/{user_id}",
            percent_encode(code)
        ));
        self.request(request).await
    }

    /// Stops allowing a user to accept an invite.
    ///
    /// `DELETE /invites/{invite.code}/target-users/{user.id}`
    pub async fn remove_invite_target_user(&self, code: &str, user_id: Snowflake) -> Result<()> {
        let request = Request::delete(format!(
            "/invites/{}/target-users/{user_id}",
            percent_encode(code)
        ));
        self.request(request).await
    }
}
