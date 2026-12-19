"""Embeds, files and layout components, which make messages look nicer.

Run "python rich_messages.py sync" once to register the commands, then "python rich_messages.py" to start the bot.
"""

import asyncio
import datetime
import os
import sys

import rcrd

client = rcrd.Client(intents=rcrd.default_intents())


@client.command()
async def embed(interaction: rcrd.Interaction) -> None:
    """Sends an embed."""
    card = rcrd.Embed(
        title="An embed",
        description="Embeds support **Markdown**.",
        color=0x5865F2,  # The color of the side bar, as 0xRRGGBB.
        timestamp=datetime.datetime.now(datetime.UTC),
        # The parts of an embed are dictionaries.
        footer={"text": "This is the footer"},
        fields=[
            # Inline fields are shown next to each other.
            {"name": "Left", "value": "1", "inline": True},
            {"name": "Right", "value": "2", "inline": True},
        ],
    )
    # embeds is a list, because a message can have up to 10 of them.
    await interaction.respond(embeds=[card])


@client.command()
async def file(interaction: rcrd.Interaction) -> None:
    """Sends a file."""
    # File accepts bytes and a name, or the path of a file: rcrd.File("image.png")
    notes = rcrd.File(b"Hello from rcrd!", "notes.txt")
    await interaction.respond("Here is your file:", files=[notes])


@client.command()
async def layout(interaction: rcrd.Interaction) -> None:
    """Sends a message made of layout components."""
    # A container is a box with other components inside.
    box = rcrd.Container(
        [
            rcrd.TextDisplay("## Layout components"),
            rcrd.TextDisplay("You decide the order of everything in the message."),
            rcrd.Separator(),
            # A section shows a button or an image to the right of its text.
            rcrd.Section(
                [rcrd.TextDisplay("Want to know more?")],
                rcrd.Button(
                    style=rcrd.ButtonStyle.LINK,
                    label="Open",
                    url="https://discord.com/developers",
                ),
            ),
        ],
        accent_color=0x57F287,
    )
    # These components need the IS_COMPONENTS_V2 flag. Messages with this flag cannot have
    # content or embeds, so the text goes in TextDisplay instead.
    await interaction.respond(
        components=[box], flags=rcrd.MessageFlags.IS_COMPONENTS_V2
    )


# Registers the commands on Discord. See slash_commands.py for when this is needed.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
