"""Command groups (/mod kick), context menu commands, permissions and error handlers.

Run "python command_groups.py sync" once to register the commands, then "python command_groups.py" to start the bot.
"""

import asyncio
import os
import sys

import rcrd
from rcrd import commands

client = rcrd.Client(intents=rcrd.default_intents())

# A group puts several commands under one name: /mod kick and /mod nick.
# The group itself cannot be used as a command.
mod = commands.Group(
    "mod",
    "Moderation commands.",
    # Only members with this permission see the commands. Server admins can change this.
    default_member_permissions=rcrd.Permissions.KICK_MEMBERS,
    # Only allow the commands in servers, not in direct messages.
    contexts=[rcrd.InteractionContextType.GUILD],
)


# Use @mod.command() instead of @client.command() to add a command to the group.
@mod.command()
async def kick(
    interaction: rcrd.Interaction,
    member: rcrd.Member,
    reason: str = "No reason given",
) -> None:
    """Kicks a member from the server."""
    # The reason is shown in the server's audit log.
    await member.kick(reason=reason)
    await interaction.respond(f"Kicked {member.display_name}.", ephemeral=True)


@mod.command()
async def nick(
    interaction: rcrd.Interaction, member: rcrd.Member, nickname: str | None = None
) -> None:
    """Changes or removes the nickname of a member."""
    await member.set_nick(nickname)
    await interaction.respond("Nickname updated.", ephemeral=True)


# Handles the exceptions raised by the commands in the group.
# Use @kick.error for a single command, or @client.commands.error for all of them.
@mod.error
async def on_mod_error(interaction: rcrd.Interaction, error: Exception) -> None:
    # HTTPException means that Discord rejected a request, for example because the bot
    # does not have the permission to kick someone.
    if isinstance(error, rcrd.HTTPException):
        await interaction.respond(f"Discord said no: {error}", ephemeral=True)
    else:
        # Raise anything unexpected again, so that it is logged.
        raise error


# Unlike commands created with @client.command(), groups have to be added to the client.
client.commands.add(mod)


# Context menu commands are in the "Apps" menu when you right-click a message or a user.
# The annotation of the second parameter decides which one: Message, or User / Member.
# Their names can have spaces and uppercase letters.
@client.context_menu("Count words")
async def count_words(interaction: rcrd.Interaction, message: rcrd.Message) -> None:
    words = len(message.content.split())
    await interaction.respond(f"That message has {words} words.", ephemeral=True)


@client.context_menu("Say hi")
async def say_hi(interaction: rcrd.Interaction, user: rcrd.User) -> None:
    await interaction.respond(f"Hi, {user.mention}!")


# Registers the commands on Discord. See slash_commands.py for when this is needed.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
