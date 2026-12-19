//! A framework for application commands.
//!
//! ```no_run
//! # async fn demo() -> rcrd::internal::Result<()> {
//! use rcrd::internal::DiscordClient;
//! use rcrd::internal::commands::{Command, CommandTree};
//! use rcrd::internal::gateway::Event;
//! use rcrd::internal::models::{ApplicationCommandOption, ApplicationCommandOptionType as Type};
//!
//! let mut commands = CommandTree::new();
//! commands.add(Command::chat_input("ping", "Replies with pong.").handler(|ctx| async move {
//!     ctx.respond("pong").await?;
//!     Ok(())
//! }));
//! commands.add(
//!     Command::chat_input("say", "Repeats a text.")
//!         .option(ApplicationCommandOption::new(Type::String, "text", "The text to repeat.").required(true))
//!         .handler(|ctx| async move {
//!             ctx.respond(ctx.string("text").unwrap_or_default()).await?;
//!             Ok(())
//!         }),
//! );
//!
//! let client = DiscordClient::builder("TOKEN").build();
//! let mut events = client.start().await?;
//! commands.sync(client.http()).await?;
//! while let Some(event) = events.next_event().await {
//!     if let Event::InteractionCreate(interaction) = event {
//!         commands.dispatch(*interaction).await?;
//!     }
//! }
//! # Ok(()) }
//! ```

use std::collections::{BTreeSet, HashMap};
use std::pin::Pin;
use std::sync::Arc;

use crate::internal::error::Result;
use crate::internal::http::Http;
use crate::internal::models::{
    ApplicationCommand, ApplicationCommandOption, ApplicationCommandOptionChoice,
    ApplicationCommandOptionType, ApplicationCommandType, ApplicationIntegrationType, Attachment,
    Channel, CommandDefinition, CommandTarget, CommandValue, Interaction, InteractionContextType,
    InteractionType, Locale, Member, Permissions, Role, Snowflake, User,
};

/// The number of choices Discord accepts in a response.
const MAX_CHOICES: usize = 25;

/// The future returned by a handler.
type HandlerFuture<T> = Pin<Box<dyn Future<Output = Result<T>> + Send>>;
/// A function that handles a command.
type Handler = Arc<dyn Fn(CommandContext) -> HandlerFuture<()> + Send + Sync>;
/// A function that suggests values for an option.
type Autocompleter = Arc<
    dyn Fn(CommandContext, String) -> HandlerFuture<Vec<ApplicationCommandOptionChoice>>
        + Send
        + Sync,
>;

/// The interaction of a used command, together with the values of its options.
///
/// The methods of the interaction can be called directly on the context.
#[derive(Debug, Clone)]
pub struct CommandContext {
    /// The interaction created by the command.
    pub interaction: Interaction,
    /// The values given for the options, mapped by option name.
    pub options: HashMap<String, CommandValue>,
}

impl std::ops::Deref for CommandContext {
    /// The type of the inner value.
    type Target = Interaction;

    /// Returns a reference to the interaction.
    fn deref(&self) -> &Interaction {
        &self.interaction
    }
}

impl CommandContext {
    /// Creates a context from an interaction.
    pub fn new(interaction: Interaction) -> Self {
        Self {
            options: interaction.command_options(),
            interaction,
        }
    }

    /// Returns the value of a text option, if it was used.
    pub fn string(&self, name: &str) -> Option<&str> {
        match self.options.get(name)? {
            CommandValue::String(value) => Some(value),
            _ => None,
        }
    }

    /// Returns the value of an integer option, if it was used.
    pub fn integer(&self, name: &str) -> Option<i64> {
        match self.options.get(name)? {
            CommandValue::Integer(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns the value of a number option, if it was used.
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.options.get(name)? {
            CommandValue::Number(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns the value of a boolean option, if it was used.
    pub fn boolean(&self, name: &str) -> Option<bool> {
        match self.options.get(name)? {
            CommandValue::Boolean(value) => Some(*value),
            _ => None,
        }
    }

    /// Returns the user chosen for an option, if it was used.
    pub fn user(&self, name: &str) -> Option<&User> {
        match self.options.get(name)? {
            CommandValue::User(user) => Some(user),
            CommandValue::Member(member) => member.user.as_ref(),
            _ => None,
        }
    }

    /// Returns the member chosen for an option, if it was used and the user is in the guild.
    pub fn member(&self, name: &str) -> Option<&Member> {
        match self.options.get(name)? {
            CommandValue::Member(member) => Some(member),
            _ => None,
        }
    }

    /// Returns the role chosen for an option, if it was used.
    pub fn role(&self, name: &str) -> Option<&Role> {
        match self.options.get(name)? {
            CommandValue::Role(role) => Some(role),
            _ => None,
        }
    }

    /// Returns the channel chosen for an option, if it was used.
    pub fn channel(&self, name: &str) -> Option<&Channel> {
        match self.options.get(name)? {
            CommandValue::Channel(channel) => Some(channel),
            _ => None,
        }
    }

    /// Returns the file uploaded for an option, if it was used.
    pub fn attachment(&self, name: &str) -> Option<&Attachment> {
        match self.options.get(name)? {
            CommandValue::Attachment(attachment) => Some(attachment),
            _ => None,
        }
    }

    /// Returns the object a context menu command was used on.
    pub fn target(&self) -> Result<Option<CommandTarget>> {
        self.interaction.target()
    }
}

/// A command, or a group of commands, with the functions that handle it.
#[derive(Clone)]
pub struct Command {
    /// The data used to register the command, without its subcommands.
    definition: CommandDefinition,
    /// The guilds the command is registered to. The command is global if this is empty.
    guild_ids: Vec<Snowflake>,
    /// The subcommands, if the command is a group.
    children: Vec<Command>,
    /// The function that handles the command.
    handler: Option<Handler>,
    /// The functions that suggest values, mapped by option name.
    autocompleters: HashMap<String, Autocompleter>,
}

impl std::fmt::Debug for Command {
    /// Formats the value.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Command")
            .field("definition", &self.definition)
            .field("guild_ids", &self.guild_ids)
            .field("children", &self.children)
            .finish_non_exhaustive()
    }
}

impl Command {
    /// Creates a command of the given type.
    fn new(
        kind: ApplicationCommandType,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            definition: CommandDefinition::new(kind, name, description),
            guild_ids: Vec::new(),
            children: Vec::new(),
            handler: None,
            autocompleters: HashMap::new(),
        }
    }

    /// Creates a slash command. It becomes a group when subcommands are added to it.
    pub fn chat_input(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(ApplicationCommandType::ChatInput, name, description)
    }

    /// Creates a command in the context menu of users.
    pub fn user(name: impl Into<String>) -> Self {
        Self::new(ApplicationCommandType::User, name, "")
    }

    /// Creates a command in the context menu of messages.
    pub fn message(name: impl Into<String>) -> Self {
        Self::new(ApplicationCommandType::Message, name, "")
    }

    /// Returns the command's name.
    pub fn name(&self) -> &str {
        &self.definition.name
    }

    /// Returns the type of the command.
    pub fn kind(&self) -> ApplicationCommandType {
        self.definition.kind
    }

    /// Sets the function that is called when the command is used.
    pub fn handler<F, Fut>(mut self, handler: F) -> Self
    where
        F: Fn(CommandContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<()>> + Send + 'static,
    {
        self.handler = Some(Arc::new(move |ctx| Box::pin(handler(ctx))));
        self
    }

    /// Adds an option. Required options must be added before the others.
    pub fn option(mut self, option: ApplicationCommandOption) -> Self {
        self.definition.options.push(option);
        self
    }

    /// Adds an option whose values are suggested by a function while the user is typing. The
    /// function receives the text typed so far and returns up to 25 choices.
    pub fn autocomplete_option<F, Fut>(
        mut self,
        mut option: ApplicationCommandOption,
        autocompleter: F,
    ) -> Self
    where
        F: Fn(CommandContext, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<Vec<ApplicationCommandOptionChoice>>> + Send + 'static,
    {
        option.autocomplete = Some(true);
        self.autocompleters.insert(
            option.name.clone(),
            Arc::new(move |ctx, text| Box::pin(autocompleter(ctx, text))),
        );
        self.option(option)
    }

    /// Adds a subcommand, or a group of subcommands. A command that has subcommands cannot be used
    /// by itself.
    pub fn subcommand(mut self, command: Command) -> Self {
        self.children.push(command);
        self
    }

    /// Registers the command to a guild instead of globally. This can be called multiple times.
    pub fn guild(mut self, guild_id: Snowflake) -> Self {
        self.guild_ids.push(guild_id);
        self
    }

    /// Sets the permissions a member needs to use the command. Guilds can override them.
    pub fn default_member_permissions(mut self, permissions: Permissions) -> Self {
        self.definition.default_member_permissions = Some(permissions);
        self
    }

    /// Sets whether the command can only be used in age-restricted channels.
    pub fn nsfw(mut self, nsfw: bool) -> Self {
        self.definition.nsfw = Some(nsfw);
        self
    }

    /// Sets the contexts in which the command can be used.
    pub fn contexts(mut self, contexts: impl IntoIterator<Item = InteractionContextType>) -> Self {
        self.definition.contexts = Some(contexts.into_iter().collect());
        self
    }

    /// Sets the installation types the command is available for.
    pub fn integration_types(
        mut self,
        types: impl IntoIterator<Item = ApplicationIntegrationType>,
    ) -> Self {
        self.definition.integration_types = Some(types.into_iter().collect());
        self
    }

    /// Adds a translation of the command's name.
    pub fn localized_name(mut self, locale: Locale, name: impl Into<String>) -> Self {
        self.definition
            .name_localizations
            .get_or_insert_default()
            .insert(locale, name.into());
        self
    }

    /// Adds a translation of the command's description.
    pub fn localized_description(mut self, locale: Locale, description: impl Into<String>) -> Self {
        self.definition
            .description_localizations
            .get_or_insert_default()
            .insert(locale, description.into());
        self
    }

    /// Returns the data used to register the command, including its subcommands.
    pub fn definition(&self) -> CommandDefinition {
        let mut definition = self.definition.clone();
        definition
            .options
            .extend(self.children.iter().map(Command::to_option));
        definition
    }

    /// Returns the option that represents the command inside a group.
    fn to_option(&self) -> ApplicationCommandOption {
        let kind = if self.children.is_empty() {
            ApplicationCommandOptionType::SubCommand
        } else {
            ApplicationCommandOptionType::SubCommandGroup
        };
        let definition = self.definition();
        let mut option =
            ApplicationCommandOption::new(kind, definition.name, definition.description);
        option.name_localizations = definition.name_localizations;
        option.description_localizations = definition.description_localizations;
        option.options = definition.options;
        option
    }

    /// Returns the command with the given path below this one.
    fn find(&self, path: &[&str]) -> Option<&Command> {
        match path.split_first() {
            None => Some(self),
            Some((name, rest)) => self
                .children
                .iter()
                .find(|child| child.name() == *name)?
                .find(rest),
        }
    }
}

/// The commands of an app. It registers them on Discord and calls their handlers.
#[derive(Debug, Clone, Default)]
pub struct CommandTree {
    /// The registered commands.
    commands: Vec<Command>,
}

impl CommandTree {
    /// Creates an empty tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a command. It replaces a command that has the same type, name and guilds.
    pub fn add(&mut self, command: Command) -> &mut Self {
        self.commands.retain(|existing| {
            (existing.kind(), existing.name(), &existing.guild_ids)
                != (command.kind(), command.name(), &command.guild_ids)
        });
        self.commands.push(command);
        self
    }

    /// Returns the commands in the tree.
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    /// Returns the data used to register the global commands, or the commands of a guild.
    pub fn definitions(&self, guild_id: Option<Snowflake>) -> Vec<CommandDefinition> {
        self.scope(guild_id).map(Command::definition).collect()
    }

    /// Returns the global commands, or the commands of a guild.
    fn scope(&self, guild_id: Option<Snowflake>) -> impl Iterator<Item = &Command> {
        self.commands.iter().filter(move |command| match guild_id {
            Some(id) => command.guild_ids.contains(&id),
            None => command.guild_ids.is_empty(),
        })
    }

    /// Registers the commands on Discord, both globally and in the guilds that have their own.
    ///
    /// Commands that are registered on Discord but not in the tree are deleted, except for the
    /// entry point command.
    pub async fn sync(&self, http: &Http) -> Result<Vec<ApplicationCommand>> {
        let guild_ids: BTreeSet<_> = self
            .commands
            .iter()
            .flat_map(|command| command.guild_ids.iter().copied())
            .collect();
        let mut registered = http
            .sync_application_commands(&self.definitions(None), None)
            .await?;
        for guild_id in guild_ids {
            registered.extend(
                http.sync_application_commands(&self.definitions(Some(guild_id)), Some(guild_id))
                    .await?,
            );
        }
        Ok(registered)
    }

    /// Returns the command an interaction belongs to.
    pub fn find(&self, interaction: &Interaction) -> Option<&Command> {
        let data = interaction.data.as_ref()?;
        let path = interaction.command_path();
        let (name, rest) = path.split_first()?;
        let kind = data.kind.unwrap_or(ApplicationCommandType::ChatInput);
        self.scope(data.guild_id)
            .find(|command| command.kind() == kind && command.name() == *name)?
            .find(rest)
    }

    /// Calls the handler of the command an interaction belongs to.
    ///
    /// Returns ``false`` if the interaction does not belong to a command in the tree. Errors
    /// returned by the handler are passed on.
    pub async fn dispatch(&self, interaction: Interaction) -> Result<bool> {
        let Some(command) = self.find(&interaction) else {
            return Ok(false);
        };
        if interaction.kind == InteractionType::ApplicationCommandAutocomplete {
            let Some((name, text)) = interaction.focused_option() else {
                return Ok(false);
            };
            let Some(autocompleter) = command.autocompleters.get(name) else {
                return Ok(false);
            };
            let mut choices = autocompleter(CommandContext::new(interaction.clone()), text).await?;
            choices.truncate(MAX_CHOICES);
            let choices = choices
                .iter()
                .map(serde_json::to_value)
                .collect::<Result<_, _>>()?;
            interaction.autocomplete(choices).await?;
            return Ok(true);
        }
        let Some(handler) = &command.handler else {
            return Ok(false);
        };
        handler(CommandContext::new(interaction)).await?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;
    use crate::internal::models::command::tests::interaction;

    /// Creates a tree whose ``/admin users ban`` command stores the reason it receives.
    fn tree(seen: &Arc<Mutex<Vec<String>>>) -> CommandTree {
        let seen = seen.clone();
        let ban = Command::chat_input("ban", "Bans a user.")
            .option(
                ApplicationCommandOption::new(
                    ApplicationCommandOptionType::String,
                    "reason",
                    "The reason.",
                )
                .max_length(50),
            )
            .handler(move |ctx| {
                let seen = seen.clone();
                async move {
                    seen.lock()
                        .unwrap()
                        .push(ctx.string("reason").unwrap_or_default().to_owned());
                    Ok(())
                }
            });
        let mut tree = CommandTree::new();
        tree.add(
            Command::chat_input("admin", "Admin.")
                .subcommand(Command::chat_input("users", "Users.").subcommand(ban)),
        );
        tree.add(Command::user("Info").guild(Snowflake(3)));
        tree
    }

    /// Checks that groups are converted to nested options.
    #[test]
    fn groups_become_nested_options() {
        let tree = tree(&Default::default());
        assert_eq!(
            serde_json::to_value(tree.definitions(None)).unwrap(),
            json!([{
                "type": 1, "name": "admin", "description": "Admin.", "options": [{
                    "type": 2, "name": "users", "description": "Users.", "options": [{
                        "type": 1, "name": "ban", "description": "Bans a user.",
                        "options": [{"type": 3, "name": "reason", "description": "The reason.", "max_length": 50}]
                    }]
                }]
            }])
        );
        assert_eq!(
            serde_json::to_value(tree.definitions(Some(Snowflake(3)))).unwrap(),
            json!([{"type": 2, "name": "Info"}])
        );
    }

    /// Checks that interactions reach the handler of their subcommand.
    #[tokio::test]
    async fn dispatches_to_subcommands() {
        let seen = Arc::default();
        let tree = tree(&seen);
        let used = interaction(
            2,
            json!({"id": "9", "name": "admin", "type": 1, "options": [{"name": "users", "type": 2, "options": [
                {"name": "ban", "type": 1, "options": [{"name": "reason", "type": 3, "value": "spam"}]}
            ]}]}),
        );
        assert!(tree.dispatch(used).await.unwrap());
        assert_eq!(*seen.lock().unwrap(), ["spam"]);
        assert!(
            !tree
                .dispatch(interaction(
                    2,
                    json!({"id": "9", "name": "other", "type": 1})
                ))
                .await
                .unwrap()
        );
        // Guild commands do not handle global commands with the same name.
        assert!(
            tree.find(&interaction(
                2,
                json!({"id": "9", "name": "Info", "type": 2})
            ))
            .is_none()
        );
        assert!(
            tree.find(&interaction(
                2,
                json!({"id": "9", "name": "Info", "type": 2, "guild_id": "3"})
            ))
            .is_some()
        );
    }

    /// Checks that syncing registers every scope and keeps the entry point command.
    #[tokio::test]
    async fn sync_keeps_the_entry_point() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut data = Vec::new();
                let (head, body) = loop {
                    let mut buffer = [0; 4096];
                    let read = stream.read(&mut buffer).await.unwrap();
                    data.extend_from_slice(&buffer[..read]);
                    let text = String::from_utf8(data.clone()).unwrap();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let length = head
                            .to_lowercase()
                            .lines()
                            .find_map(|line| line.strip_prefix("content-length: ")?.parse().ok());
                        if body.len() >= length.unwrap_or(0) {
                            break (head.to_owned(), body.to_owned());
                        }
                    }
                    assert!(read > 0, "the request ended early");
                };
                let line = head
                    .lines()
                    .next()
                    .unwrap()
                    .trim_end_matches(" HTTP/1.1")
                    .to_owned();
                let reply = if line.starts_with("GET") {
                    json!([
                        {"id": "8", "type": 4, "application_id": "2", "name": "launch", "description": "", "version": "1", "handler": 2},
                        {"id": "9", "type": 1, "application_id": "2", "name": "old", "description": "Old.", "version": "1"}
                    ])
                } else {
                    json!([])
                }
                .to_string();
                let head = format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    reply.len()
                );
                stream.write_all((head + &reply).as_bytes()).await.unwrap();
                requests.push((
                    line,
                    serde_json::from_str::<Value>(&body).unwrap_or_default(),
                ));
            }
            requests
        });

        let http = Http::builder()
            .token("t".into())
            .application_id(Snowflake(2))
            .base_url(format!("http://127.0.0.1:{port}"))
            .build();
        tree(&Default::default()).sync(&http).await.unwrap();
        let requests = server.await.unwrap();
        let lines: Vec<_> = requests.iter().map(|(line, _)| line.as_str()).collect();
        assert_eq!(
            lines,
            [
                "GET /applications/2/commands?with_localizations=true",
                "PUT /applications/2/commands",
                "PUT /applications/2/guilds/3/commands",
            ]
        );
        let names: Vec<_> = requests[1]
            .1
            .as_array()
            .unwrap()
            .iter()
            .map(|command| command["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["admin", "launch"]);
        assert_eq!(requests[1].1[1]["id"], "8");
        assert_eq!(requests[2].1, json!([{"type": 2, "name": "Info"}]));
    }
}
