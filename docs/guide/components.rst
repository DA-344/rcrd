Buttons and menus
=================

.. currentmodule:: rcrd

Components have a ``custom_id`` that you choose. A listener is called when a component is used
whose custom ID matches its template:

.. code-block:: python3

    button = rcrd.Button(
        style=rcrd.ButtonStyle.DANGER, label="Close", custom_id="ticket:close:42"
    )
    await channel.send("Ticket 42", components=[rcrd.ActionRow([button])])

    @client.component_listener("ticket:close:{ticket_id}")
    async def close_ticket(
        interaction: rcrd.Interaction, button: rcrd.Button, ticket_id: int
    ) -> None:
        await interaction.respond(f"Closing #{ticket_id}.", ephemeral=True)

The parameters are:

1. The :class:`Interaction`.
2. The component. Its annotation decides which types the listener handles, and can be a union such as
   ``rcrd.Button | rcrd.StringSelect``. This parameter can be left out to handle every type.
3. The placeholders of the template, by name. They are converted to the annotated type.

There are no views: only the listener is kept in memory, not the messages that were sent. It
therefore also handles components that were sent before the bot was restarted.

Storing data
------------

Small values fit in the custom ID, which can have 100 characters. Other values can be stored in the
:doc:`cache <cache>`:

.. code-block:: python3

    rcrd.Button(
        style=rcrd.ButtonStyle.PRIMARY,
        label="Next",
        custom_id="next",
        cache_data={"page": 1},
    )

    @client.component_listener("next")
    async def next_page(interaction: rcrd.Interaction) -> None:
        data = await interaction.get_cached_data()
        if data is None:
            return  # It was sent before a restart, and the cache is not persistent.
        await interaction.set_cached_data({"page": data["page"] + 1})

Errors
------

``@close_ticket.error`` registers a coroutine that receives the interaction and the exception.
Without one, the exception is passed to ``on_error``.

In a class
----------

``@rcrd.component_listener(...)`` can also be used for methods of a :doc:`bundle <bundles>`.
