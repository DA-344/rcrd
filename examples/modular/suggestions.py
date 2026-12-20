"""Commands and listeners that are defined without a client or a class. See main.py."""

import rcrd


@rcrd.command()
async def suggest(interaction: rcrd.Interaction) -> None:
    """Opens a form to suggest something."""
    await interaction.send_modal(
        "suggestion",
        "Suggest something",
        [rcrd.Label("Your idea", rcrd.TextInput("idea"))],
    )


@rcrd.modal_listener("suggestion")
async def on_suggestion(interaction: rcrd.Interaction, idea: str) -> None:
    await interaction.respond(f"New suggestion: {idea}")


# Both functions can also be async.
def load(client: rcrd.Client) -> None:
    client.add(suggest, on_suggestion)


# This is optional. Everything that load added to the client is removed automatically.
def unload(client: rcrd.Client) -> None:
    print("The suggestions were unloaded.")
