Prefix commands and duets
=========================

.. currentmodule:: rcrd

A *duet* works both as a slash command and by sending a message. A *prefix command* only works by
sending a message.

.. code-block:: python3

    client = rcrd.Client(
        intents=rcrd.default_intents() | rcrd.Intents.MESSAGE_CONTENT,
        prefix="!",
    )

    @client.duet(aliases=["hi"])
    async def greet(ctx: rcrd.Context, member: rcrd.Member, times: int = 1) -> None:
        """Greets a member."""
        await ctx.respond(f"Hello, {member.mention}! " * times)

    @client.prefix_command()
    async def ping(ctx: rcrd.Context) -> None:
        await ctx.respond("pong")

``greet`` can be used with ``/greet``, ``!greet @someone`` and ``!hi @someone 3``.

.. important::

    Without :attr:`Intents.MESSAGE_CONTENT`, the bot cannot read messages, and prefixes only work
    in direct messages and in messages that mention the bot. A warning is logged when it connects.

The context
-----------

The first parameter is a :class:`Context` instead of an interaction. :meth:`Context.respond`
responds to the interaction or replies to the message. Either :attr:`Context.interaction` or
:attr:`Context.message` is set.

Values
------

The annotations are the same as for :doc:`slash commands <commands>`, including converters. Values are
separated by spaces, unless they are inside double quotes. If the last parameter is a
:class:`str`, it receives the rest of the message. Users, roles and channels can be mentions or
IDs, and files are taken from the attachments.

The rest of the message
~~~~~~~~~~~~~~~~~~~~~~~

A keyword-only parameter receives the rest of the message as one value, whatever its type is.
``*args`` receives every remaining value as its type, and is empty if there is none:

.. code-block:: python3

    @client.prefix_command()
    async def remind(
        ctx: rcrd.Context, member: rcrd.Member, *, when: Annotated[datetime, parse_time]
    ) -> None: ...  # !remind @someone tomorrow at 5

    @client.prefix_command()
    async def add(ctx: rcrd.Context, *numbers: int) -> None:
        await ctx.respond(str(sum(numbers)))  # !add 1 2 3

A command can only have one of them, because nothing is left for a second one. Files are not part of
the text, so ``*files: rcrd.Attachment, text: str`` is possible. ``*args`` is not available in duets,
because slash commands do not support it.

Groups
------

Groups can have aliases too. They only work with a prefix, for every command in the group:

.. code-block:: python3

    config = client.create_group("config", "Changes the settings.", aliases=["cfg"])

    @config.duet()
    async def language(ctx: rcrd.Context, name: str) -> None: ...  # !cfg language English

Settings
--------

``guilds``, ``default_member_permissions``, ``nsfw`` and ``contexts`` are checked by the library
when a prefix is used, including the ones of groups. Permissions that a server has changed in its
own settings only apply to the slash command.

The prefix
----------

The prefix can be a list, or a function that returns it for a message, which can be a coroutine
function:

.. code-block:: python3

    async def prefix(message: rcrd.Message) -> list[str]:
        return ["!", await database.prefix(message.guild_id)]

    client = rcrd.Client(intents=..., prefix=prefix)
