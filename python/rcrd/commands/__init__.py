"""A framework for application commands and commands with a prefix.

.. code-block:: python3

    from typing import Annotated

    import rcrd
    from rcrd import commands

    client = rcrd.Client(intents=rcrd.default_intents())

    @client.command()
    async def ban(
        interaction: rcrd.Interaction,
        member: rcrd.Member,
        reason: Annotated[str, commands.Option(max_length=200)] = "No reason given",
    ) -> None:
        \"\"\"Bans a member.

        Parameters
        -----------
        member: :class:`rcrd.Member`
            The member to ban.
        reason: :class:`str`
            The reason that shows up on the audit log.
        \"\"\"
        await member.ban(reason=reason)
        await interaction.respond(f"Banned {member.mention}.", ephemeral=True)

    @client.context_menu("Show ID")
    async def show_id(interaction: rcrd.Interaction, message: rcrd.Message) -> None:
        await interaction.respond(str(message.id), ephemeral=True)

    client.run("token")

Commands have to be registered on Discord with :meth:`Client.sync_commands` before they can be
used, and again when their name, description, options or settings change:

.. code-block:: python3

    async def sync() -> None:
        await client.login("token")
        await client.sync_commands()
        await client.close()

    asyncio.run(sync())

The decorators are also available without a client, which makes it possible to define commands in
other modules. They are added with :meth:`Client.add`:

.. code-block:: python3

    @rcrd.command()
    async def ping(interaction: rcrd.Interaction) -> None:
        await interaction.respond("Pong!")

    client.add(ping)

A :class:`Duet` is a slash command that can also be used with a prefix, and a
:class:`PrefixCommand` can only be used with a prefix.

:func:`check`, :func:`before_invoke` and :func:`after_invoke` run code before and after commands.
:class:`rcrd.Bundle` groups commands and listeners in a class.

:meth:`CommandTree.walk`, :meth:`Group.walk` and :meth:`rcrd.Bundle.walk` return every command, for
example to create a help command. Every exception of the framework is a :exc:`CommandError`.
"""

from __future__ import annotations

from .._rcrd import (
    ApplicationCommand,
    ApplicationCommandOption,
    ApplicationCommandOptionChoice,
    ApplicationCommandPermission,
    GuildApplicationCommandPermissions,
)
from .context import Context
from .core import (
    BaseCommand,
    Command,
    CommandNode,
    ContextMenu,
    Group,
    command,
    context_menu,
)
from .errors import (
    CheckFailed,
    CommandError,
    InvalidValue,
    MissingPermissions,
    MissingValue,
    UnknownCommand,
    UnsyncedCommand,
    UsageError,
    WrongContext,
)
from .hooks import (
    Hook,
    after_invoke,
    before_invoke,
    check,
    error_handler,
)
from .options import Choice, CommandParameter, Converter, Option
from .prefixed import Duet, PrefixCommand, duet, prefix_command
from .tree import CommandTree

__all__ = (
    "ApplicationCommand",
    "ApplicationCommandOption",
    "ApplicationCommandOptionChoice",
    "ApplicationCommandPermission",
    "BaseCommand",
    "CheckFailed",
    "Choice",
    "Command",
    "CommandError",
    "CommandNode",
    "CommandParameter",
    "CommandTree",
    "Context",
    "ContextMenu",
    "Converter",
    "Duet",
    "Group",
    "GuildApplicationCommandPermissions",
    "Hook",
    "InvalidValue",
    "MissingPermissions",
    "MissingValue",
    "Option",
    "PrefixCommand",
    "UnknownCommand",
    "UnsyncedCommand",
    "UsageError",
    "WrongContext",
    "after_invoke",
    "before_invoke",
    "check",
    "command",
    "context_menu",
    "duet",
    "error_handler",
    "prefix_command",
)
