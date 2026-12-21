"""The exceptions raised when commands are used.

.. code-block:: text

    CommandError
    ├── UnknownCommand
    ├── UnsyncedCommand
    └── UsageError
        ├── CheckFailed
        ├── InvalidValue
        ├── MissingPermissions
        ├── MissingValue
        └── WrongContext

They are passed to the error handlers of commands, and raised if there is none. The library never
sends them to the user by itself.
"""

from __future__ import annotations

from typing import TYPE_CHECKING

from ..enums import Permissions

if TYPE_CHECKING:
    from .core import CommandNode, Group
    from .options import CommandParameter

__all__ = (
    "CheckFailed",
    "CommandError",
    "InvalidValue",
    "MissingPermissions",
    "MissingValue",
    "UnknownCommand",
    "UnsyncedCommand",
    "UsageError",
    "WrongContext",
)


class CommandError(Exception):
    """The base class of the exceptions raised by the command framework."""


class UnknownCommand(CommandError):
    """The exception raised when a command that does not exist is used.

    This is raised for messages that start with the prefix followed by an unknown name, and for
    application commands that are registered on Discord but not defined in the code.

    There is no command that could handle it, so it is passed to the error handler of the group
    the command was searched in, of its bundle, or of the client. If a prefix was used, the handler
    receives a :class:`Context` without a command.
    """

    def __init__(self, name: str, group: Group | None = None) -> None:
        """Creates the exception for a name."""
        super().__init__(
            f"{name!r} is a group and cannot be used without the name of a command"
            if group is not None and group.qualified_name == name
            else f"there is no command called {name!r}"
        )
        self.name = name
        """:class:`str`: The name that was used, with the names of the groups."""
        self.group = group
        """:class:`Group` | :data:`None`: The closest group that exists."""


class UnsyncedCommand(CommandError):
    """The exception raised when Discord has another version of an application command.

    This happens when the options or groups of a command were changed without calling
    :meth:`Client.sync_commands`, or if the user's app has not received the new version yet. It is
    only raised if the received data does not fit the command, so the command is never called with
    wrong values.
    """

    def __init__(self, command: CommandNode, reason: str) -> None:
        """Creates the exception for a command."""
        super().__init__(
            f"the command {command.qualified_name!r} does not match the version registered on Discord and has to be synced: {reason}"
        )
        self.command = command
        """:class:`CommandNode`: The command, or the closest group that exists."""
        self.reason = reason
        """:class:`str`: The difference that was found."""


class UsageError(CommandError):
    """The exception raised when a command is used in a way that is not allowed.

    This includes missing or invalid values and missing permissions, which have their own
    subclasses. The message is written for the user, but it is not sent automatically. It can also
    be raised by commands, checks and hooks.
    """


class CheckFailed(UsageError):
    """The exception raised when a check does not return a true value."""


class MissingValue(UsageError):
    """The exception raised when a required option is missing in a message."""

    def __init__(self, message: str, option: CommandParameter) -> None:
        """Creates the exception for an option."""
        super().__init__(message)
        self.option = option
        """:class:`CommandParameter`: The missing option."""


class InvalidValue(UsageError):
    """The exception raised when a text cannot be converted to the type of its option. Slash
    commands only raise it for options with a :class:`Converter`.
    """

    def __init__(self, message: str, option: CommandParameter, text: str) -> None:
        """Creates the exception for an option."""
        super().__init__(message)
        self.option = option
        """:class:`CommandParameter`: The option that has the value."""
        self.text = text
        """:class:`str`: The text that was given."""


class MissingPermissions(UsageError):
    """The exception raised when a member uses a command with a prefix and does not have its
    ``default_member_permissions``. Discord checks them for slash commands.
    """

    def __init__(self, missing: Permissions) -> None:
        """Creates the exception for some permissions."""
        super().__init__("You do not have permission to use this command.")
        self.missing = missing
        """:class:`Permissions`: The permissions the member needs but does not have."""


class WrongContext(UsageError):
    """The exception raised when a command is used with a prefix in a place where it is not
    available, because of its ``guilds``, ``contexts`` or ``nsfw`` setting. Discord checks them for
    slash commands.
    """
