//! Application endpoints: the application of the bot, linked roles and identity profiles.

use serde::Serialize;
use serde_json::Value;

use super::is_none;
use crate::internal::error::Result;
use crate::internal::http::{Http, Request};
use crate::internal::models::emoji::percent_encode;
use crate::internal::models::{
    ActivityInstance, Application, ApplicationIdentityProfile, ApplicationIdentityProfileData,
    AuthorizationInfo, EventWebhooksStatus, InstallParams, OpenIdUser, RoleConnection,
    RoleConnectionMetadata, Snowflake,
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

/// The parameters used to edit the application of the bot.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ModifyCurrentApplication {
    /// The description.
    #[serde(skip_serializing_if = "is_none")]
    pub description: Option<String>,
    /// The icon, as a data URI. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub icon: Option<Option<String>>,
    /// The cover image, as a data URI. ``Some(None)`` removes it.
    #[serde(skip_serializing_if = "is_none")]
    pub cover_image: Option<Option<String>>,
    /// The flags. Only the ones for intents with limited access can be changed.
    #[serde(skip_serializing_if = "is_none")]
    pub flags: Option<u64>,
    /// The tags that describe the application, up to 5.
    #[serde(skip_serializing_if = "is_none")]
    pub tags: Option<Vec<String>>,
    /// The URL that receives interactions. ``Some(None)`` receives them from the gateway.
    #[serde(skip_serializing_if = "is_none")]
    pub interactions_endpoint_url: Option<Option<String>>,
    /// The URL users open to connect their account for linked roles.
    #[serde(skip_serializing_if = "is_none")]
    pub role_connections_verification_url: Option<Option<String>>,
    /// The URL used to add the application, instead of the default one.
    #[serde(skip_serializing_if = "is_none")]
    pub custom_install_url: Option<Option<String>>,
    /// The scopes and permissions the application asks for when it is added.
    #[serde(skip_serializing_if = "is_none")]
    pub install_params: Option<Option<InstallParams>>,
    /// The settings of each way to install the application, as JSON.
    #[serde(skip_serializing_if = "is_none")]
    pub integration_types_config: Option<serde_json::Value>,
    /// The URL that receives webhook events.
    #[serde(skip_serializing_if = "is_none")]
    pub event_webhooks_url: Option<Option<String>>,
    /// Whether webhook events are enabled.
    #[serde(skip_serializing_if = "is_none")]
    pub event_webhooks_status: Option<EventWebhooksStatus>,
    /// The types of webhook events to receive.
    #[serde(skip_serializing_if = "is_none")]
    pub event_webhooks_types: Option<Vec<String>>,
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

    /// Fetches the application of the bot, including its owner.
    ///
    /// `GET /applications/@me`
    pub async fn get_current_application(&self) -> Result<Application> {
        self.request(Request::get("/applications/@me")).await
    }

    /// Edits the application of the bot.
    ///
    /// `PATCH /applications/@me`
    pub async fn modify_current_application(
        &self,
        params: &ModifyCurrentApplication,
    ) -> Result<Application> {
        self.request(Request::patch("/applications/@me").json(params)?)
            .await
    }

    /// Fetches the values guilds can use as requirements for linked roles.
    ///
    /// `GET /applications/{application.id}/role-connections/metadata`
    pub async fn get_role_connection_metadata(&self) -> Result<Vec<RoleConnectionMetadata>> {
        let application_id = self.application_id().await?;
        let path = format!("/applications/{application_id}/role-connections/metadata");
        self.request(Request::get(path)).await
    }

    /// Replaces the values guilds can use as requirements for linked roles. There can be up to 5.
    ///
    /// `PUT /applications/{application.id}/role-connections/metadata`
    pub async fn update_role_connection_metadata(
        &self,
        metadata: &[RoleConnectionMetadata],
    ) -> Result<Vec<RoleConnectionMetadata>> {
        let application_id = self.application_id().await?;
        let path = format!("/applications/{application_id}/role-connections/metadata");
        self.request(Request::put(path).json(metadata)?).await
    }

    /// Fetches an activity that is running.
    ///
    /// `GET /applications/{application.id}/activity-instances/{instance_id}`
    pub async fn get_activity_instance(&self, instance_id: &str) -> Result<ActivityInstance> {
        let application_id = self.application_id().await?;
        let path = format!(
            "/applications/{application_id}/activity-instances/{}",
            percent_encode(instance_id)
        );
        self.request(Request::get(path)).await
    }

    /// Fetches the values the user has connected to an application. This needs an access token with the scope ``role_connections.write``.
    ///
    /// `GET /users/@me/applications/{application.id}/role-connection`
    pub async fn get_role_connection(&self, application_id: Snowflake) -> Result<RoleConnection> {
        self.request(Request::get(format!(
            "/users/@me/applications/{application_id}/role-connection"
        )))
        .await
    }

    /// Replaces the values the user has connected to an application. This needs an access token with the scope ``role_connections.write``.
    ///
    /// `PUT /users/@me/applications/{application.id}/role-connection`
    pub async fn update_role_connection(
        &self,
        application_id: Snowflake,
        connection: &RoleConnection,
    ) -> Result<RoleConnection> {
        self.request(
            Request::put(format!(
                "/users/@me/applications/{application_id}/role-connection"
            ))
            .json(connection)?,
        )
        .await
    }

    /// Removes the values the user has connected to an application. This needs an access token with the scope ``role_connections.write``.
    ///
    /// `DELETE /users/@me/applications/{application.id}/role-connection`
    pub async fn delete_role_connection(&self, application_id: Snowflake) -> Result<()> {
        self.request(Request::delete(format!(
            "/users/@me/applications/{application_id}/role-connection"
        )))
        .await
    }

    /// Fetches what the access token can be used for.
    ///
    /// `GET /oauth2/@me`
    pub async fn get_current_authorization(&self) -> Result<AuthorizationInfo> {
        self.request(Request::get("/oauth2/@me")).await
    }

    /// Fetches the OpenID Connect data of the user. This needs an access token with the scope ``openid``.
    ///
    /// `GET /oauth2/userinfo`
    pub async fn get_openid_user(&self) -> Result<OpenIdUser> {
        self.request(Request::get("/oauth2/userinfo")).await
    }

    /// Fetches the public keys used to check the ID tokens of OpenID Connect, as JSON Web Keys.
    ///
    /// `GET /oauth2/keys`
    pub async fn get_openid_keys(&self) -> Result<Vec<Value>> {
        #[derive(serde::Deserialize)]
        struct Keys {
            keys: Vec<Value>,
        }
        let body = self
            .request_bytes(Request::get("/oauth2/keys").unauthenticated())
            .await?;
        Ok(serde_json::from_slice::<Keys>(&body)?.keys)
    }
}
