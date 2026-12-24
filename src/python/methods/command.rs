//! The Python methods of application commands, and of the interactions they
//! create.

use pyo3::prelude::*;

use crate::internal::http::EditApplicationCommand;
use crate::internal::models::{
    ApplicationCommand, ApplicationCommandOption, CommandTarget, CommandValue, Interaction,
    Permissions, Snowflake,
};
use crate::python::convert::{Json, Maybe, ToPy, awaitable, json};
use crate::python::stubs::stubs;

impl ToPy for CommandValue {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Self::String(value) => value.to_py(py),
            Self::Integer(value) => value.to_py(py),
            Self::Number(value) => value.to_py(py),
            Self::Boolean(value) => value.to_py(py),
            Self::User(value) => value.to_py(py),
            Self::Member(value) => value.to_py(py),
            Self::Role(value) => value.to_py(py),
            Self::Channel(value) => value.to_py(py),
            Self::Attachment(value) => value.to_py(py),
            Self::Id(value) => value.to_py(py),
        }
    }
}

impl ToPy for CommandTarget {
    fn to_py<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match self {
            Self::User(value) => value.to_py(py),
            Self::Member(value) => value.to_py(py),
            Self::Message(value) => value.to_py(py),
        }
    }
}

#[pymethods]
impl Interaction {
    /// list[:class:`str`]: The name of the command that was used, followed by the names of its
    /// group and subcommand. This is empty if the interaction does not come from a command.
    #[getter(command_path)]
    fn py_command_path(&self) -> Vec<String> {
        self.command_path().into_iter().map(str::to_owned).collect()
    }

    /// dict[:class:`str`, Any]: The values given for the options of the command, mapped by
    /// option name.
    ///
    /// Users, roles, channels and files are converted to their class, or to an ID if Discord
    /// did not include them. Options that were not used are left out.
    #[getter(command_options)]
    fn py_command_options<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.command_options().to_py(py)
    }

    /// tuple[:class:`str`, :class:`str`] | :data:`None`: The name of the option the user is
    /// typing in and the text typed so far. This is only available in autocomplete
    /// interactions.
    #[getter(focused_option)]
    fn py_focused_option(&self) -> Option<(String, String)> {
        self.focused_option()
            .map(|(name, text)| (name.to_owned(), text))
    }

    /// :class:`User` | :class:`Member` | :class:`Message` | :data:`None`: The object a context
    /// menu command was used on.
    #[getter(target)]
    fn py_target<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.target()?.to_py(py)
    }
}

#[pymethods]
impl ApplicationCommand {
    /// :class:`str`: The string used to mention the command in a message.
    #[getter(mention)]
    fn py_mention(&self) -> String {
        format!("</{}:{}>", self.name, self.id.0)
    }

    /// |coro|
    ///
    /// Edits the command.
    ///
    /// Only the given parameters are changed.
    /// :data:`None` removes the value of a parameter that accepts it.
    ///
    /// Parameters
    /// -----------
    /// name: :class:`str`
    ///     The new name.
    /// description: :class:`str`
    ///     The new description.
    /// options: Sequence[:class:`ApplicationCommandOption` | Mapping[:class:`str`, Any]]
    ///     The new options. This replaces every existing option.
    /// default_member_permissions: :class:`Permissions` | :class:`int` | :data:`None`
    ///     The permissions a member needs to use the command.
    /// nsfw: :class:`bool`
    ///     Whether the command can only be used in age-restricted channels.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Editing the command failed.
    ///
    /// Returns
    /// --------
    /// :class:`ApplicationCommand`
    ///     The updated command.
    #[pyo3(name = "edit", signature = (*, name = Maybe(None), description = Maybe(None), options = Maybe(None), default_member_permissions = Maybe(None), nsfw = Maybe(None)))]
    fn py_edit<'py>(
        &self,
        py: Python<'py>,
        name: Maybe<String>,
        description: Maybe<String>,
        options: Maybe<Json<Vec<ApplicationCommandOption>>>,
        default_member_permissions: Maybe<Option<Permissions>>,
        nsfw: Maybe<bool>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let command = self.clone();
        let params = EditApplicationCommand {
            name: name.0,
            description: description.0,
            options: json(options.0),
            default_member_permissions: default_member_permissions.0,
            nsfw: nsfw.0,
            ..Default::default()
        };
        awaitable(py, async move { command.edit(&params).await })
    }

    /// |coro|
    ///
    /// Deletes the command.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Deleting the command failed.
    #[pyo3(name = "delete")]
    fn py_delete<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let command = self.clone();
        awaitable(py, async move { command.delete().await })
    }

    /// |coro|
    ///
    /// Fetches the permissions of the command in a guild.
    ///
    /// Parameters
    /// -----------
    /// guild_id: :class:`SnowflakeLike`
    ///     The ID of the guild.
    ///
    /// Raises
    /// -------
    /// HTTPException
    ///     Fetching the permissions failed. This also happens if the command does not have
    ///     any in the guild.
    ///
    /// Returns
    /// --------
    /// :class:`GuildApplicationCommandPermissions`
    ///     The permissions of the command.
    #[pyo3(name = "fetch_permissions")]
    fn py_fetch_permissions<'py>(
        &self,
        py: Python<'py>,
        guild_id: Snowflake,
    ) -> PyResult<Bound<'py, PyAny>> {
        let command = self.clone();
        awaitable(py, async move { command.permissions(guild_id).await })
    }
}

stubs! {
    "Interaction" => r#"
    @property
    def command_path(self) -> list[str]: ...
    @property
    def command_options(self) -> dict[str, Any]: ...
    @property
    def focused_option(self) -> tuple[str, str] | None: ...
    @property
    def target(self) -> User | Member | Message | None: ...
"#,
    "ApplicationCommand" => r#"
    @property
    def mention(self) -> str: ...
    async def edit(
        self,
        *,
        name: str | Unset = UNSET,
        description: str | Unset = UNSET,
        options: Sequence[ApplicationCommandOption | Mapping[str, Any]] | Unset = UNSET,
        default_member_permissions: Permissions | int | None | Unset = UNSET,
        nsfw: bool | Unset = UNSET,
    ) -> ApplicationCommand: ...
    async def delete(self) -> None: ...
    async def fetch_permissions(self, guild_id: SnowflakeLike) -> GuildApplicationCommandPermissions: ...
"#
}
