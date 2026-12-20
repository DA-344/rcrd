//! Application commands (Interactions > Application Commands).

use std::collections::HashMap;

use macro_rules_attribute::apply;
use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

use super::{
    Attachment, Channel, ChannelType, Interaction, InteractionContextType, InteractionData,
    InteractionType, Member, Message, Permissions, Role, Snowflake, User,
};
use crate::internal::error::{Error, Result};
use crate::internal::macros::{api_model, attachable, int_enum, string_enum};

int_enum! {
    /// The type of an application command.
    pub enum ApplicationCommandType: u8 {
        /// A slash command, which is used by typing ``/``.
        ChatInput = 1,
        /// A command in the context menu of a user.
        User = 2,
        /// A command in the context menu of a message.
        Message = 3,
        /// The command that launches the app's activity.
        PrimaryEntryPoint = 4,
    }
}

int_enum! {
    /// The type of an application command option.
    pub enum ApplicationCommandOptionType: u8 {
        /// The option is a subcommand.
        SubCommand = 1,
        /// The option is a group of subcommands.
        SubCommandGroup = 2,
        /// The option accepts text.
        String = 3,
        /// The option accepts an integer.
        Integer = 4,
        /// The option accepts true or false.
        Boolean = 5,
        /// The option accepts a user.
        User = 6,
        /// The option accepts a channel.
        Channel = 7,
        /// The option accepts a role.
        Role = 8,
        /// The option accepts a user or a role.
        Mentionable = 9,
        /// The option accepts any number.
        Number = 10,
        /// The option accepts a file.
        Attachment = 11,
    }
}

int_enum! {
    /// The type of object a command permission applies to.
    pub enum ApplicationCommandPermissionType: u8 {
        /// The permission applies to a role.
        Role = 1,
        /// The permission applies to a user.
        User = 2,
        /// The permission applies to a channel.
        Channel = 3,
    }
}

int_enum! {
    /// Where an app can be installed.
    pub enum ApplicationIntegrationType: u8 {
        /// The app is installed to a guild.
        GuildInstall = 0,
        /// The app is installed to a user.
        UserInstall = 1,
    }
}

int_enum! {
    /// How an entry point command is handled.
    pub enum EntryPointCommandHandlerType: u8 {
        /// The app responds to the interaction.
        AppHandler = 1,
        /// Discord launches the activity and sends a message.
        DiscordLaunchActivity = 2,
    }
}

string_enum! {
    /// A language supported by Discord.
    pub enum Locale {
        /// Indonesian.
        Indonesian = "id",
        /// Danish.
        Danish = "da",
        /// German.
        German = "de",
        /// British English.
        BritishEnglish = "en-GB",
        /// American English.
        AmericanEnglish = "en-US",
        /// Spanish, as spoken in Spain.
        SpainSpanish = "es-ES",
        /// Spanish, as spoken in Latin America.
        LatinAmericanSpanish = "es-419",
        /// French.
        French = "fr",
        /// Croatian.
        Croatian = "hr",
        /// Italian.
        Italian = "it",
        /// Lithuanian.
        Lithuanian = "lt",
        /// Hungarian.
        Hungarian = "hu",
        /// Dutch.
        Dutch = "nl",
        /// Norwegian.
        Norwegian = "no",
        /// Polish.
        Polish = "pl",
        /// Brazilian Portuguese.
        BrazilianPortuguese = "pt-BR",
        /// Romanian.
        Romanian = "ro",
        /// Finnish.
        Finnish = "fi",
        /// Swedish.
        Swedish = "sv-SE",
        /// Vietnamese.
        Vietnamese = "vi",
        /// Turkish.
        Turkish = "tr",
        /// Czech.
        Czech = "cs",
        /// Greek.
        Greek = "el",
        /// Bulgarian.
        Bulgarian = "bg",
        /// Russian.
        Russian = "ru",
        /// Ukrainian.
        Ukrainian = "uk",
        /// Hindi.
        Hindi = "hi",
        /// Thai.
        Thai = "th",
        /// Simplified Chinese.
        SimplifiedChinese = "zh-CN",
        /// Japanese.
        Japanese = "ja",
        /// Traditional Chinese.
        TraditionalChinese = "zh-TW",
        /// Korean.
        Korean = "ko",
    }
}

/// Texts mapped by the language they are written in.
pub type Localizations = HashMap<Locale, String>;

/// A command that is registered on Discord.
#[apply(api_model)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationCommand {
    /// The command's ID.
    pub id: Snowflake,
    /// The type of the command.
    #[serde(rename = "type", default = "chat_input")]
    pub kind: ApplicationCommandType,
    /// The ID of the application the command belongs to.
    pub application_id: Snowflake,
    /// The ID of the guild the command is registered to. Global commands do not have one.
    pub guild_id: Option<Snowflake>,
    /// The command's name.
    pub name: String,
    /// The translations of the command's name.
    pub name_localizations: Option<HashMap<Locale, String>>,
    /// The command's description. This is empty for context menu commands.
    #[serde(default)]
    pub description: String,
    /// The translations of the command's description.
    pub description_localizations: Option<HashMap<Locale, String>>,
    /// The options of the command, which can also be subcommands.
    #[serde(default)]
    pub options: Vec<ApplicationCommandOption>,
    /// The permissions a member needs to use the command. Guilds can override them.
    pub default_member_permissions: Option<Permissions>,
    /// Whether the command can only be used in age-restricted channels.
    #[serde(default)]
    pub nsfw: bool,
    /// The installation types the command is available for.
    pub integration_types: Option<Vec<ApplicationIntegrationType>>,
    /// The contexts in which the command can be used.
    pub contexts: Option<Vec<InteractionContextType>>,
    /// The version of the command, which changes when the command is edited.
    pub version: Snowflake,
    /// How the command is handled. This is only set for entry point commands.
    pub handler: Option<EntryPointCommandHandlerType>,
}

fn chat_input() -> ApplicationCommandType {
    ApplicationCommandType::ChatInput
}

/// An option, subcommand or subcommand group of a command.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationCommandOption {
    /// The type of the option.
    #[serde(rename = "type")]
    pub kind: ApplicationCommandOptionType,
    /// The option's name.
    pub name: String,
    /// The translations of the option's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_localizations: Option<HashMap<Locale, String>>,
    /// The option's description.
    pub description: String,
    /// The translations of the option's description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_localizations: Option<HashMap<Locale, String>>,
    /// Whether a value is required.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// The values to choose from, up to 25. Any value is accepted if this is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<ApplicationCommandOptionChoice>,
    /// The options of the subcommand, or the subcommands of the group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ApplicationCommandOption>,
    /// The types of channels that can be selected. Every type is available if this is empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channel_types: Vec<ChannelType>,
    /// The minimum value of a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_value: Option<Number>,
    /// The maximum value of a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_value: Option<Number>,
    /// The minimum length of a text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u16>,
    /// The maximum length of a text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u16>,
    /// Whether the app suggests values while the user is typing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub autocomplete: Option<bool>,
}

impl ApplicationCommandOption {
    /// Creates an option that is not required.
    pub fn new(
        kind: ApplicationCommandOptionType,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            name: name.into(),
            name_localizations: None,
            description: description.into(),
            description_localizations: None,
            required: None,
            choices: Vec::new(),
            options: Vec::new(),
            channel_types: Vec::new(),
            min_value: None,
            max_value: None,
            min_length: None,
            max_length: None,
            autocomplete: None,
        }
    }

    /// Sets whether a value is required.
    pub fn required(mut self, required: bool) -> Self {
        self.required = Some(required);
        self
    }

    /// Adds a value to choose from.
    pub fn choice(mut self, name: impl Into<String>, value: impl Into<Value>) -> Self {
        self.choices
            .push(ApplicationCommandOptionChoice::new(name, value));
        self
    }

    /// Sets the types of channels that can be selected.
    pub fn channel_types(mut self, types: impl IntoIterator<Item = ChannelType>) -> Self {
        self.channel_types = types.into_iter().collect();
        self
    }

    /// Sets the minimum value of a number. Values that are not numbers are ignored.
    pub fn min_value(mut self, value: impl Into<Value>) -> Self {
        self.min_value = value.into().as_number().cloned();
        self
    }

    /// Sets the maximum value of a number. Values that are not numbers are ignored.
    pub fn max_value(mut self, value: impl Into<Value>) -> Self {
        self.max_value = value.into().as_number().cloned();
        self
    }

    /// Sets the minimum length of a text.
    pub fn min_length(mut self, length: u16) -> Self {
        self.min_length = Some(length);
        self
    }

    /// Sets the maximum length of a text.
    pub fn max_length(mut self, length: u16) -> Self {
        self.max_length = Some(length);
        self
    }

    /// Adds a translation of the option's name and description.
    pub fn localized(
        mut self,
        locale: Locale,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        self.name_localizations
            .get_or_insert_default()
            .insert(locale.clone(), name.into());
        self.description_localizations
            .get_or_insert_default()
            .insert(locale, description.into());
        self
    }
}

/// A value that can be chosen for a command option.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationCommandOptionChoice {
    /// The name shown to the user.
    pub name: String,
    /// The translations of the choice's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_localizations: Option<HashMap<Locale, String>>,
    /// The value sent to the app, which is a string or a number.
    pub value: Value,
}

impl ApplicationCommandOptionChoice {
    /// Creates a choice from its name and value.
    pub fn new(name: impl Into<String>, value: impl Into<Value>) -> Self {
        Self {
            name: name.into(),
            name_localizations: None,
            value: value.into(),
        }
    }
}

/// The permissions of a command in a guild.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuildApplicationCommandPermissions {
    /// The ID of the command, or of the application if the permissions apply to every command.
    pub id: Snowflake,
    /// The ID of the application the command belongs to.
    pub application_id: Snowflake,
    /// The ID of the guild.
    pub guild_id: Snowflake,
    /// The permissions of roles, users and channels.
    #[serde(default)]
    pub permissions: Vec<ApplicationCommandPermission>,
}

/// Whether a role, user or channel can use a command.
#[apply(attachable)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationCommandPermission {
    /// The ID of the role, user or channel. This is the guild's ID for every member, and the
    /// guild's ID minus one for every channel.
    pub id: Snowflake,
    /// The type of object the permission applies to.
    #[serde(rename = "type")]
    pub kind: ApplicationCommandPermissionType,
    /// Whether the command can be used.
    pub permission: bool,
}

/// The data used to register a command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandDefinition {
    /// The ID of an existing command, to rename it without changing its permissions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Snowflake>,
    /// The type of the command.
    #[serde(rename = "type", default = "chat_input")]
    pub kind: ApplicationCommandType,
    /// The command's name, between 1 and 32 characters.
    pub name: String,
    /// The translations of the command's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_localizations: Option<Localizations>,
    /// The command's description, up to 100 characters. This is empty for context menu commands.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// The translations of the command's description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description_localizations: Option<Localizations>,
    /// The options of the command, up to 25.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<ApplicationCommandOption>,
    /// The permissions a member needs to use the command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_member_permissions: Option<Permissions>,
    /// Whether the command can only be used in age-restricted channels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nsfw: Option<bool>,
    /// The installation types the command is available for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integration_types: Option<Vec<ApplicationIntegrationType>>,
    /// The contexts in which the command can be used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contexts: Option<Vec<InteractionContextType>>,
    /// How the command is handled. This is only used by entry point commands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handler: Option<EntryPointCommandHandlerType>,
}

impl CommandDefinition {
    /// Creates the definition of a command without options.
    pub fn new(
        kind: ApplicationCommandType,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            id: None,
            kind,
            name: name.into(),
            name_localizations: None,
            description: description.into(),
            description_localizations: None,
            options: Vec::new(),
            default_member_permissions: None,
            nsfw: None,
            integration_types: None,
            contexts: None,
            handler: None,
        }
    }
}

impl From<ApplicationCommand> for CommandDefinition {
    fn from(command: ApplicationCommand) -> Self {
        Self {
            id: Some(command.id),
            kind: command.kind,
            name: command.name,
            name_localizations: command.name_localizations,
            description: command.description,
            description_localizations: command.description_localizations,
            options: command.options,
            default_member_permissions: command.default_member_permissions,
            nsfw: Some(command.nsfw),
            integration_types: command.integration_types,
            contexts: command.contexts,
            handler: command.handler,
        }
    }
}

// ---- used commands -------------------------------------------------------------------

/// The value given for a command option.
#[derive(Debug, Clone)]
pub enum CommandValue {
    /// A text.
    String(String),
    /// An integer.
    Integer(i64),
    /// A number.
    Number(f64),
    /// A boolean.
    Boolean(bool),
    /// A user who is not a member of the guild, or who was chosen outside of a guild.
    User(Box<User>),
    /// A member of the guild.
    Member(Box<Member>),
    /// A role.
    Role(Box<Role>),
    /// A partial channel.
    Channel(Box<Channel>),
    /// An uploaded file.
    Attachment(Box<Attachment>),
    /// The ID of an object that Discord did not include.
    Id(Snowflake),
}

/// The object a context menu command was used on.
#[derive(Debug, Clone)]
pub enum CommandTarget {
    /// A user who is not a member of the guild, or who was chosen outside of a guild.
    User(Box<User>),
    /// A member of the guild.
    Member(Box<Member>),
    /// A message.
    Message(Box<Message>),
}

fn nested_options(options: &[Value]) -> Option<(&str, &[Value])> {
    let option = options.first()?;
    if !matches!(option.get("type")?.as_u64()?, 1 | 2) {
        return None;
    }
    let children = option
        .get("options")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    Some((option.get("name")?.as_str()?, children))
}

impl Interaction {
    fn command_data(&self) -> Option<&InteractionData> {
        let command = matches!(
            self.kind,
            InteractionType::ApplicationCommand | InteractionType::ApplicationCommandAutocomplete
        );
        self.data.as_ref().filter(|_| command)
    }

    /// Returns the name of the command that was used, followed by the names of its group and
    /// subcommand. This is empty if the interaction does not come from a command.
    pub fn command_path(&self) -> Vec<&str> {
        let Some(data) = self.command_data() else {
            return Vec::new();
        };
        let mut path: Vec<&str> = data.name.as_deref().into_iter().collect();
        let mut options = data.options.as_slice();
        while let Some((name, children)) = nested_options(options) {
            path.push(name);
            options = children;
        }
        path
    }

    fn raw_command_options(&self) -> &[Value] {
        let mut options = self
            .command_data()
            .map_or(&[][..], |data| data.options.as_slice());
        while let Some((_, children)) = nested_options(options) {
            options = children;
        }
        options
    }

    /// Returns the values given for the options of the command, mapped by option name. Options
    /// that were not used are left out.
    pub fn command_options(&self) -> HashMap<String, CommandValue> {
        let options = self.raw_command_options().iter();
        options
            .filter_map(|option| {
                Some((
                    option.get("name")?.as_str()?.to_owned(),
                    self.command_value(option)?,
                ))
            })
            .collect()
    }

    /// Returns the name of the option the user is typing in and the text typed so far. This is
    /// only available in autocomplete interactions.
    pub fn focused_option(&self) -> Option<(&str, String)> {
        let option = self
            .raw_command_options()
            .iter()
            .find(|option| option.get("focused") == Some(&Value::Bool(true)))?;
        let text = match option.get("value") {
            Some(Value::String(text)) => text.clone(),
            Some(Value::Null) | None => String::new(),
            Some(value) => value.to_string(),
        };
        Some((option.get("name")?.as_str()?, text))
    }

    /// Returns the object a context menu command was used on.
    pub fn target(&self) -> Result<Option<CommandTarget>> {
        let Some(data) = self.command_data() else {
            return Ok(None);
        };
        let Some(id) = data.target_id else {
            return Ok(None);
        };
        if data.kind == Some(ApplicationCommandType::Message) {
            let resolved = data
                .resolved
                .as_ref()
                .and_then(|resolved| resolved.messages.get(&id));
            let mut message: Message =
                serde_json::from_value(resolved.ok_or(Error::MissingField("resolved"))?.clone())?;
            message.guild_id = message.guild_id.or(self.guild_id);
            return Ok(Some(CommandTarget::Message(Box::new(
                self.attached(message),
            ))));
        }
        match self.resolved_user(id) {
            Some(CommandValue::Member(member)) => Ok(Some(CommandTarget::Member(member))),
            Some(CommandValue::User(user)) => Ok(Some(CommandTarget::User(user))),
            _ => Err(Error::MissingField("resolved")),
        }
    }

    #[cfg(feature = "http")]
    fn attached<T: super::Attach>(&self, mut value: T) -> T {
        if let Ok(http) = self.http() {
            value.attach(http);
        }
        value
    }

    #[cfg(not(feature = "http"))]
    fn attached<T>(&self, value: T) -> T {
        value
    }

    fn resolved_user(&self, id: Snowflake) -> Option<CommandValue> {
        let resolved = self.data.as_ref()?.resolved.as_ref()?;
        let user = resolved.users.get(&id);
        if let Some(member) = resolved.members.get(&id) {
            let mut member = member.clone();
            member.guild_id = member.guild_id.or(self.guild_id);
            member.user = member.user.or_else(|| user.cloned());
            return Some(CommandValue::Member(Box::new(member)));
        }
        user.cloned().map(|user| CommandValue::User(Box::new(user)))
    }

    fn command_value(&self, option: &Value) -> Option<CommandValue> {
        use ApplicationCommandOptionType as Type;

        let value = option.get("value")?;
        let kind = Type::from_value(u8::try_from(option.get("type")?.as_u64()?).ok()?);
        match kind {
            Type::Integer if value.is_i64() => return value.as_i64().map(CommandValue::Integer),
            Type::Number if value.is_number() => return value.as_f64().map(CommandValue::Number),
            Type::Boolean => return value.as_bool().map(CommandValue::Boolean),
            // Numbers are sent as text while the user is typing them.
            Type::String | Type::Integer | Type::Number => {
                return value
                    .as_str()
                    .map(|text| CommandValue::String(text.to_owned()));
            }
            _ => {}
        }

        let id: Snowflake = serde_json::from_value(value.clone()).ok()?;
        let found = match kind {
            Type::User => self.resolved_user(id),
            Type::Role => self.resolved_role(id),
            Type::Mentionable => self.resolved_user(id).or_else(|| self.resolved_role(id)),
            Type::Channel => self.resolved_channel(id),
            Type::Attachment => self.resolved_attachment(id),
            _ => None,
        };
        Some(found.unwrap_or(CommandValue::Id(id)))
    }

    fn resolved_role(&self, id: Snowflake) -> Option<CommandValue> {
        let resolved = self.data.as_ref()?.resolved.as_ref()?;
        let mut role = resolved.roles.get(&id)?.clone();
        role.guild_id = role.guild_id.or(self.guild_id);
        Some(CommandValue::Role(Box::new(role)))
    }

    fn resolved_channel(&self, id: Snowflake) -> Option<CommandValue> {
        let resolved = self.data.as_ref()?.resolved.as_ref()?;
        let channel: Channel = serde_json::from_value(resolved.channels.get(&id)?.clone()).ok()?;
        Some(CommandValue::Channel(Box::new(self.attached(channel))))
    }

    fn resolved_attachment(&self, id: Snowflake) -> Option<CommandValue> {
        let resolved = self.data.as_ref()?.resolved.as_ref()?;
        let attachment = resolved.attachments.get(&id)?.clone();
        Some(CommandValue::Attachment(Box::new(attachment)))
    }

    /// Returns the object with the given ID that was selected or uploaded in a command, select menu
    /// or modal, if Discord included it.
    pub fn resolve(&self, id: Snowflake) -> Option<CommandValue> {
        self.resolved_user(id)
            .or_else(|| self.resolved_role(id))
            .or_else(|| self.resolved_channel(id))
            .or_else(|| self.resolved_attachment(id))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) fn interaction(kind: u8, data: Value) -> Interaction {
        serde_json::from_value(json!({
            "id": "1", "application_id": "2", "type": kind, "token": "t", "version": 1, "guild_id": "3", "data": data
        }))
        .unwrap()
    }

    fn resolved() -> Value {
        json!({
            "users": {
                "5": {"id": "5", "username": "u", "discriminator": "0", "global_name": null, "avatar": null},
                "6": {"id": "6", "username": "v", "discriminator": "0", "global_name": null, "avatar": null}
            },
            "members": {"5": {"roles": [], "joined_at": "2024-01-01T00:00:00+00:00", "flags": 0}},
            "channels": {"7": {"id": "7", "type": 2, "name": "voice", "permissions": "0"}}
        })
    }

    #[test]
    fn resolves_objects_of_modals() {
        let interaction = interaction(5, json!({"custom_id": "form", "resolved": resolved()}));
        let Some(CommandValue::Member(member)) = interaction.resolve(Snowflake(5)) else {
            panic!("expected a member");
        };
        assert_eq!(member.user.unwrap().id, Snowflake(5));
        assert_eq!(member.guild_id, Some(Snowflake(3)));
        assert!(matches!(
            interaction.resolve(Snowflake(6)),
            Some(CommandValue::User(_))
        ));
        assert!(matches!(
            interaction.resolve(Snowflake(7)),
            Some(CommandValue::Channel(_))
        ));
        assert!(interaction.resolve(Snowflake(8)).is_none());
    }

    #[test]
    fn resolves_subcommand_options() {
        let interaction = interaction(
            2,
            json!({
                "id": "9", "name": "admin", "type": 1, "resolved": resolved(),
                "options": [{"name": "users", "type": 2, "options": [{"name": "ban", "type": 1, "options": [
                    {"name": "member", "type": 6, "value": "5"}, {"name": "other", "type": 9, "value": "6"},
                    {"name": "channel", "type": 7, "value": "7"}, {"name": "missing", "type": 8, "value": "8"},
                    {"name": "days", "type": 4, "value": 3}, {"name": "ratio", "type": 10, "value": 2}
                ]}]}]
            }),
        );
        assert_eq!(interaction.command_path(), ["admin", "users", "ban"]);
        let options = interaction.command_options();
        assert!(matches!(&options["member"], CommandValue::Member(member)
            if member.user.as_ref().unwrap().id == Snowflake(5) && member.guild_id == Some(Snowflake(3))));
        assert!(matches!(&options["other"], CommandValue::User(user) if user.id == Snowflake(6)));
        assert!(
            matches!(&options["channel"], CommandValue::Channel(channel) if channel.kind == ChannelType::GuildVoice)
        );
        assert!(matches!(options["missing"], CommandValue::Id(Snowflake(8))));
        assert!(matches!(options["days"], CommandValue::Integer(3)));
        assert!(matches!(options["ratio"], CommandValue::Number(2.0)));
    }

    #[test]
    fn commands_without_options() {
        let command = interaction(2, json!({"id": "9", "name": "ping", "type": 1}));
        assert_eq!(command.command_path(), ["ping"]);
        assert!(command.command_options().is_empty());
        assert!(command.target().unwrap().is_none());
        let component = interaction(3, json!({"custom_id": "x", "component_type": 2}));
        assert!(component.command_path().is_empty());
    }

    #[test]
    fn finds_the_focused_option() {
        let interaction = interaction(
            4,
            json!({
                "id": "9", "name": "roll", "type": 1,
                "options": [{"name": "dice", "type": 4, "value": 1}, {"name": "sides", "type": 4, "value": "2", "focused": true}]
            }),
        );
        assert_eq!(
            interaction.focused_option(),
            Some(("sides", "2".to_owned()))
        );
        assert!(
            matches!(&interaction.command_options()["sides"], CommandValue::String(text) if text == "2")
        );
    }

    #[test]
    fn resolves_the_target() {
        let data = |id: &str| json!({"id": "9", "name": "Info", "type": 2, "target_id": id, "resolved": resolved()});
        assert!(matches!(
            interaction(2, data("5")).target().unwrap(),
            Some(CommandTarget::Member(_))
        ));
        assert!(matches!(
            interaction(2, data("6")).target().unwrap(),
            Some(CommandTarget::User(_))
        ));
        assert!(interaction(2, data("7")).target().is_err());
    }
}
