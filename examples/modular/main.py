"""A bot whose commands and listeners are in other modules (moderation.py and suggestions.py).

Run "python main.py sync" once to register the commands, then "python main.py" to start the bot.
"""

import asyncio
import os
import sys

import rcrd

client = rcrd.Client(
    intents=rcrd.default_intents()
    | rcrd.Intents.GUILD_MEMBERS
    | rcrd.Intents.MESSAGE_CONTENT,
    prefix="!",
)


# This is called once after logging in and before connecting.
@client.event
async def on_setup(client: rcrd.Client) -> None:
    # Imports the module and calls its load function. A path to a file or folder also works.
    # client.unload_module and client.reload_module can be used while the bot is running.
    await client.load_module("moderation")
    await client.load_module("suggestions")


# Checks and hooks of the client apply to every command. They can be async.
@client.check
def not_a_bot(ctx: rcrd.Context) -> bool:
    return ctx.author is not None and not ctx.author.bot


@client.after_invoke
async def log_command(ctx: rcrd.Context) -> None:
    result = "worked" if ctx.error is None else f"failed: {ctx.error!r}"
    print(f"{ctx.command.qualified_name} {result}")


# Registers the commands on Discord. See slash_commands.py for when this is needed.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
