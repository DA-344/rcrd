Requests
========

.. currentmodule:: rcrd

Every method that makes a request uses :attr:`Client.http`, which is an :class:`Http`. It can also be
created without a client, for example in a script.

Routes without a method
-----------------------

:meth:`Http.request` makes a request to any route of the
`Discord API <https://docs.discord.com/developers/reference>`_. It has the same rate limits and
exceptions as the other methods, and returns the JSON data:

.. code-block:: python3

    data = await client.http.request(
        "PATCH",
        f"/channels/{channel.id}",
        json={"parent_id": None},
        reason="Not needed in this category",
    )

In ``json``, :data:`None` is sent as ``null``, which removes a value.

.. _changing-values:

Changing and removing values
----------------------------

The methods that edit an object only change the parameters they are called with. :data:`None` removes a
value, and :data:`UNSET` is the same as leaving out the parameter:

.. code-block:: python3

    await channel.edit(name="general")  # The topic stays the same.
    await channel.edit(topic=None)  # Removes the topic.
    await channel.edit(topic=new_topic if new_topic else rcrd.UNSET)

A parameter whose value cannot be removed, such as the name of a channel, does not accept :data:`None`.

:data:`UNSET` also works in ``json``, where its key is left out.

Failed requests
---------------

A request that fails raises an :exc:`HTTPException`. It always has the attributes ``status``, ``code``,
``message`` and ``errors``, which are :data:`None` if there is no such value:

.. code-block:: python3

    try:
        await message.delete()
    except rcrd.NotFound:
        pass  # Somebody else deleted it.
    except rcrd.Forbidden as error:
        log.warning("Cannot delete the message: %s (%s)", error.message, error.code)

:exc:`ConnectionFailed` is raised if there was no response, for example after a timeout. Its
``__cause__`` is the :exc:`OSError` or :exc:`TimeoutError`.

Sending requests again
----------------------

Requests are sent again after a failed connection or an error of Discord's servers, up to
``max_retries`` times. If Discord might already have received a request that creates something, it is
not sent again, because that could create it twice. Messages are the exception: Discord recognizes a
message that it receives again.

``retry`` changes this for one call of :meth:`Http.request`.

Settings
--------

.. code-block:: python3

    client = rcrd.Client(
        intents=...,
        timeout=10,  # Seconds to wait for a response
        max_retries=1,
        base_url="http://localhost:8080",  # A proxy, or a fake API in tests
    )

The token is sent to ``base_url``, so only use an address you trust.
