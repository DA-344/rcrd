"""A help command (/help and !help) that is created from the commands of the bot, and error messages.

This example reads the content of messages, so "Message Content Intent" must be enabled
for your bot in the Discord developer portal (Bot > Privileged Gateway Intents).

Run "python help_command.py sync" once to register the commands, then "python help_command.py" to
start the bot.
"""

import asyncio
import os
import sys

import rcrd
from rcrd import commands

client = rcrd.Client(
    intents=rcrd.default_intents() | rcrd.Intents.MESSAGE_CONTENT, prefix="!"
)

fun = client.create_group("fun", "Commands that are just for fun.")


@fun.duet()
async def echo(ctx: rcrd.Context, text: str) -> None:
    """Repeats a text.

    Parameters
    -----------
    text: str
        The text to repeat.
    """
    await ctx.respond(text, allowed_mentions={"parse": []})


@client.duet("help")
async def help_command(ctx: rcrd.Context, command: str | None = None) -> None:
    """Shows the commands of the bot, or how to use one of them.

    Parameters
    -----------
    command: str
        The name of a command or group, such as "fun echo".
    """
    if command is None:
        # walk() returns every command and group. Groups are followed by their commands, and they
        # and bundles have the same method.
        lines = [
            f"`{node.usage}` {node.description}"
            for node in client.commands.walk()
            if not isinstance(node, commands.Group)
        ]
    else:
        try:
            node = client.commands / command
        except KeyError:
            raise commands.UnknownCommand(command) from None
        lines = [f"**{node.usage}**", node.description]
        lines += [f"`{o.name}`: {o.description}" for o in node.parameters.values()]
        if isinstance(node, commands.Group):
            lines += [f"`{child.usage}`" for child in node.walk()]
    await ctx.respond("\n".join(lines), ephemeral=True)


# Nothing is sent to users automatically, so every bot can decide which errors to explain.
@client.commands.error
async def on_command_error(
    target: rcrd.Context | rcrd.Interaction, error: Exception
) -> None:
    match error:
        case commands.UnknownCommand():
            await target.respond("I do not know this command. Try `!help`.")
        case commands.MissingValue() if isinstance(target, rcrd.Context):
            await target.respond(f"Usage: `{target.command.usage}`")
        case commands.UsageError():
            # The other errors made by users have a message that can be shown to them.
            await target.respond(str(error), ephemeral=True)
        case _:
            # This includes commands.UnsyncedCommand, which is logged.
            raise error


# Registers the commands on Discord. See slash_commands.py for when this is needed.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
