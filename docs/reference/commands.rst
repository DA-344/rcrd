Commands
========

.. currentmodule:: rcrd.commands

The guide to :doc:`commands </guide/commands>` explains how these are used.

Decorators
----------

.. autofunction:: rcrd.command

.. autofunction:: rcrd.context_menu

.. autofunction:: rcrd.duet

.. autofunction:: rcrd.prefix_command

.. autofunction:: rcrd.check

.. autofunction:: rcrd.before_invoke

.. autofunction:: rcrd.after_invoke

.. autofunction:: rcrd.error_handler

Commands
--------

.. autoclass:: rcrd.commands.Command
   :inherited-members:

.. autoclass:: rcrd.commands.ContextMenu
   :inherited-members:

.. autoclass:: rcrd.commands.Group
   :inherited-members:

.. autoclass:: rcrd.commands.Duet
   :inherited-members:

.. autoclass:: rcrd.commands.PrefixCommand
   :inherited-members:

.. autoclass:: rcrd.commands.CommandTree
   :inherited-members:

.. autoclass:: rcrd.commands.CommandNode

.. autoclass:: rcrd.commands.BaseCommand

Settings
--------

.. autoclass:: rcrd.commands.core.CommandOptions
   :inherited-members: dict

.. autoclass:: rcrd.commands.core.GroupOptions
   :inherited-members: dict

.. autoclass:: rcrd.commands.core.SharedOptions

Context
-------

.. autoclass:: rcrd.Context

Options
-------

.. autoclass:: rcrd.commands.Option

.. autoclass:: rcrd.commands.Choice

.. autoclass:: rcrd.commands.Converter

.. autoclass:: rcrd.commands.CommandParameter

.. autoclass:: rcrd.commands.Hook

Exceptions
----------

.. autoexception:: rcrd.commands.CommandError

.. autoexception:: rcrd.commands.UnknownCommand

.. autoexception:: rcrd.commands.UnsyncedCommand

.. autoexception:: rcrd.commands.UsageError

.. autoexception:: rcrd.commands.CheckFailed

.. autoexception:: rcrd.commands.InvalidValue

.. autoexception:: rcrd.commands.MissingPermissions

.. autoexception:: rcrd.commands.MissingValue

.. autoexception:: rcrd.commands.WrongContext

Registered commands
-------------------

.. autoclass:: rcrd.ApplicationCommand

.. autoclass:: rcrd.ApplicationCommandOption

.. autoclass:: rcrd.ApplicationCommandOptionChoice

.. autoclass:: rcrd.ApplicationCommandPermission

.. autoclass:: rcrd.GuildApplicationCommandPermissions
