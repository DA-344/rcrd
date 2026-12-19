rcrd
====

A Discord API wrapper for Python 3.12+ built in Rust.

Key Features
------------

- Modern Pythonic API using async/await syntax.
- Built-in support for slash commands and interactions.
- High performance due to Rust's speed and efficiency.

Todos
-----

- [ ] Improve modal handling interfaces.

Installing
----------

**Python 3.12 or higher is required.**

.. note::

    A `Virtual Environment <https://docs.python.org/3/library/venv.html>`_ is recommended for installing rcrd,
    especially on Linux where the system Python is externally managed and restricts which packages can be installed.

.. code:: sh

    # Linux/macOS
    python3 -m pip install git+https://github.com/DA-344/rcrd

    # Windows
    py -3 -m pip install git+https://github.com/DA-344/rcrd


Quick Example
-------------

.. code-block:: python3

    import rcrd

    client = rcrd.Client(intents=rcrd.default_intents() | rcrd.Intents.MESSAGE_CONTENT)

    @client.event
    async def on_message(message: rcrd.Message) -> None:
        if message.content == "!ping":
            await message.reply("pong", mention_author=False)

    client.run("token")

More examples may be found in the `examples <https://github.com/DA-344/rcrd/tree/main/examples>`_ directory.
