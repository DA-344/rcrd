Commands
========

.. currentmodule:: rcrd

.. code-block:: python3

    from typing import Annotated

    import rcrd
    from rcrd import commands

    @client.command()
    async def roll(
        interaction: rcrd.Interaction,
        sides: Annotated[int, commands.Option(min_value=2)] = 6,
    ) -> None:
        """Rolls a dice.

        Parameters
        -----------
        sides: :class:`int`
            The number of sides.
        """
        await interaction.respond(f"You rolled {random.randint(1, sides)}.")

The name and the docstring of the function are the name and description of the command. The first
parameter is the :class:`Interaction`, and every other parameter is an option. Discord expects a
response within 3 seconds; :meth:`Interaction.defer` gives you more time.

Registering commands
--------------------

Commands must be registered on Discord before anyone can see them. This is never done
automatically, because it is only needed again when a name, description, option or setting
changes:

.. code-block:: python3

    async def sync() -> None:
        await client.login("token")
        await client.sync_commands()
        await client.close()

    asyncio.run(sync())

If a command is used that does not match the one in the code, :exc:`~commands.UnsyncedCommand` is
raised instead of calling it with wrong values.

Options
-------

The annotation of a parameter decides the type of its option:

.. list-table::
    :header-rows: 1

    * - Annotation
      - The user
    * - :class:`str`, :class:`int`, :class:`float`, :class:`bool`
      - Types a text or number, or picks true or false
    * - :class:`User`, :class:`Member`, :class:`Role`
      - Picks one from the server
    * - :class:`TextChannel` and other channels
      - Picks a channel of that type
    * - :class:`Attachment`
      - Uploads a file
    * - ``Literal["a", "b"]`` or an :class:`enum.Enum`
      - Picks one of the values

An option is required unless the parameter has a default value or accepts :data:`None`.
``Annotated[type, commands.Option(...)]`` changes its settings, such as limits, choices and the
name. See :class:`~commands.Option`.

Converters
~~~~~~~~~~

Other types can be created from a text. The function that converts it is added to the annotation,
after the type the command receives:

.. code-block:: python3

    @client.command()
    async def remind(
        interaction: rcrd.Interaction,
        day: Annotated[date, date.fromisoformat],
    ) -> None: ...

A :class:`~commands.Converter` also receives the :class:`Context`:

.. code-block:: python3

    class TagConverter(commands.Converter[Tag]):
        async def convert(self, ctx: rcrd.Context, text: str) -> Tag:
            tag = await database.find_tag(ctx.guild_id, text)
            if tag is None:
                raise commands.UsageError(f"There is no tag called {text}.")
            return tag

    @client.command()
    async def show(
        interaction: rcrd.Interaction, tag: Annotated[Tag, TagConverter]
    ) -> None: ...

A :exc:`ValueError` becomes :exc:`~commands.InvalidValue`. A :class:`~commands.Option` can be in the
same annotation, and ``type TagOption = Annotated[Tag, TagConverter]`` gives it a name that can be
reused. The default value of a parameter is not converted.

Autocomplete
~~~~~~~~~~~~

Values can be suggested while the user is typing:

.. code-block:: python3

    @client.command()
    async def fruit(interaction: rcrd.Interaction, name: str) -> None: ...

    @fruit.autocomplete("name")
    async def suggest(interaction: rcrd.Interaction, typed: str) -> list[str]:
        return [fruit for fruit in FRUITS if typed.lower() in fruit]

Context menus
-------------

These commands appear in the menu of a user or message. The annotation decides which one:

.. code-block:: python3

    @client.context_menu("Show ID")
    async def show_id(interaction: rcrd.Interaction, message: rcrd.Message) -> None:
        await interaction.respond(str(message.id), ephemeral=True)

Groups
------

A group puts commands under one name, such as ``/mod kick``. It can contain other groups, but only
one level of them. Its settings apply to the commands inside it.

.. code-block:: python3

    mod = client.create_group(
        "mod",
        "Moderation commands.",
        default_member_permissions=rcrd.Permissions.KICK_MEMBERS,
    )

    @mod.command()
    async def kick(interaction: rcrd.Interaction, member: rcrd.Member) -> None: ...

``rcrd.Group("mod", "...")`` creates a group without a client.

Finding commands
----------------

Commands can be navigated like a :class:`pathlib.Path`:

.. code-block:: python3

    ban = client.commands / "mod" / "users" / "ban"
    ban.parent          # <Group name='mod users'>
    ban.parents         # (<Group name='mod users'>, <Group name='mod'>)
    ban.root            # <Group name='mod'>
    ban.parts           # ('mod', 'users', 'ban')
    ban.qualified_name  # 'mod users ban'

:exc:`KeyError` is raised if the command does not exist.

Help commands
~~~~~~~~~~~~~

:meth:`CommandTree.walk() <commands.CommandTree.walk>` returns every command and group, including
the ones inside groups. Groups and bundles have the same method. Everything it returns has a
``usage``, a ``description`` and ``parameters``, which is all a help command needs. A complete one:

.. literalinclude:: ../../examples/help_command.py
    :language: python3
    :pyobject: help_command
