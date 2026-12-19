"""A framework for application commands.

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
"""

from __future__ import annotations

from .._rcrd import (
    ApplicationCommand,
    ApplicationCommandOption,
    ApplicationCommandOptionChoice,
    ApplicationCommandPermission,
    GuildApplicationCommandPermissions,
)
from .core import BaseCommand, Command, ContextMenu, Group
from .options import Choice, CommandParameter, Option
from .tree import CommandTree

__all__ = (
    "ApplicationCommand",
    "ApplicationCommandOption",
    "ApplicationCommandOptionChoice",
    "ApplicationCommandPermission",
    "BaseCommand",
    "Choice",
    "Command",
    "CommandParameter",
    "CommandTree",
    "ContextMenu",
    "Group",
    "GuildApplicationCommandPermissions",
    "Option",
)
