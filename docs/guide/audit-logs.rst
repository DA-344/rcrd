Audit logs
==========

.. currentmodule:: rcrd

The audit log of a guild has an entry for every administrative action. New entries are received
with the ``GUILD_AUDIT_LOG_ENTRY_CREATE`` event, and older ones are fetched with
:meth:`Guild.fetch_audit_log`. Both require the ``VIEW_AUDIT_LOG`` permission, and the event also
requires the guild moderation intent.

.. code-block:: python3

    @client.event
    async def on_guild_audit_log_entry_create(entry: rcrd.AuditLogEntry) -> None:
        if entry.action_type is rcrd.AuditLogAction.ROLE_UPDATE and "permissions" in entry.after:
            print(entry.before.permissions, "->", entry.after.permissions)

Changes
-------

:attr:`AuditLogEntry.before` and :attr:`AuditLogEntry.after` have the values of the fields that were
changed. Which attributes they have depends on the action. They have the names and types of the
fields of the object that was changed: ``kind`` is a :class:`ChannelType` if a channel was created,
and a :class:`WebhookType` if a webhook was created.

- An attribute exists on both sides, and is :data:`None` on the side where it has no value. For
  example, every attribute of ``before`` is :data:`None` when an object is created.
- :exc:`AttributeError` is raised for fields that were not changed. Use ``"name" in entry.after`` or
  ``getattr(entry.after, "name", None)`` if you are not sure.
- For lists that are changed item by item, ``before`` has the items that were removed and ``after``
  the ones that were added. This is the case for the ``roles`` of a member.
- The changed ``permissions`` of a command are lists of :class:`ApplicationCommandPermission`.

Fields that the library does not know are kept, with the value sent by Discord.

.. code-block:: python3

    log = await guild.fetch_audit_log(action_type=rcrd.AuditLogAction.MEMBER_ROLE_UPDATE)
    for entry in log.entries:
        for name, value in entry.after:
            print(name, value)

User and target
---------------

:attr:`AuditLogEntry.user` is who did the action, and :attr:`AuditLogEntry.target` is the object that
was affected. A fetched audit log contains most of these objects. The others come from the
:doc:`cache <cache>`, and are :data:`None` if they are not cached. ``user_id`` and ``target_id`` are
available in both cases.
