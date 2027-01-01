Changelog
=========

The format is based on `Keep a Changelog <https://keepachangelog.com/en/1.1.0/>`_.

Unreleased
----------

Added
~~~~~

- ``VoiceConnection.start_recording`` and ``stop_recording`` receive the audio of other users with a sink. The
  audio is sorted, decrypted and decoded.

  - ``OggSink``, ``WAVSink``, ``PCMSink``, ``MP3Sink``, ``M4ASink`` and ``FFmpegSink`` return the audio of each
    user, or of everybody together, as a file.
  - ``AudioSink`` can be subclassed to use the audio immediately, and ``RecordingSink`` to add a format.
  - ``MultiSink`` uses several sinks for the same recording.
  - ``sink.event`` and ``sink.listen`` add listeners, for example for users who start speaking.

Changed
~~~~~~~

- ``VoiceProtocol.update`` is now split into ``on_voice_server_update`` and ``on_voice_state_update``, which
  receive the events separately. The current values of both are in ``VoiceProtocol.info``.
- ``VoiceConnection.recv`` is now ``next_event``. It only returns the events of the connection, and not audio.

Deprecated
~~~~~~~~~~

Removed
~~~~~~~

- The ``receive_audio`` parameter of ``connect()``. Use ``VoiceConnection.start_recording`` at any time instead.

Fixed
~~~~~

- Voice connections are not closed anymore when somebody moves the client to another channel.

Security
~~~~~~~~

0.2.0 (2026-12-27)
------------------

Added
~~~~~

- ``connect()`` has a ``cls`` parameter for the class of the voice connection. It is a subclass of
  ``VoiceConnection``, or of the new ``VoiceProtocol`` to connect with something else, such as Lavalink.
- ``voice_connection()`` for interactions, messages and contexts, and ``Client.voice_connections``.

Changed
~~~~~~~

- The attributes of objects are only converted to Python once, and released together with the object. Before,
  every access created a new object, so ``message.author`` was copied each time. Lists are still new, because
  they can be changed.
- ``voice_connection()`` returns the same object as ``connect()``, which can also receive events. It returns
  :data:`None` if the connection has ended.
- ``Client.close`` leaves the voice channels. The client also leaves a channel if connecting to it fails.

0.1.1 (2026-12-24)
------------------

Added
~~~~~

- ``UNSET``, the default of the parameters of ``edit`` methods. A parameter that is ``UNSET`` or left out is
  not changed.
- ``Http.request`` makes a request to any route, with the same rate limits and exceptions as the other
  methods.
- ``Guild.edit_channel_positions`` and ``Guild.edit_role_positions`` move many channels or roles at once.
- The settings of forums in ``edit`` and ``Guild.create_channel``: ``available_tags``,
  ``default_reaction_emoji``, ``default_sort_order``, ``default_forum_layout``,
  ``default_tag_setting``, ``default_thread_rate_limit_per_user`` and ``default_auto_archive_duration``.
- ``Http.fetch_application`` and ``Http.edit_application``, and the classes ``Application`` and ``Team``.
- ``Client.is_owner`` and ``Client.fetch_owner_ids``.
- Methods for more routes:

  - Application emojis, and the metadata of linked roles.
  - Archived threads, single thread members, and searching threads and messages.
  - Ending polls, and fetching who voted.
  - Editing follow-up messages of interactions.
  - Starting and fetching the stage of a channel, and editing voice states in one.
  - Custom stickers and sticker packs.
  - Invites, vanity invites and guild templates.
  - Onboarding, the welcome screen, the widget and incident actions of guilds.
  - Requests to join a guild, and adding members with an access token.
  - The users who can accept an invite. ``create_invite`` also has ``target_user_ids`` and ``role_ids``.
  - The dates of repeating scheduled events that are changed or cancelled.
  - The public widget and the guide for new members of guilds.
  - Webhooks with data in the format of Slack or GitHub.
  - The members of group direct messages, and running activities.
  - Editing the permissions of commands with an access token.
  - What an access token can be used for, and the linked roles, entitlements and OpenID Connect data of its
    user.
  - The permissions of roles, the voice regions, and editing the current user.
- ``timeout``, ``max_retries`` and ``base_url`` in ``Client`` and ``Http``.
- The exceptions ``NotFound``, ``Forbidden`` and ``ConnectionFailed``, which are all an
  ``HTTPException``.
- ``aliases`` for groups, which are used with a prefix.
- A fourth type argument of ``Client`` for the type of its cache.
- ``fetch_permissions_for`` for the channels of guilds, which is the same as ``permissions_for``.
- A warning is logged if a component or modal listener can never be called, because an earlier one has a
  template that matches the same custom IDs.

Changed
~~~~~~~

- :data:`None` removes the value of a parameter in ``edit`` methods, such as the topic of a channel. Before, it
  was the same as leaving out the parameter, which is now ``UNSET``. A value that cannot be removed raises
  :exc:`TypeError`.
- There is one wheel for every version of CPython from 3.12, instead of one for each version. It is also
  smaller.
- Values are only suggested for options to users who pass the checks of the command.
- A token with characters that cannot be sent raises :exc:`ValueError`, without showing the token.

Removed
~~~~~~~

- The wheels for PyPy and for Linux on armv7, s390x and ppc64le. rcrd can still be built from its source there.

Fixed
~~~~~

- A request that creates something is no longer sent again if Discord might already have received it, which
  could create it twice. Messages are still sent again, with a nonce that prevents duplicates.
- ``status``, ``code``, ``message`` and ``errors`` exist on every ``HTTPException``, and ``__cause__`` is
  the reason why a connection failed.
- ``Ready.shard`` is a tuple, and its type is no longer ``dict[str, Any]``.
- The ``guild_id`` of members inside objects created with ``from_dict`` is set without an HTTP client.
- ``Interaction.guild`` has a precise type, ``InteractionGuild``.
- The documentation of ``GUILD_DELETE`` explains that it is also sent during outages.

0.1.0 (2026-12-21)
------------------

The first release.

Added
~~~~~

- A client for the Discord gateway and HTTP API, written in Rust.
- Slash commands, context menus, prefix commands and duet commands, with hooks and error handlers.
- Components and modals.
- Bundles and modules, which can be reloaded while the bot is running.
- A configurable cache and configurable rate limits.
- ``rcrd.__version__`` and ``rcrd.version_info``.
