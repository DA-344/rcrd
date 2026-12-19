"""Commands that take a while: slow work, and waiting for something to happen.

This example reads the content of messages, so "Message Content Intent" must be enabled
for your bot in the Discord developer portal (Bot > Privileged Gateway Intents).

Run "python waiting.py sync" once to register the commands, then "python waiting.py" to start the bot.
"""

import asyncio
import os
import sys

import rcrd

client = rcrd.Client(intents=rcrd.default_intents() | rcrd.Intents.MESSAGE_CONTENT)


@client.command()
async def slow(interaction: rcrd.Interaction) -> None:
    """Does something slow."""
    # Discord only waits 3 seconds for a response. defer() shows "thinking..." and gives
    # you up to 15 minutes to finish.
    await interaction.defer()

    # Use asyncio.sleep() and not time.sleep(), which would freeze the whole bot.
    await asyncio.sleep(5)

    # After defer(), edit the response instead of calling respond().
    await interaction.edit_original_response(content="Done!")
    # followup() sends more messages after the first response.
    await interaction.followup("This is another message.", ephemeral=True)


@client.command()
async def quiz(interaction: rcrd.Interaction) -> None:
    """Asks a question and waits for the answer."""
    await interaction.respond("What is 6 x 7? You have 15 seconds.")

    # The check decides which messages are accepted: here, only the ones sent by the same
    # person in the same channel.
    def check(message: rcrd.Message) -> bool:
        return (
            message.channel_id == interaction.channel_id
            and interaction.author is not None
            and message.author.id == interaction.author.id
        )

    try:
        # wait_for() pauses this command until the event happens. The bot keeps running.
        answer = await client.wait_for("MESSAGE_CREATE", check=check, timeout=15)
    except TimeoutError:
        # Nobody answered in time.
        await interaction.followup("Too slow!")
        return

    if answer.content.strip() == "42":
        await answer.reply("Correct!")
    else:
        await answer.reply("Wrong, it is 42.")


# Registers the commands on Discord. See slash_commands.py for when this is needed.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
