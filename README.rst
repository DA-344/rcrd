rcrd
====

A Discord API wrapper for Python 3.12+ built in Rust.

Key Features
------------

- Modern Pythonic API using async/await syntax.
- Built-in support for interactions (slash commands, components) and events.
  * Support for prefixed commands and duet commands (slash + prefix).
- Bundles and modules to split a bot into several files, which can be reloaded while it is running.
- Wide range of configuration options for caching, rate limits, and more.
- High performance due to Rust's speed and efficiency.

Installing
----------

**Python 3.12 or higher is required.**

.. note::

    A `Virtual Environment <https://docs.python.org/3/library/venv.html>`_ is recommended for installing rcrd,
    especially on Linux where the system Python is externally managed and restricts which packages can be installed.

.. code:: sh

    # Linux/macOS
    python3 -m pip install rcrd

    # Windows
    py -3 -m pip install rcrd

To use the development version, install ``git+https://github.com/DA-344/rcrd`` instead. This builds the
library, which requires `Rust <https://rustup.rs>`_.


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

More examples may be found in the `examples <https://github.com/DA-344/rcrd/tree/master/examples>`_ directory.

Documentation
-------------

The documentation is in the ``docs`` directory. It is built from the source files and the type stubs.

.. code:: sh

    python -m pip install --group docs
    python -m sphinx -b html -W docs docs/_build/html
