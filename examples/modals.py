"""Modals: forms that open in a popup window.

Run "python modals.py sync" once to register the commands, then "python modals.py" to start the bot.
"""

import asyncio
import os
import sys

import rcrd

client = rcrd.Client(intents=rcrd.default_intents())


@client.command()
async def feedback(interaction: rcrd.Interaction) -> None:
    """Opens a feedback form."""
    # send_modal() is the response to the interaction, so do not call respond() as well.
    await interaction.send_modal(
        "feedback",  # The custom ID, used below to recognize the form.
        "Send feedback",  # The title of the window.
        [
            # Each field is placed inside a label, which shows the text above it.
            rcrd.Label("Subject", rcrd.TextInput("subject", max_length=50)),
            rcrd.Label(
                "Rating",
                rcrd.StringSelect(
                    "rating",
                    [
                        rcrd.SelectOption("Good", "good"),
                        rcrd.SelectOption("Bad", "bad"),
                    ],
                ),
            ),
            rcrd.Label(
                "Details",
                rcrd.TextInput(
                    "details",
                    style=rcrd.TextInputStyle.PARAGRAPH,  # A box with several lines.
                    placeholder="Tell us more...",
                    required=False,
                ),
                description="You can leave this empty.",
            ),
        ],
    )


# Modals do not have their own decorator. Submitting one creates an interaction, so listen
# to every interaction and check that it is the right type and has the right custom ID.
@client.event
async def on_interaction_create(interaction: rcrd.Interaction) -> None:
    if interaction.kind != rcrd.InteractionType.MODAL_SUBMIT:
        return
    if interaction.custom_id != "feedback":
        return

    # modal_values maps the custom ID of each field to what the user entered.
    values = interaction.modal_values
    subject = values["subject"]  # Text inputs are a str.
    rating = values["rating"][0]  # Select menus are a list, even with a single value.
    details = values["details"] or "No details"

    await interaction.respond(
        f"Thanks! **{subject}** ({rating})\n{details}", ephemeral=True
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
