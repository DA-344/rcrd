rcrd
====

A library for the Discord API, written in Rust and used from Python 3.12 or higher.

.. code-block:: python3

    import rcrd

    client = rcrd.Client(intents=rcrd.default_intents())

    @client.command()
    async def hello(interaction: rcrd.Interaction, name: str = "you") -> None:
        """Says hello."""
        await interaction.respond(f"Hello, {name}!")

    client.run("token")

Start with :doc:`guide/getting-started`. Complete bots are in the
`examples <https://github.com/DA-344/rcrd/tree/main/examples>`_ directory.

.. toctree::
    :caption: Guide
    :maxdepth: 1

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
    guide/rate-limits

.. toctree::
    :caption: Reference
    :maxdepth: 1

    reference/client
    reference/events
    reference/commands
    reference/interactions
    reference/components
    reference/messages
    reference/channels
    reference/guilds
    reference/enums
    reference/cache
    reference/rate-limits
    reference/exceptions
    reference/protocols
