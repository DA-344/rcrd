//! The methods of application identity profiles.

use bon::bon;

use crate::internal::error::{Error, Result};
use crate::internal::http::UpdateApplicationIdentityProfile;
use crate::internal::models::{
    ApplicationIdentityProfile, ApplicationIdentityProfileData, Snowflake,
};

#[bon]
impl ApplicationIdentityProfile {
    /// Updates this profile, like the original `update()`:
    ///
    /// ```no_run
    /// # async fn demo(profile: rcrd::internal::models::ApplicationIdentityProfile) -> rcrd::internal::Result<()> {
    /// let profile = profile.update().username("new name").await?;
    /// # Ok(()) }
    /// ```
    ///
    /// `user_id` / `provider_issued_user_id` default to the ones the profile
    /// was fetched with. Sending `data` replaces all stored data. Discord
    /// answers 204 after the first write, so the returned profile is this one
    /// with the changes applied in that case.
    #[builder(derive(IntoFuture(Box)))]
    pub async fn update(
        &self,
        user_id: Option<Snowflake>,
        #[builder(into)] provider_issued_user_id: Option<String>,
        #[builder(into)] username: Option<String>,
        data: Option<ApplicationIdentityProfileData>,
    ) -> Result<ApplicationIdentityProfile> {
        let user_id = user_id
            .or(self.user_id)
            .ok_or(Error::MissingField("user_id"))?;
        let issued = provider_issued_user_id
            .or_else(|| self.provider_issued_user_id.clone())
            .ok_or(Error::MissingField("provider_issued_user_id"))?;
        let params = UpdateApplicationIdentityProfile { username, data };
        let http = self.http()?;
        let mut profile = match http
            .update_application_identity_profile(user_id, &issued, &params)
            .await?
        {
            Some(profile) => profile,
            None => {
                let mut profile = self.clone();
                if let Some(username) = params.username {
                    profile.username = Some(username);
                }
                if let Some(data) = params.data {
                    profile.data = Some(data);
                }
                profile
            }
        };
        profile.user_id = Some(user_id);
        profile.provider_issued_user_id = Some(issued);
        Ok(profile)
    }
}
