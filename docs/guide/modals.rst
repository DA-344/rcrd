Modals
======

.. currentmodule:: rcrd

A modal is a form. Opening it and receiving what the user submitted are two separate steps,
connected by custom IDs that you choose:

.. code-block:: python3
    :emphasize-lines: 4,7,8,12,14,15

    @client.command()
    async def feedback(interaction: rcrd.Interaction) -> None:
        await interaction.send_modal(
            "feedback",
            "Send feedback",
            [
                rcrd.Label("Subject", rcrd.TextInput("subject")),
                rcrd.Label("Details", rcrd.TextInput("details", required=False)),
            ],
        )

    @client.modal_listener("feedback")
    async def on_feedback(
        interaction: rcrd.Interaction, subject: str, details: str | None
    ) -> None:
        await interaction.respond(f"Thanks for **{subject}**!", ephemeral=True)

- The custom ID of the **modal**, ``"feedback"``, selects the listener.
- The custom ID of each **field** is the name of the parameter that receives it:
  ``TextInput("subject")`` is passed to ``subject``.

How parameters are filled
-------------------------

The parameters after the interaction are matched *by name*, never by order. For each one:

1. If the template of the listener has a placeholder with that name, it receives the placeholder.
2. Otherwise, it receives the field whose custom ID is the name of the parameter.

.. code-block:: python3

    await interaction.send_modal(
        f"report:{message.id}",
        "Report message",
        [
            rcrd.Label("Reason", rcrd.TextInput("reason")),
            rcrd.Label("Who should look at this?", rcrd.UserSelect("helper")),
        ],
    )

    @client.modal_listener("report:{message_id}")
    async def on_report(
        interaction: rcrd.Interaction,
        message_id: int,    # from the custom ID "report:{message_id}"
        reason: str,        # from TextInput("reason")
        helper: rcrd.User,  # from UserSelect("helper")
    ) -> None: ...

Fields without a parameter are ignored. A parameter without a field raises :exc:`ValueError` when
the modal is submitted, unless it has a default value or accepts :data:`None`. The message tells
which fields the modal has.

The label is only the text shown to the user. Changing it does not affect the listener.

Types of fields
---------------

Annotate the parameter with the type you want to receive:

.. list-table::
    :header-rows: 1

    * - Field
      - Annotation
    * - :class:`TextInput`
      - :class:`str`, or :class:`int`, :class:`float`, an :class:`enum.Enum` or any function that
        accepts a string
    * - :class:`Checkbox`
      - :class:`bool`
    * - :class:`RadioGroup`
      - :class:`str` or an :class:`enum.Enum`
    * - :class:`StringSelect`, :class:`CheckboxGroup`
      - :class:`str` or an :class:`enum.Enum`, or a :class:`list` of them
    * - :class:`UserSelect`
      - :class:`User` or :class:`Member`
    * - :class:`RoleSelect`
      - :class:`Role`
    * - :class:`MentionableSelect`
      - ``rcrd.Member | rcrd.Role``
    * - :class:`ChannelSelect`
      - :class:`Channel` or one of its subclasses
    * - :class:`FileUpload`
      - :class:`Attachment`

Fields that accept several values need a list, such as ``list[rcrd.Attachment]``. Otherwise only
the first value is received.

Fields that can be left empty
-----------------------------

Fields are required by default. If one has ``required=False``, let the parameter accept
:data:`None` or give it a default value:

.. code-block:: python3

    details: str | None         # None if it was left empty
    details: str = "No details"
    files: list[rcrd.Attachment]  # an empty list

Other field names
-----------------

A custom ID that is not a valid parameter name, such as ``"first-name"``, cannot be a parameter. It
can be read from :attr:`Interaction.modal_values`, which has every field before it is converted:

.. code-block:: python3

    @client.modal_listener("signup")
    async def on_signup(interaction: rcrd.Interaction) -> None:
        name = interaction.modal_values["first-name"]

Storing data
------------

``cache_data`` stores values in the :doc:`cache <cache>` until the modal is submitted:

.. code-block:: python3

    await interaction.send_modal(..., cache_data={"content": message.content})

    # In the listener. This is None if there is no data, for example after a restart.
    data = await interaction.get_cached_data()

Only the data of the last modal a user opened is kept, because Discord does not tell when a modal is
closed.

Errors
------

A value that cannot be converted, such as ``"abc"`` for an :class:`int`, raises :exc:`ValueError`.
Every exception can be handled with the listener:

.. code-block:: python3

    @on_report.error
    async def on_report_error(interaction: rcrd.Interaction, error: Exception) -> None:
        await interaction.respond("Something went wrong, try again.", ephemeral=True)

Without a handler, the exception is passed to ``on_error``.

In a class
----------

The decorator without a client works for methods of a :doc:`bundle <bundles>`, and so does its
error handler. ``self`` comes first, and the rest is the same:

.. code-block:: python3

    class Feedback(rcrd.Bundle):
        @rcrd.modal_listener("feedback")
        async def on_feedback(
            self, interaction: rcrd.Interaction, subject: str
        ) -> None: ...

        @on_feedback.error
        async def on_feedback_error(
            self, interaction: rcrd.Interaction, error: Exception
        ) -> None: ...

    client.add(Feedback())
