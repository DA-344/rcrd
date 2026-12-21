Cache
=====

.. currentmodule:: rcrd

The client stores the guilds, channels, users and other objects it receives in its cache, and the
``cache_data`` of :doc:`components <components>` and :doc:`modals <modals>`. By default this is a
:class:`MemoryCache`, which is empty after a restart.

.. code-block:: python3

    guild = client.cache.guild(guild_id)

Objects that belong to another one
----------------------------------

Objects have attributes for what they belong to, such as :attr:`Member.guild`,
:attr:`Message.channel` or :attr:`Channel.parent`. They are :data:`None` if the object is not cached.
There is also a method for each of them, which can wait for an asynchronous cache:

.. code-block:: python3

    guild = member.guild
    guild = await member.get_guild()

Objects that are fetched with a method of a :class:`Guild` always have that guild, even if it is not
cached. ``with_guild`` sets the guild of an object that you created yourself. None of these make a
request: use a method such as :meth:`Member.fetch_guild` for that.

Using your own
--------------

Pass an object that implements :class:`Cache` to the client. Its methods can be coroutine
functions, so it can use a database. :class:`BaseCache` has every method, so you only have to
override the ones you need:

.. code-block:: python3

    class DatabaseCache(rcrd.BaseCache):
        async def get_modal_data(self, custom_id: str, user_id: int) -> Any:
            return await database.load(custom_id, user_id)

        async def set_modal_data(self, custom_id: str, user_id: int, data: Any) -> None:
            await database.save(custom_id, user_id, data)

    client = rcrd.Client(intents=..., cache=DatabaseCache())

Methods that do nothing behave as if nothing was cached.
