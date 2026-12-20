"""Buttons and select menus, and the listeners that are called when someone uses them.

Run "python components.py sync" once to register the commands, then "python components.py" to start the bot.
"""

import asyncio
import os
import sys

import rcrd

client = rcrd.Client(intents=rcrd.default_intents())


@client.command()
async def confirm(interaction: rcrd.Interaction) -> None:
    """Shows two buttons."""
    # The custom ID identifies a button when it is clicked. You choose what it contains.
    yes = rcrd.Button(
        style=rcrd.ButtonStyle.SUCCESS, label="Yes", custom_id="confirm:yes"
    )
    no = rcrd.Button(style=rcrd.ButtonStyle.DANGER, label="No", custom_id="confirm:no")
    # Link buttons open a URL. They do not have a custom ID and do not call a listener.
    link = rcrd.Button(
        style=rcrd.ButtonStyle.LINK, label="Docs", url="https://discord.com/developers"
    )

    # Buttons are placed inside an action row, which can have up to 5 of them.
    await interaction.respond(
        "Are you sure?", components=[rcrd.ActionRow([yes, no, link])]
    )


# This is called when a button whose custom ID matches "confirm:{answer}" is clicked.
# The text in place of {answer} is passed to the parameter with the same name.
# The annotation of the second parameter (rcrd.Button) is required: it sets which type of
# component the listener handles.
@client.component_listener("confirm:{answer}")
async def on_confirm(
    interaction: rcrd.Interaction, button: rcrd.Button, answer: str
) -> None:
    # update() edits the message the button is on. components=[] removes the buttons.
    await interaction.update(content=f"You chose {answer}.", components=[])


@client.command()
async def counter(interaction: rcrd.Interaction) -> None:
    """Shows a button that counts its clicks."""
    await interaction.respond("Click me!", components=[counter_row(0)])


def counter_row(count: int) -> rcrd.ActionRow:
    # The custom ID can also store small values, such as the current count.
    return rcrd.ActionRow(
        [
            rcrd.Button(
                style=rcrd.ButtonStyle.PRIMARY,
                label=f"Clicks: {count}",
                custom_id=f"counter:{count}",
            )
        ]
    )


# Placeholders are converted to the annotated type, so count is an int here.
@client.component_listener("counter:{count}")
async def on_counter(
    interaction: rcrd.Interaction, button: rcrd.Button, count: int
) -> None:
    await interaction.update(components=[counter_row(count + 1)])


@client.command()
async def color(interaction: rcrd.Interaction) -> None:
    """Shows a select menu."""
    menu = rcrd.StringSelect(
        "color",  # The custom ID.
        [
            # The label is shown to the user, and the value is what your code receives.
            rcrd.SelectOption("Red", "red", emoji="🔴"),
            rcrd.SelectOption("Green", "green", emoji="🟢"),
            rcrd.SelectOption("Blue", "blue", emoji="🔵", description="The best one"),
        ],
        placeholder="Pick your favorite colors",
        min_values=1,
        max_values=3,
    )
    # A select menu takes up a whole action row.
    await interaction.respond(components=[rcrd.ActionRow([menu])], ephemeral=True)


@client.component_listener("color")
async def on_color(interaction: rcrd.Interaction, menu: rcrd.StringSelect) -> None:
    # interaction.values has the values that were selected.
    await interaction.respond(f"You like {', '.join(interaction.values)}.")


@client.command()
async def poll(interaction: rcrd.Interaction) -> None:
    """Shows a button that remembers who clicked it."""
    button = rcrd.Button(
        style=rcrd.ButtonStyle.PRIMARY,
        label="Join",
        custom_id="join",
        # Stored in the cache for this message. It can be anything that can be converted to JSON.
        cache_data={"names": []},
    )
    await interaction.respond("Who joins?", components=[rcrd.ActionRow([button])])


# The component parameter can be left out if you do not need it.
@client.component_listener("join")
async def on_join(interaction: rcrd.Interaction) -> None:
    data = await interaction.get_cached_data() or {"names": []}
    name = interaction.author.username if interaction.author else "someone"
    if name not in data["names"]:
        data["names"].append(name)
        await interaction.set_cached_data(data)
    await interaction.update(content=f"Who joins? {', '.join(data['names'])}")


# Registers the commands on Discord. See slash_commands.py for when this is needed.
async def sync() -> None:
    await client.login(os.environ["DISCORD_TOKEN"])
    await client.sync_commands()
    await client.close()


if sys.argv[1:] == ["sync"]:
    asyncio.run(sync())
else:
    client.run(os.environ["DISCORD_TOKEN"])
