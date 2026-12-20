"""Duets: commands that work both as a slash command and with a prefix (/greet and !greet).

This example reads the content of messages, so "Message Content Intent" must be enabled
for your bot in the Discord developer portal (Bot > Privileged Gateway Intents).

Run "python duets.py sync" once to register the commands, then "python duets.py" to start the bot.
"""

import asyncio
import os
import sys

import rcrd
from rcrd import commands

client = rcrd.Client(
    intents=rcrd.default_intents() | rcrd.Intents.MESSAGE_CONTENT,
    # This can also be a list, or a function that returns the prefix for a message.
    prefix="!",
)


# The first parameter is a Context instead of an interaction. The others are the same as for slash
# commands. Try /greet, "!greet @someone" and "!hi @someone 3".
@client.duet(aliases=["hi"])
async def greet(ctx: rcrd.Context, member: rcrd.Member, times: int = 1) -> None:
    """Greets a member."""
    if not 1 <= times <= 5:
        # This is passed to the error handler below.
        raise commands.UsageError("I can only greet someone 1 to 5 times.")
    # respond() responds to the interaction, or replies to the message.
    await ctx.respond(f"Hello, {member.mention}! " * times)


# This is also called if a value is missing or not valid. Without an error handler for the command,
# its group, its bundle or client.commands, exceptions are raised and end up in on_error.
@client.commands.error
async def on_command_error(
    target: rcrd.Context | rcrd.Interaction, error: Exception
) -> None:
    if not isinstance(error, commands.UsageError):
        raise error
    await target.respond(str(error), ephemeral=True)


# Only members with this permission can use the command, no matter how they use it.
@client.duet(default_member_permissions=rcrd.Permissions.KICK_MEMBERS)
async def warn(ctx: rcrd.Context, member: rcrd.Member, reason: str) -> None:
    """Warns a member."""
    # The last text does not need quotes: !warn @someone please stop
    await ctx.respond(f"{member.mention} was warned: {reason}")
    # ctx.interaction is None if a prefix was used, and ctx.message is None otherwise.
    if ctx.interaction is not None:
        await ctx.respond("Thanks for using the slash command.", ephemeral=True)


# This one is only available with the prefix. It is not registered on Discord.
@client.prefix_command()
async def ping(ctx: rcrd.Context) -> None:
    await ctx.respond("pong")


# Registers the commands on Discord. See slash_commands.py for when this is needed.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
