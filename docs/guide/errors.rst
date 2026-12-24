Errors
======

.. currentmodule:: rcrd

The library never sends errors to users by itself. An exception raised by a command, check or hook
is passed to the first of these handlers that exists:

1. the one of the command, ``@kick.error``
2. the one of its closest group that has one, ``@mod.error``
3. the one of its :doc:`bundle <bundles>`, :func:`error_handler`
4. the one for every command, ``@client.commands.error``

If there is none, the exception is raised. It is then passed to ``on_error``, or logged.

.. code-block:: python3

    @client.commands.error
    async def on_command_error(
        target: rcrd.Context | rcrd.Interaction, error: Exception
    ) -> None:
        if not isinstance(error, commands.UsageError):
            raise error  # Other errors are not handled here.
        await target.respond(str(error), ephemeral=True)

The first parameter is what the command itself receives: a :class:`Context` for duets and prefix
commands, and an :class:`Interaction` for other commands.

Exceptions of commands
----------------------

.. currentmodule:: rcrd.commands

.. list-table::
    :header-rows: 1

    * - Exception
      - Raised when
    * - :exc:`UnknownCommand`
      - The name after the prefix does not exist, or a slash command is still registered on Discord
        but not in the code
    * - :exc:`UnsyncedCommand`
      - Discord has another version of the command, so it has to be synced
    * - :exc:`MissingValue`, :exc:`InvalidValue`
      - A value in a message is missing or has the wrong type
    * - :exc:`MissingPermissions`
      - The member does not have the permissions of a command used with a prefix
    * - :exc:`WrongContext`
      - A command is used with a prefix where it is not available
    * - :exc:`CheckFailed`
      - A :doc:`check <hooks>` did not return a true value

The last five are a :exc:`UsageError`, whose message is written for the user. All of them are a
:exc:`CommandError`.

.. note::

    :exc:`UnknownCommand` is also raised for the commands of other bots that have the same prefix.
    No command belongs to it, so :attr:`Context.command` raises :exc:`RuntimeError` in its handler.

Exceptions of requests
----------------------

.. currentmodule:: rcrd

A request that fails raises an :exc:`HTTPException`, such as :exc:`NotFound`, :exc:`Forbidden` or
:exc:`ConnectionFailed`. See :doc:`requests`.
