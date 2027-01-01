Voice
=====

.. currentmodule:: rcrd

Voice and stage channels have a ``connect()`` method, which returns a :class:`VoiceConnection`:

.. code-block:: python3

    connection = await channel.connect()
    await connection.play(frames)
    await connection.leave()

The client needs the intents ``GUILDS`` and ``GUILD_VOICE_STATES``.

Getting the connection later
----------------------------

The client keeps the connection until it leaves the channel, so it does not have to be stored. Guilds,
interactions, messages and contexts have a ``voice_connection()`` method, which returns the same object as
``connect()``:

.. code-block:: python3

    @client.command()
    async def leave(interaction: rcrd.Interaction) -> None:
        """Leaves the voice channel."""
        connection = interaction.voice_connection()
        if connection is None:
            await interaction.respond("I am not in a voice channel.")
            return
        await connection.leave()
        await interaction.respond("Bye!")

:attr:`Client.voice_connections` has the connections of every guild.

Recording
---------

:meth:`VoiceConnection.start_recording` receives the audio of the other users with a *sink*. It can be started
at any time:

.. code-block:: python3

    sink = rcrd.MP3Sink()
    await connection.start_recording(sink)
    await asyncio.sleep(30)
    await connection.stop_recording()

    for user_id in sink.users:
        await channel.send(f"<@{user_id}>", files=[await sink.get_file(user_id)])

    # Everybody together
    await channel.send(files=[await sink.get_file()])

``get_audio()`` returns the same as :class:`bytes`. Both can also be used while the recording continues.

.. warning::

    Tell people that they are recorded, and ask them if they agree. ``ALLOW_VOICE_RECORDING`` of
    :class:`VoiceClientFlags` is only a setting of Discord's Clips, and does not mean that somebody agreed.

.. list-table::
    :header-rows: 1

    * - Sink
      - Format
      - Needs FFmpeg
    * - :class:`OggSink`
      - Ogg Opus, in the original quality. This is the fastest.
      - No
    * - :class:`WAVSink`
      - WAV, without compression
      - No
    * - :class:`PCMSink`
      - Only the samples, without a header
      - No
    * - :class:`MP3Sink`
      - MP3
      - Yes
    * - :class:`M4ASink`
      - AAC in an M4A file
      - Yes
    * - :class:`FFmpegSink`
      - Any format of FFmpeg, such as ``FFmpegSink("flac")``
      - Yes

The audio of each user starts when the recording started and contains the pauses, so the files fit together. Use
``keep_silence=False`` to only keep what somebody said.

A deafened client does not receive audio, so do not use ``self_deaf=True`` to record.

Reacting to events
~~~~~~~~~~~~~~~~~~

Every sink has the decorators ``event`` and ``listen``. They add listeners to that instance, which are called
after the sink's own methods and do not replace them:

.. code-block:: python3

    sink = rcrd.MP3Sink()

    @sink.event
    async def on_speaking_start(user: rcrd.Member | rcrd.User) -> None:
        print(f"{user.display_name} is speaking")

    @sink.listen("user_disconnect")
    async def goodbye(user: rcrd.Member | rcrd.User) -> None:
        print(f"{user.display_name} left")

Using several sinks
~~~~~~~~~~~~~~~~~~~

A connection has one sink at a time. :class:`MultiSink` gives the audio to several:

.. code-block:: python3

    mp3 = rcrd.MP3Sink()
    ogg = rcrd.OggSink()
    await connection.start_recording(rcrd.MultiSink(mp3, ogg))

Using the audio immediately
~~~~~~~~~~~~~~~~~~~~~~~~~~~

Inherit from :class:`AudioSink` to use the audio while people are speaking, for example for speech recognition.
Packets are already sorted, decrypted and decoded:

.. code-block:: python3

    class Transcriber(rcrd.AudioSink):
        async def on_speaking_start(self, user: rcrd.Member | rcrd.User) -> None:
            self.streams[user.id] = await speech.open(language="en")

        async def on_audio(self, frame: rcrd.AudioFrame) -> None:
            await self.streams[frame.user_id].send(frame.pcm)

        async def on_speaking_stop(self, user: rcrd.Member | rcrd.User) -> None:
            await self.streams.pop(user.id).close()

Adding a format
~~~~~~~~~~~~~~~

Inherit from :class:`RecordingSink` to keep the audio and convert it yourself:

.. code-block:: python3

    class VolumeSink(rcrd.RecordingSink):
        extension = "txt"

        def encode(self, pcm: Iterator[bytes]) -> bytes:
            loudest = max(max(array.array("h", part)) for part in pcm)
            return str(loudest).encode()

This example only records the users who agreed:

.. literalinclude:: ../../examples/recording.py
    :language: python3

Adding methods and attributes
-----------------------------

``connect()`` accepts a subclass of :class:`VoiceConnection`. It is created with the established connection:

.. code-block:: python3

    class Player(rcrd.VoiceConnection):
        def __init__(self, connection: rcrd.VoiceConnection) -> None:
            super().__init__(connection)
            self.queue: list[list[bytes]] = []

        async def play_next(self) -> None:
            await self.play(self.queue.pop(0))

    player = await channel.connect(cls=Player)

Pass the class to ``voice_connection()`` as well, so that type checkers know it. :exc:`TypeError` is raised if
the connection has another class:

.. code-block:: python3

    player = interaction.voice_connection(Player)

Connecting with something else
------------------------------

A :class:`VoiceProtocol` does not use the connection of the library. The client only joins the channel, and the
class receives what is needed to connect to the voice server, for example to give it to a Lavalink server:

.. code-block:: python3

    class LavalinkPlayer(rcrd.VoiceProtocol):
        async def connect(self, info: rcrd.VoiceConnectionInfo) -> None:
            await node.update_player(
                info.guild_id,
                token=info.token,
                endpoint=info.endpoint,
                session_id=info.session_id,
            )

        async def disconnect(self) -> None:
            await node.destroy_player(self.channel.guild_id)

    player = await channel.connect(cls=LavalinkPlayer)

Changes that happen later are received as the two events that Discord sends:

- :meth:`VoiceProtocol.on_voice_server_update`, when there is another voice server.
- :meth:`VoiceProtocol.on_voice_state_update`, when somebody moves, mutes or deafens the client.

By default, both call ``connect()`` again if the server, channel or session changed. Override them to handle
each one differently. :attr:`VoiceProtocol.info` always has the current values of both:

.. code-block:: python3

    class LavalinkPlayer(rcrd.VoiceProtocol):
        ...

        async def on_voice_server_update(self, server: rcrd.VoiceServerUpdate) -> None:
            if server.endpoint is None:
                await self.pause()  # There is no server until the next update.
            else:
                await self.connect(self.info)

        async def on_voice_state_update(self, state: rcrd.VoiceState) -> None:
            self.is_muted = state.mute or state.self_mute

:meth:`VoiceProtocol.disconnect` is called when the client leaves for any reason. Exceptions raised by these
methods are passed to :func:`sys.unraisablehook`, because nothing is waiting for them.
