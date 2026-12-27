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

:meth:`VoiceProtocol.update` is called when Discord changes the voice server or somebody moves the client, and
:meth:`VoiceProtocol.disconnect` when the client leaves for any reason. Exceptions raised by these two are
passed to :func:`sys.unraisablehook`, because nothing is waiting for them.
