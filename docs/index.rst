rcrd
====

.. rst-class:: lead

A library for the Discord API, written in Rust and used from Python 3.12 or higher.

.. rst-class:: actions

- :doc:`Get started <guide/getting-started>`
- `Examples <https://github.com/DA-344/rcrd/tree/master/examples>`_

.. code-block:: python3

    import rcrd

    client = rcrd.Client(intents=rcrd.default_intents())

    @client.command()
    async def hello(interaction: rcrd.Interaction, name: str = "you") -> None:
        """Says hello."""
        await interaction.respond(f"Hello, {name}!")

    client.run("token")

Guide
-----

.. rst-class:: cards

- :doc:`guide/commands`

  Slash commands, their options and context menus.
- :doc:`guide/prefix-commands`

  Commands that are used by sending a message.
- :doc:`guide/components`

  Listeners for the components of a message.
- :doc:`guide/modals`

  Forms, and what the user submitted.
- :doc:`guide/errors`

  Handle the exceptions of commands and hooks.
- :doc:`guide/hooks`

  Decide who can use a command, and run code around it.
- :doc:`guide/bundles`

  Keep related commands and listeners in a class.
- :doc:`guide/modules`

  Split a bot into files that can be loaded.
- :doc:`guide/cache`

  The objects the client stores.
- :doc:`guide/voice`

  Join and record voice channels, also with your own classes.
- :doc:`guide/audit-logs`

  What was changed in a guild, and by whom.
- :doc:`guide/rate-limits`

  How requests wait for the limits of Discord.
- :doc:`guide/requests`

  Failed requests, and routes without a method.

Reference
---------

.. rst-class:: cards

- :doc:`reference/client`

  The client, bundles and the connection.
- :doc:`reference/commands`

  Commands, groups, the tree and contexts.
- :doc:`reference/events`

  Every event and the type of its data.
- :doc:`reference/interactions`

  Interactions and their responses.

.. toctree::
    :caption: Guide
    :maxdepth: 1
    :hidden:

    guide/getting-started
    guide/commands
    guide/prefix-commands
    guide/components
    guide/modals
    guide/errors
    guide/hooks
    guide/bundles
    guide/modules
    guide/cache
    guide/voice
    guide/audit-logs
    guide/rate-limits
    guide/requests

.. toctree::
    :caption: Reference
    :maxdepth: 1
    :hidden:

    reference/client
    reference/events
    reference/commands
    reference/interactions
    reference/components
    reference/messages
    reference/channels
    reference/guilds
    reference/audit-logs
    reference/moderation
    reference/scheduled-events
    reference/monetization
    reference/enums
    reference/cache
    reference/rate-limits
    reference/exceptions
    reference/protocols

.. toctree::
    :caption: Project
    :maxdepth: 1
    :hidden:

    changelog
