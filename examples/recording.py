"""Records a voice channel, and sends the audio of everybody who spoke.

Discord's rules and the law of many countries require that people agree to being recorded. This bot tells
everybody in the channel, and only records the ones who press the button.

Run "python recording.py sync" once to register the commands, then "python recording.py" to start the bot.
"""

import asyncio
import os
import sys

import rcrd

client = rcrd.Client(intents=rcrd.default_intents())


class ConsentSink(rcrd.OggSink):
    """Only keeps the audio of the users who agreed."""

    def __init__(self) -> None:
        super().__init__()
        self.allowed: set[int] = set()

    async def on_audio(self, frame: rcrd.AudioFrame) -> None:
        if frame.user_id in self.allowed:
            await super().on_audio(frame)


@client.command()
async def record(interaction: rcrd.Interaction, channel: rcrd.VoiceChannel) -> None:
    """Records a voice channel."""
    await interaction.defer()
    connection = await channel.connect()
    await connection.start_recording(ConsentSink())
    agree = rcrd.Button(custom_id="agree", label="Record me")
    await interaction.edit_original_response(
        content=f"Recording {channel.mention}. Press the button if you agree to being recorded.",
        components=[rcrd.ActionRow([agree])],
    )


@client.component_listener("agree")
async def on_agree(interaction: rcrd.Interaction) -> None:
    connection = interaction.voice_connection(rcrd.VoiceConnection)
    if connection is None or not isinstance(connection.sink, ConsentSink):
        await interaction.respond("Nothing is being recorded.", ephemeral=True)
        return
    if interaction.author is not None:
        connection.sink.allowed.add(interaction.author.id)
    await interaction.respond("You are being recorded.", ephemeral=True)


@client.command()
async def stop(interaction: rcrd.Interaction) -> None:
    """Stops recording, and sends the audio."""
    connection = interaction.voice_connection(rcrd.VoiceConnection)
    if connection is None or connection.sink is None:
        await interaction.respond("Nothing is being recorded.", ephemeral=True)
        return
    await interaction.defer()
    sink = await connection.stop_recording()
    await connection.leave()
    assert isinstance(sink, ConsentSink)
    if not sink.users:
        await interaction.edit_original_response(content="Nobody said anything.")
        return
    # Without a user, this is everybody together.
    await interaction.followup("Everybody:", files=[await sink.get_file()])
    for user_id in sink.users:
        await interaction.followup(
            f"<@{user_id}>:", files=[await sink.get_file(user_id)]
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
