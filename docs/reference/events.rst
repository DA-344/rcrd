Events
======

.. currentmodule:: rcrd

Every event can be received with :meth:`Client.listen`, which takes its name, or with
:meth:`Client.event`, which uses the name of the coroutine. :meth:`Client.wait_for` waits for one.

``Any`` means that the data is passed as sent by Discord, because the library does not have a class
for it.

.. events::

Two other names can be used with :meth:`Client.event`:

``on_setup``
    Receives the :class:`Client` once, after it has logged in and before it connects.
``on_error``
    Receives the name of the event and the exception if a listener or command raised one that was
    not handled. Exceptions are logged if it is not defined.

Data of events
--------------

.. autoclass:: rcrd.ChannelPins

.. autoclass:: rcrd.ChannelPinsUpdate

.. autoclass:: rcrd.GatewayBotInfo

.. autoclass:: rcrd.GatewayInfo

.. autoclass:: rcrd.GuildCreate

.. autoclass:: rcrd.GuildEmojisUpdate

.. autoclass:: rcrd.GuildIdOnly

.. autoclass:: rcrd.GuildMembersChunk

.. autoclass:: rcrd.GuildRole

.. autoclass:: rcrd.GuildRoleDelete

.. autoclass:: rcrd.GuildSoundboardSoundDelete

.. autoclass:: rcrd.GuildStickersUpdate

.. autoclass:: rcrd.GuildUser

.. autoclass:: rcrd.IntegrationDelete

.. autoclass:: rcrd.InviteCreate

.. autoclass:: rcrd.InviteDelete

.. autoclass:: rcrd.MessageDelete

.. autoclass:: rcrd.MessageDeleteBulk

.. autoclass:: rcrd.MessageReaction

.. autoclass:: rcrd.MessageReactionRemoveAll

.. autoclass:: rcrd.MessageReactionRemoveEmoji

.. autoclass:: rcrd.RateLimited

.. autoclass:: rcrd.Ready

.. autoclass:: rcrd.SessionStartLimit

.. autoclass:: rcrd.SoundboardSounds

.. autoclass:: rcrd.ThreadDelete

.. autoclass:: rcrd.ThreadListSync

.. autoclass:: rcrd.ThreadMembersUpdate

.. autoclass:: rcrd.TypingStart

.. autoclass:: rcrd.VoiceChannelEffectSend

.. autoclass:: rcrd.VoiceChannelStartTimeUpdate

.. autoclass:: rcrd.VoiceChannelStatusUpdate

.. autoclass:: rcrd.VoiceServerUpdate

.. autoclass:: rcrd.WebhooksUpdate
