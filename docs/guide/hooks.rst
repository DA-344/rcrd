Checks and hooks
================

.. currentmodule:: rcrd

A check decides whether a command can be used. Hooks run before and after it.

.. code-block:: python3

    @client.check
    async def not_banned(ctx: rcrd.Context) -> bool:
        return ctx.author is not None and ctx.author.id not in BANNED

    @client.before_invoke
    async def prepare(ctx: rcrd.Context) -> None: ...

    @client.after_invoke
    async def log_use(ctx: rcrd.Context) -> None:
        print(ctx.command.qualified_name, ctx.error)

They can be normal functions or coroutine functions, and always receive a :class:`Context`, also
for slash commands.

Which commands they apply to
----------------------------

- ``@client.check`` applies to every command.
- ``@rcrd.check`` inside a :doc:`bundle <bundles>` applies to its commands.
- ``@mod.check`` applies to the commands of a group.
- ``@kick.check`` applies to a single command.

``before_invoke`` and ``after_invoke`` work in the same way. Component and modal listeners do not
have checks or hooks.

Order
-----

1. The checks, starting with the ones of the client, followed by the bundle, the groups and the
   command.
2. The values are converted, and available in :attr:`Context.arguments`.
3. The ``before_invoke`` hooks, in the same order.
4. The command.
5. The ``after_invoke`` hooks, in the opposite order.

If a check does not return a true value, :exc:`~commands.CheckFailed` is raised and nothing else is
called. A check that returns nothing therefore always fails. Checks can raise
:exc:`~commands.UsageError` to give a reason.

The checks also decide who receives the values suggested by :meth:`~commands.Command.autocomplete`.
If one of them fails, nothing is suggested, and no error handler is called unless the exception is
not a :exc:`~commands.UsageError`.

The ``after_invoke`` hooks are also called if the command or a ``before_invoke`` hook raised an
exception, which is then in :attr:`Context.error`.
