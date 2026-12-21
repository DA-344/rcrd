//! The Python methods of auto moderation rules.

use pyo3::prelude::*;

use crate::internal::models::{
    AutoModerationAction, AutoModerationEventType, AutoModerationRule,
    AutoModerationTriggerMetadata, AutoModerationTriggerType, Guild, Snowflake,
};
use crate::python::convert::{Json, awaitable, json};
use crate::python::stubs::stubs;

#[pymethods]
impl Guild {
    /// |coro|
    ///
    /// Fetches the auto moderation rules of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the rules failed.
    ///
    /// Returns
    /// --------
    /// list[:class:`AutoModerationRule`]
    ///     The guild's auto moderation rules.
    #[pyo3(name = "fetch_auto_moderation_rules")]
    fn py_fetch_auto_moderation_rules<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.auto_moderation_rules().await })
    }

    /// |coro|
    ///
    /// Fetches an auto moderation rule of the guild.
    ///
    /// Parameters
    /// -----------
    /// rule_id: :class:`SnowflakeLike`
    ///     The ID of the rule.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the rule failed.
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationRule`
    ///     The requested rule.
    #[pyo3(name = "fetch_auto_moderation_rule", signature = (rule_id))]
    fn py_fetch_auto_moderation_rule<'py>(
        &self,
        py: Python<'py>,
        rule_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object.fetch_auto_moderation_rule(rule_id).await
        })
    }

    /// |coro|
    ///
    /// Creates an auto moderation rule in the guild.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The name of the rule.
    /// trigger_type: :class:`AutoModerationTriggerType` | :class:`int`
    ///     The type of content that triggers the rule.
    /// actions: Sequence[:class:`AutoModerationAction` | Mapping[:class:`str`, Any]]
    ///     The actions that are taken when the rule is triggered.
    /// event_type: :class:`AutoModerationEventType` | :class:`int`
    ///     What the rule checks. Defaults to the messages members send.
    /// trigger_metadata: :class:`AutoModerationTriggerMetadata` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The settings of the trigger, such as the texts that trigger the rule.
    /// enabled: :class:`bool`
    ///     Whether the rule is enabled.
    /// exempt_roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the roles that are not affected by the rule, up to 20.
    /// exempt_channels: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the channels that are not affected by the rule, up to 50.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Creating the rule failed.
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationRule`
    ///     The created rule.
    #[pyo3(name = "create_auto_moderation_rule", signature = (name, trigger_type, actions, *, event_type = AutoModerationEventType::MessageSend, trigger_metadata = None, enabled = true, exempt_roles = None, exempt_channels = None, reason = None))]
    fn py_create_auto_moderation_rule<'py>(
        &self,
        py: Python<'py>,
        name: String,
        trigger_type: AutoModerationTriggerType,
        actions: Json<Vec<AutoModerationAction>>,
        event_type: AutoModerationEventType,
        trigger_metadata: Option<Json<AutoModerationTriggerMetadata>>,
        enabled: bool,
        exempt_roles: Option<Vec<Snowflake>>,
        exempt_channels: Option<Vec<Snowflake>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .create_auto_moderation_rule(name, trigger_type, actions.0)
                .event_type(event_type)
                .maybe_trigger_metadata(json(trigger_metadata))
                .enabled(enabled)
                .maybe_exempt_roles(exempt_roles)
                .maybe_exempt_channels(exempt_channels)
                .maybe_reason(reason)
                .await
        })
    }
}

#[pymethods]
impl AutoModerationRule {
    /// |coro|
    ///
    /// Fetches the rule again.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the rule failed.
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationRule`
    ///     The rule with up-to-date data.
    #[pyo3(name = "refresh")]
    fn py_refresh<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move { object.refresh().await })
    }

    /// |coro|
    ///
    /// Edits the rule.
    ///
    /// Only the given parameters are changed. The type of the trigger can not be changed.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str` | :data:`None`
    ///     The new name.
    /// event_type: :class:`AutoModerationEventType` | :class:`int` | :data:`None`
    ///     What the rule checks.
    /// trigger_metadata: :class:`AutoModerationTriggerMetadata` | Mapping[:class:`str`, Any] | :data:`None`
    ///     The settings of the trigger, such as the texts that trigger the rule.
    /// actions: Sequence[:class:`AutoModerationAction` | Mapping[:class:`str`, Any]] | :data:`None`
    ///     The actions that are taken when the rule is triggered.
    /// enabled: :class:`bool` | :data:`None`
    ///     Whether the rule is enabled.
    /// exempt_roles: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the roles that are not affected by the rule, up to 20.
    /// exempt_channels: Sequence[:class:`SnowflakeLike`] | :data:`None`
    ///     The IDs of the channels that are not affected by the rule, up to 50.
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the rule failed.
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationRule`
    ///     The edited rule.
    #[pyo3(name = "edit", signature = (*, name = None, event_type = None, trigger_metadata = None, actions = None, enabled = None, exempt_roles = None, exempt_channels = None, reason = None))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Option<String>,
        event_type: Option<AutoModerationEventType>,
        trigger_metadata: Option<Json<AutoModerationTriggerMetadata>>,
        actions: Option<Json<Vec<AutoModerationAction>>>,
        enabled: Option<bool>,
        exempt_roles: Option<Vec<Snowflake>>,
        exempt_channels: Option<Vec<Snowflake>>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(py, async move {
            object
                .edit()
                .maybe_name(name)
                .maybe_event_type(event_type)
                .maybe_trigger_metadata(json(trigger_metadata))
                .maybe_actions(json(actions))
                .maybe_enabled(enabled)
                .maybe_exempt_roles(exempt_roles)
                .maybe_exempt_channels(exempt_channels)
                .maybe_reason(reason)
                .await
        })
    }

    /// |coro|
    ///
    /// Deletes the rule.
    ///
    /// Parameters
    /// -----------
    /// reason: :class:`str` | :data:`None`
    ///     The reason for doing this action. Shows up on the audit log.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the rule failed.
    #[pyo3(name = "delete", signature = (*, reason = None))]
    fn py_delete<'py>(
        &self,
        py: Python<'py>,
        reason: Option<String>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let object = self.clone();
        awaitable(
            py,
            async move { object.delete().maybe_reason(reason).await },
        )
    }
}

#[pymethods]
impl AutoModerationAction {
    /// Creates an action that blocks the message.
    ///
    /// Parameters
    /// -----------
    /// custom_message: :class:`str` | :data:`None`
    ///     The explanation shown to the author, up to 150 characters.
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationAction`
    ///     The action.
    #[staticmethod]
    #[pyo3(name = "block_message", signature = (custom_message = None))]
    fn py_block_message(custom_message: Option<String>) -> Self {
        Self::block_message(custom_message)
    }

    /// Creates an action that sends the content to a channel.
    ///
    /// Parameters
    /// -----------
    /// channel_id: :class:`SnowflakeLike`
    ///     The ID of the channel.
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationAction`
    ///     The action.
    #[staticmethod]
    #[pyo3(name = "send_alert")]
    fn py_send_alert(channel_id: Snowflake) -> Self {
        Self::send_alert(channel_id)
    }

    /// Creates an action that times out the member.
    ///
    /// Parameters
    /// -----------
    /// duration_seconds: :class:`int`
    ///     The duration of the timeout in seconds, up to 2419200 (4 weeks).
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationAction`
    ///     The action.
    #[staticmethod]
    #[pyo3(name = "timeout")]
    fn py_timeout(duration_seconds: u32) -> Self {
        Self::timeout(duration_seconds)
    }

    /// Creates an action that prevents the member from interacting with the guild.
    ///
    /// Returns
    /// --------
    /// :class:`AutoModerationAction`
    ///     The action.
    #[staticmethod]
    #[pyo3(name = "block_member_interaction")]
    fn py_block_member_interaction() -> Self {
        Self::block_member_interaction()
    }
}

stubs! {
    "Guild" => r#"
    async def fetch_auto_moderation_rules(self) -> list[AutoModerationRule]: ...
    async def fetch_auto_moderation_rule(self, rule_id: SnowflakeLike) -> AutoModerationRule: ...
    async def create_auto_moderation_rule(self, name: str, trigger_type: AutoModerationTriggerType | int, actions: Sequence[AutoModerationAction | Mapping[str, Any]], *, event_type: AutoModerationEventType | int = ..., trigger_metadata: AutoModerationTriggerMetadata | Mapping[str, Any] | None = None, enabled: bool = True, exempt_roles: Sequence[SnowflakeLike] | None = None, exempt_channels: Sequence[SnowflakeLike] | None = None, reason: str | None = None) -> AutoModerationRule: ...
"#,
    "AutoModerationRule" => r#"
    async def refresh(self) -> AutoModerationRule: ...
    async def edit(self, *, name: str | None = None, event_type: AutoModerationEventType | int | None = None, trigger_metadata: AutoModerationTriggerMetadata | Mapping[str, Any] | None = None, actions: Sequence[AutoModerationAction | Mapping[str, Any]] | None = None, enabled: bool | None = None, exempt_roles: Sequence[SnowflakeLike] | None = None, exempt_channels: Sequence[SnowflakeLike] | None = None, reason: str | None = None) -> AutoModerationRule: ...
    async def delete(self, *, reason: str | None = None) -> None: ...
"#,
    "AutoModerationAction" => r#"
    @staticmethod
    def block_message(custom_message: str | None = None) -> AutoModerationAction: ...
    @staticmethod
    def send_alert(channel_id: SnowflakeLike) -> AutoModerationAction: ...
    @staticmethod
    def timeout(duration_seconds: int) -> AutoModerationAction: ...
    @staticmethod
    def block_member_interaction() -> AutoModerationAction: ...
"#,
}
