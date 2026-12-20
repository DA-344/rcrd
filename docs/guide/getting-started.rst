Getting started
===============

.. currentmodule:: rcrd

Installing
----------

Python 3.12 or higher is required. A virtual environment is recommended.

.. code-block:: sh

    python -m pip install git+https://github.com/DA-344/rcrd

Creating the bot
----------------

Create an application in the `developer portal <https://discord.com/developers/applications>`_,
copy the token of its bot and invite it to a server. Anyone with the token can control the bot, so
do not write it in your code:

.. literalinclude:: ../../examples/basic_bot.py
    :language: python3

Intents
-------

Intents decide which events Discord sends. :func:`default_intents` returns every intent except the
privileged ones, which also have to be enabled in the developer portal:

- :attr:`Intents.GUILD_MEMBERS`, to know when members join, leave or change.
- :attr:`Intents.GUILD_PRESENCES`, for the status and activities of users.
- :attr:`Intents.MESSAGE_CONTENT`, to read messages that do not mention the bot. This is needed for
  :doc:`commands with a prefix <prefix-commands>`.

.. code-block:: python3

    client = rcrd.Client(
        intents=rcrd.default_intents() | rcrd.Intents.MESSAGE_CONTENT
    )

Events
------

:meth:`Client.event` uses the name of the coroutine, and :meth:`Client.listen` takes the name of
the event. Both are in the list of :doc:`events </reference/events>`.

.. code-block:: python3

    @client.event
    async def on_message(message: rcrd.Message) -> None: ...

    @client.listen("GUILD_ROLE_CREATE")
    async def role_created(data: rcrd.GuildRole) -> None: ...

Code without a client
---------------------

Every decorator of the client is a shortcut that creates an object and adds it. The same
decorators exist without a client, so commands and listeners can be defined in any file:

.. code-block:: python3

    @rcrd.command()
    async def ping(interaction: rcrd.Interaction) -> None:
        """Checks whether the bot works."""
        await interaction.respond("Pong!")

    client.add(ping)

:doc:`bundles` group them in a class, and :doc:`modules` load them from other files.
