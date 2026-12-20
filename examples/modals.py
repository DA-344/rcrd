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


# This is called when a modal whose custom ID is "feedback" is submitted.
# Every other parameter receives the field whose custom ID is the parameter's name, converted to
# the annotated type. Fields that were left empty are None if the annotation allows it.
@client.modal_listener("feedback")
async def on_feedback(
    interaction: rcrd.Interaction, subject: str, rating: str, details: str | None
) -> None:
    await interaction.respond(
        f"Thanks! **{subject}** ({rating})\n{details or 'No details'}", ephemeral=True
    )


@client.context_menu("Report")
async def report(interaction: rcrd.Interaction, message: rcrd.Message) -> None:
    await interaction.send_modal(
        # Like with components, the custom ID can store small values.
        f"report:{message.id}",
        "Report message",
        [
            rcrd.Label("Reason", rcrd.TextInput("reason")),
            rcrd.Label("Who should look at this?", rcrd.UserSelect("helper")),
        ],
        # Larger values can be stored in the cache until the modal is submitted.
        cache_data={"content": message.content},
    )


# Placeholders such as {message_id} are passed to the parameter with the same name.
@client.modal_listener("report:{message_id}")
async def on_report(
    interaction: rcrd.Interaction, message_id: int, reason: str, helper: rcrd.User
) -> None:
    # This is None if the bot was restarted, unless you use a cache that is persistent.
    data = await interaction.get_cached_data()
    content = data["content"] if data else "unknown"
    await interaction.respond(
        f"{helper.username} will look at {message_id} ({content!r}): {reason}",
        ephemeral=True,
    )


# Handles the exceptions of a listener, for example if a value could not be converted.
@on_report.error
async def on_report_error(interaction: rcrd.Interaction, error: Exception) -> None:
    await interaction.respond("Something went wrong, try again.", ephemeral=True)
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
