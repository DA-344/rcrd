"""Slash commands, such as /hello. Their options come from the function's parameters.

Run "python slash_commands.py sync" once to register the commands, then "python slash_commands.py" to start the bot.
"""

import asyncio
import os
import random
import sys
from typing import Annotated, Literal

import rcrd
from rcrd import commands

client = rcrd.Client(intents=rcrd.default_intents())


# The name of the function is the name of the command, and the docstring is its description.
# The first parameter is always the interaction, which is used to respond.
@client.command()
async def hello(interaction: rcrd.Interaction) -> None:
    """Says hello."""
    # Discord expects a response within 3 seconds.
    await interaction.respond("Hello!")


# Every other parameter is an option that the user fills in. The annotation sets its type.
# An option is required, unless it has a default value.
@client.command()
async def add(interaction: rcrd.Interaction, a: int, b: int = 1) -> None:
    """Adds two numbers.

    Parameters
    -----------
    a: :class:`int`
        The first number.
    b: :class:`int`
        The second number.
    """
    # The "Parameters" section above is optional. It describes each option on Discord.
    await interaction.respond(f"{a} + {b} = {a + b}")


# Annotated[type, commands.Option(...)] changes the settings of an option.
@client.command()
async def roll(
    interaction: rcrd.Interaction,
    sides: Annotated[
        int, commands.Option("The number of sides.", min_value=2, max_value=100)
    ] = 6,
) -> None:
    """Rolls a dice."""
    await interaction.respond(f"🎲 {random.randint(1, sides)}")


# Literal only lets the user pick one of the given values.
# The name and description can also be given to the decorator.
@client.command("rps", description="Plays rock, paper, scissors.")
async def rock_paper_scissors(
    interaction: rcrd.Interaction, choice: Literal["rock", "paper", "scissors"]
) -> None:
    bot_choice = random.choice(["rock", "paper", "scissors"])
    await interaction.respond(f"You chose {choice}, I chose {bot_choice}.")


# Discord objects work too: User, Member, Role, Attachment and channels such as TextChannel.
# "| None = None" makes the option optional.
@client.command()
async def whois(interaction: rcrd.Interaction, user: rcrd.User | None = None) -> None:
    """Shows information about a user."""
    # interaction.author is the person who used the command.
    target = user or interaction.author
    if target is None:
        return
    # ephemeral=True means that only the person who used the command sees the response.
    await interaction.respond(
        f"{target.display_name} has the ID {target.id}", ephemeral=True
    )


FRUITS = ["apple", "apricot", "banana", "blueberry", "cherry", "grape", "mango"]


@client.command()
async def fruit(interaction: rcrd.Interaction, name: str) -> None:
    """Picks a fruit."""
    await interaction.respond(f"You picked {name}.")


# Autocomplete suggests values while the user is typing. "name" is the option it belongs to.
# The function receives the text typed so far and returns up to 25 suggestions.
# The user can still send something else, so check the value if that matters.
@fruit.autocomplete("name")
async def suggest_fruits(interaction: rcrd.Interaction, typed: str) -> list[str]:
    return [name for name in FRUITS if name.startswith(typed.lower())]


# Discord has to know about the commands before anyone can use them. This is called syncing.
# It is only needed when you add or remove a command, or change its name, description or
# options. Changing the code inside a command does not need it.
#
# sync_commands() replaces all the commands of the bot: the ones that are not in this file are
# deleted. Use sync_commands(guild=...) to only sync the commands of one server.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


# "python slash_commands.py sync" syncs the commands, and without "sync" the bot starts.
if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
