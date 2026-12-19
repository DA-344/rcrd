//! Application Identity Profile endpoints (ported from the original
//! `ApplicationIdentityProfile::update`).

use serde::Serialize;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::models::emoji::percent_encode;
use crate::internal::models::{
    ApplicationIdentityProfile, ApplicationIdentityProfileData, Snowflake,
};

/// The parameters used to update an application identity profile.
#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateApplicationIdentityProfile {
    /// The user's name in the application.
    #[serde(skip_serializing_if = "is_none")]
    pub username: Option<String>,
    /// The data displayed on the profile. The stored data is replaced entirely.
    #[serde(skip_serializing_if = "is_none")]
    pub data: Option<ApplicationIdentityProfileData>,
}

impl Http {
    /// Updates the profile the application stores for a user.
    ///
    /// `PATCH /applications/{application_id}/users/{user_id}/identities/{provider_issued_user_id}/profile`.
    ///
    /// Discord answers `201` with the profile on the first write and `204` on
    /// later updates, hence the `Option`.
    pub async fn update_application_identity_profile(
        &self,
        user_id: Snowflake,
        provider_issued_user_id: &str,
        params: &UpdateApplicationIdentityProfile,
    ) -> Result<Option<ApplicationIdentityProfile>> {
        let application_id = self.application_id().await?;
        let path = format!(
            "/applications/{application_id}/users/{user_id}/identities/{}/profile",
            percent_encode(provider_issued_user_id)
        );
        self.request(Request::patch(path).json(params)?).await
    }

    /// Fetches the profile the application stores for a user.
    ///
    /// `GET /applications/{application_id}/users/{user_id}/identities/{provider_issued_user_id}/profile`
    pub async fn get_application_identity_profile(
        &self,
        user_id: Snowflake,
        provider_issued_user_id: &str,
    ) -> Result<ApplicationIdentityProfile> {
        let application_id = self.application_id().await?;
        let path = format!(
            "/applications/{application_id}/users/{user_id}/identities/{}/profile",
            percent_encode(provider_issued_user_id)
        );
        let mut profile: ApplicationIdentityProfile = self.request(Request::get(path)).await?;
        profile.user_id = Some(user_id);
        profile.provider_issued_user_id = Some(provider_issued_user_id.to_owned());
        Ok(profile)
    }
}
