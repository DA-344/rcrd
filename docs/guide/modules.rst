Modules
=======

.. currentmodule:: rcrd

A module is a Python file, or a folder with an ``__init__.py``, that has a ``load`` function. Its
only parameter is the client:

.. literalinclude:: ../../examples/modular/suggestions.py
    :language: python3
    :caption: suggestions.py

Modules are usually loaded in ``on_setup``, which is called once after logging in:

.. code-block:: python3

    @client.event
    async def on_setup(client: rcrd.Client) -> None:
        await client.load_module("suggestions")     # like "import suggestions"
        await client.load_module("modules/fun.py")  # a file
        await client.load_module("modules/economy") # a folder

Unloading and reloading
-----------------------

:meth:`Client.unload_module` removes everything the ``load`` function added to the client. The
``unload`` function is optional, and only needed to clean up other things, such as connections.
Modules are also unloaded when the client is closed.

:meth:`Client.reload_module` loads the current version of the file while the bot is running. If that
fails, the module stays unloaded.

:attr:`Client.modules` has the modules that are loaded. Loading or unloading does not register
commands on Discord; use :meth:`Client.sync_commands` if they changed.
