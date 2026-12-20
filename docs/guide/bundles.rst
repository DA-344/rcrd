Bundles
=======

.. currentmodule:: rcrd

A :class:`Bundle` is a class that holds commands and listeners that belong together:

.. literalinclude:: ../../examples/modular/moderation.py
    :language: python3

Use the decorators of ``rcrd``, because there is no client in a class. A bundle can have:

- commands, context menus, duets, prefix commands and groups
- :doc:`component <components>` and :doc:`modal <modals>` listeners
- event listeners, with :func:`event` and :func:`listen`
- :doc:`checks and hooks <hooks>`, and an :doc:`error handler <errors>` for its commands

The first parameter of a method must be called ``self``.

Settings
--------

The settings after the base class are used by every command and group that does not have its own.
They are ``guilds``, ``default_member_permissions``, ``nsfw``, ``contexts`` and
``integration_types``. Subclasses inherit them, along with the commands.

Instances
---------

The commands in the class are templates. Every instance gets its own copies, so
``Moderation().kick`` is the command to use, not ``Moderation.kick``. You do not have to call
``super().__init__()``.

``client.add(bundle)`` adds everything, or nothing if a name is already taken.
``client.remove(bundle)`` removes it again.
