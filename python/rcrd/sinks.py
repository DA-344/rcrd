"""Sinks receive the audio of the other users in a voice channel.

A sink is passed to :meth:`VoiceConnection.start_recording`. The ones that keep the audio, such as
:class:`MP3Sink`, return it as a file later. Inherit from :class:`AudioSink` to use the audio while
people are speaking, or from :class:`RecordingSink` to add another format.
"""

from __future__ import annotations

import asyncio
import io
import logging
import shutil
import subprocess
import tempfile
import wave
from abc import ABC, abstractmethod
from collections.abc import Callable, Iterator, Sequence
from pathlib import Path
from typing import TYPE_CHECKING, Any, Literal, overload

from ._rcrd import ClientException, File, _Recording
from ._typing import check_callback, maybe_await

if TYPE_CHECKING:
    from collections.abc import Coroutine

    from ._rcrd import AudioFrame, Member, User, VoiceConnection, _VoiceReceiver
    from .protocols import SnowflakeLike

    type _Listener[*Ts] = Callable[[*Ts], Coroutine[Any, Any, Any]]
    type _ListenerDecorator[*Ts] = Callable[[_Listener[*Ts]], _Listener[*Ts]]

__all__ = (
    "AudioSink",
    "FFmpegSink",
    "M4ASink",
    "MP3Sink",
    "MultiSink",
    "OggSink",
    "PCMSink",
    "RecordingSink",
    "WAVSink",
)

log = logging.getLogger("rcrd")

SAMPLE_RATE = 48_000
CHANNELS = 2

# The events whose first argument is replaced with the user it belongs to.
_USER_EVENTS = {"user_connect", "user_disconnect", "speaking_start", "speaking_stop"}
_EVENTS = {"start", "stop", "ssrc", "audio", *_USER_EVENTS}


class AudioSink:
    """The base class of everything that receives audio.

    The methods that start with ``on_`` are called when something happens, and do nothing by default.
    Override the ones you need:

    .. code-block:: python3

        class Transcriber(rcrd.AudioSink):
            async def on_speaking_start(self, user: rcrd.Member | rcrd.User) -> None:
                print(f"{user.display_name} is speaking")

            async def on_audio(self, frame: rcrd.AudioFrame) -> None:
                await transcriber.send(frame.user_id, frame.pcm)

        await connection.start_recording(Transcriber())

    Listeners can also be added to any sink with :meth:`event` and :meth:`listen`, without a class.

    They are called one after another, in the order in which things happened. Audio is not lost if one
    takes long, but the next ones have to wait for it, so start a task for slow work.
    """

    decode: bool = True
    """:class:`bool`: Whether the audio is decoded, which makes :attr:`AudioFrame.pcm` available. Set this to :data:`False` in a subclass that only needs :attr:`AudioFrame.opus`."""

    # These are defaults, so that subclasses do not have to call super().__init__().
    _connection: VoiceConnection | None = None
    _task: asyncio.Task[None] | None = None
    _listeners: dict[str, list[Callable[..., Any]]] | None = None

    @property
    def connection(self) -> VoiceConnection | None:
        """:class:`VoiceConnection` | :data:`None`: The connection that is being recorded, or :data:`None` if the sink is not used at the moment."""
        return self._connection

    async def on_start(self) -> None:
        """|coro|

        Called when the recording starts.
        """

    async def on_stop(self) -> None:
        """|coro|

        Called when the recording ends, after everything else was received. This is also called if
        the client leaves the channel or loses the connection.
        """

    async def on_ssrc(self, user_id: int, ssrc: int) -> None:
        """|coro|

        Called when the SSRC of a user is received, which identifies their audio. It is already
        used to find the user and to decrypt the audio, so most sinks do not need this.

        Parameters
        -----------
        user_id: :class:`int`
            The ID of the user.
        ssrc: :class:`int`
            The SSRC of the user.
        """

    async def on_user_connect(self, user: Member | User) -> None:
        """|coro|

        Called when a user joins the voice channel.

        Parameters
        -----------
        user: :class:`Member` | :class:`User`
            The user who joined.
        """

    async def on_user_disconnect(self, user: Member | User) -> None:
        """|coro|

        Called when a user leaves the voice channel.

        Parameters
        -----------
        user: :class:`Member` | :class:`User`
            The user who left.
        """

    async def on_speaking_start(self, user: Member | User) -> None:
        """|coro|

        Called when a user starts speaking, before their audio is received.

        Parameters
        -----------
        user: :class:`Member` | :class:`User`
            The user who is speaking.
        """

    async def on_speaking_stop(self, user: Member | User) -> None:
        """|coro|

        Called when a user has stopped speaking for a quarter of a second.

        Parameters
        -----------
        user: :class:`Member` | :class:`User`
            The user who was speaking.
        """

    async def on_audio(self, frame: AudioFrame) -> None:
        """|coro|

        Called for the audio of every user, about 50 times per second while they are speaking. The
        frames of each user are in the right order.

        Parameters
        -----------
        frame: :class:`AudioFrame`
            The audio, and who it is from.
        """

    async def on_error(self, event: str, error: Exception) -> None:
        """|coro|

        Called when one of the other methods or a listener raises an exception. The recording
        continues. Logs the exception by default.

        Parameters
        -----------
        event: :class:`str`
            The name of the event, such as ``audio``.
        error: :class:`Exception`
            The exception.
        """
        log.error("the sink could not handle %r", event, exc_info=error)

    def event[F: Callable[..., Any]](self, func: F) -> F:
        """A decorator that adds a listener. The event is determined by the name of the coroutine,
        which is the same as the name of the method, such as ``on_speaking_start``:

        .. code-block:: python3

            sink = rcrd.MP3Sink()

            @sink.event
            async def on_speaking_start(user: rcrd.Member | rcrd.User) -> None:
                print(f"{user.display_name} is speaking")

        Parameters
        -----------
        func: F
            The coroutine to add.

        Raises
        -------
        TypeError
            The function is not a coroutine.
        ValueError
            The name of the function does not belong to an event.

        Returns
        --------
        F
            The coroutine that was added.
        """
        name = getattr(func, "__name__", "")
        if not name.startswith("on_"):
            raise ValueError(f"listeners are named on_<event>, got {name!r}")
        return self._listen(name[3:])(func)

    @overload
    def listen(self, event: Literal["start", "stop"]) -> _ListenerDecorator[()]: ...

    @overload
    def listen(self, event: Literal["ssrc"]) -> _ListenerDecorator[int, int]: ...

    @overload
    def listen(
        self,
        event: Literal[
            "user_connect", "user_disconnect", "speaking_start", "speaking_stop"
        ],
    ) -> _ListenerDecorator[Member | User]: ...

    @overload
    def listen(self, event: Literal["audio"]) -> _ListenerDecorator[AudioFrame]: ...

    def listen(self, event: str) -> Any:
        """A decorator that adds a listener for an event. A sink can have several for the same event,
        which are called after its own method.

        Parameters
        -----------
        event: :class:`str`
            The name of the event, which is the name of the method without ``on_``, such as
            ``"speaking_start"``.

        Raises
        -------
        ValueError
            The event does not exist.

        Returns
        --------
        Callable
            The decorator that adds the coroutine.
        """
        return self._listen(event)

    def _listen(self, event: str) -> Callable[[Any], Any]:
        if event not in _EVENTS:
            raise ValueError(f"unknown event {event!r}")

        def decorator(func: Any) -> Any:
            check_callback(func)
            if self._listeners is None:
                self._listeners = {}
            self._listeners.setdefault(event, []).append(func)
            return func

        return decorator

    def _callbacks(self, event: str) -> list[Callable[..., Any]]:
        name = f"on_{event}"
        callbacks: list[Callable[..., Any]] = []
        if getattr(type(self), name) is not getattr(AudioSink, name):
            callbacks.append(getattr(self, name))
        if self._listeners is not None:
            callbacks += self._listeners.get(event, ())
        return callbacks

    def _is_used(self) -> bool:
        return self._connection is not None

    def _needs_pcm(self) -> bool:
        return self.decode

    def _attach(self, connection: VoiceConnection) -> None:
        self._connection = connection

    def _detach(self) -> None:
        self._connection = None

    def _wants(self, event: str) -> bool:
        return bool(self._callbacks(event))

    async def _report(self, event: str, error: Exception) -> None:
        try:
            await self.on_error(event, error)
        except Exception:
            log.exception("the error handler of a sink raised an exception")

    async def _dispatch(self, event: str, *args: Any) -> None:
        for callback in self._callbacks(event):
            try:
                await maybe_await(callback(*args))
            except Exception as error:
                await self._report(event, error)

    async def _run(self, connection: VoiceConnection, receiver: _VoiceReceiver) -> None:
        users: dict[int, Member | User] = {}
        try:
            await self._dispatch("start")
            while events := await receiver.next_events():
                for event, args in events:
                    # Nobody is fetched if nothing uses them.
                    if event in _USER_EVENTS and self._wants(event):
                        (user_id,) = args
                        if user_id not in users:
                            try:
                                users[user_id] = await connection._fetch_user(user_id)
                            except Exception as error:
                                await self._report(event, error)
                                continue
                        args = (users[user_id],)
                    await self._dispatch(event, *args)
            await self._dispatch("stop")
        finally:
            # Also if the task was cancelled.
            connection._stop_receiving()
            connection._set_sink(None)
            self._detach()
            self._task = None


async def _start(connection: VoiceConnection, sink: AudioSink) -> None:
    if not isinstance(sink, AudioSink):
        raise TypeError(f"expected an AudioSink, got {type(sink).__name__}")
    if connection.sink is not None:
        raise ClientException("the connection is already recording")
    if sink._is_used():
        raise ClientException("the sink is already used by a recording")
    receiver = connection._receive(sink._needs_pcm())
    connection._set_sink(sink)
    sink._attach(connection)
    sink._task = asyncio.create_task(
        sink._run(connection, receiver), name="rcrd-recording"
    )


async def _stop(connection: VoiceConnection) -> AudioSink:
    sink = connection.sink
    if sink is None:
        raise ClientException("the connection is not recording")
    connection._stop_receiving()
    task = sink._task
    # A listener of the sink can stop the recording, and cannot wait for itself.
    if task is not None and task is not asyncio.current_task():
        await asyncio.wait([task])
    return sink


class MultiSink(AudioSink):
    """Gives everything it receives to several sinks, because a connection only has one sink at a time.

    .. code-block:: python3

        mp3 = rcrd.MP3Sink()
        ogg = rcrd.OggSink()
        await connection.start_recording(rcrd.MultiSink(mp3, ogg))
        await asyncio.sleep(30)
        await connection.stop_recording()

        files = [await mp3.get_file(), await ogg.get_file()]

    The sinks are called in the given order, each with its own listeners. An exception in one of them is
    passed to its own :meth:`~AudioSink.on_error` and does not affect the others. The methods and listeners
    of this sink are called after them.

    Every :class:`RecordingSink` keeps its own copy of the audio in memory.

    Parameters
    -----------
    *sinks: :class:`AudioSink`
        The sinks that receive the audio. They can also be a :class:`MultiSink`.

    Raises
    -------
    TypeError
        One of them is not an :class:`AudioSink`.
    ValueError
        There are no sinks, or the same one was given twice.
    """

    def __init__(self, *sinks: AudioSink) -> None:
        """Creates a sink. The parameters are described in the class."""
        if not sinks:
            raise ValueError("at least one sink is required")
        for sink in sinks:
            if not isinstance(sink, AudioSink):
                raise TypeError(f"expected an AudioSink, got {type(sink).__name__}")
        self.sinks = sinks
        """tuple[:class:`AudioSink`, ...]: The sinks that receive the audio."""
        leaves = list(self._leaves())
        if len({id(sink) for sink in leaves}) != len(leaves):
            raise ValueError("the same sink was given twice")

    def _leaves(self) -> Iterator[AudioSink]:
        for sink in self.sinks:
            if isinstance(sink, MultiSink):
                yield from sink._leaves()
            else:
                yield sink

    def _needs_pcm(self) -> bool:
        # It is only decoded once for all of them, and not if they only keep it.
        return (self.decode and bool(self._callbacks("audio"))) or any(
            sink._needs_pcm() for sink in self.sinks
        )

    def _is_used(self) -> bool:
        return super()._is_used() or any(sink._is_used() for sink in self.sinks)

    def _attach(self, connection: VoiceConnection) -> None:
        super()._attach(connection)
        for sink in self.sinks:
            sink._attach(connection)

    def _detach(self) -> None:
        super()._detach()
        for sink in self.sinks:
            sink._detach()

    def _wants(self, event: str) -> bool:
        return super()._wants(event) or any(sink._wants(event) for sink in self.sinks)

    async def _dispatch(self, event: str, *args: Any) -> None:
        for sink in self.sinks:
            await sink._dispatch(event, *args)
        await super()._dispatch(event, *args)


class RecordingSink(AudioSink, ABC):
    """The base class of sinks that keep the audio, and return it in some format.

    The audio is kept in memory as it was received, which usually needs about 0.5 MB per minute of
    speech. It is only converted by :meth:`get_audio` and :meth:`get_file`, which can be used during and after the
    recording:

    .. code-block:: python3

        sink = rcrd.MP3Sink()
        await connection.start_recording(sink)
        await asyncio.sleep(30)
        await connection.stop_recording()

        for user_id in sink.users:
            await channel.send(f"<@{user_id}>", files=[await sink.get_file(user_id)])

    A sink that is used for another recording continues after the audio it already has. Create a new one
    or call :meth:`clear` to start from the beginning.

    Inherit from this class and implement :meth:`encode` to add a format. :class:`FFmpegSink` is easier if
    FFmpeg supports it. A subclass that overrides :meth:`on_audio` has to call ``super().on_audio(frame)``
    for the audio that should be kept.

    Parameters
    -----------
    keep_silence: :class:`bool`
        Whether the audio of a user starts when the recording started and contains the pauses. This is
        needed to play the audio of several users together. Otherwise, it only has what they said.
    """

    decode: bool = False

    extension: str
    """:class:`str`: The extension of the files, without a dot."""

    def __init__(self, *, keep_silence: bool = True) -> None:
        """Creates a sink. The parameters are described in the class."""
        self.keep_silence = keep_silence
        """:class:`bool`: Whether the audio contains the pauses."""
        self._recording = _Recording()

    def _attach(self, connection: VoiceConnection) -> None:
        super()._attach(connection)
        self._recording.resume()

    async def on_audio(self, frame: AudioFrame) -> None:
        """|coro|

        Keeps the audio.

        Parameters
        -----------
        frame: :class:`AudioFrame`
            The audio, and who it is from.
        """
        self._recording.push(frame)

    @abstractmethod
    def encode(self, pcm: Iterator[bytes]) -> bytes:
        """Converts decoded audio to the format of the sink. This is called in another thread, so it can
        take long without blocking the client.

        Parameters
        -----------
        pcm: Iterator[:class:`bytes`]
            The audio in parts of up to one second: signed 16-bit little-endian samples, with a sample
            rate of 48 kHz and two channels.

        Returns
        --------
        :class:`bytes`
            The contents of the file.
        """

    def _convert(self, user_id: int | None) -> bytes | None:
        pcm = self._recording.read(user_id, self.keep_silence)
        return None if pcm is None else self.encode(pcm)

    @property
    def users(self) -> list[int]:
        """list[:class:`int`]: The IDs of the users who said something."""
        return self._recording.users()

    def clear(self) -> None:
        """Removes the audio that was recorded."""
        self._recording.clear()

    async def get_audio(self, user: SnowflakeLike | None = None) -> bytes:
        """|coro|

        Converts the audio of a user to the format of the sink.

        Parameters
        -----------
        user: :class:`SnowflakeLike` | :data:`None`
            The user or their ID. If this is :data:`None`, the audio of everybody is mixed together,
            which always contains the pauses.

        Raises
        -------
        ValueError
            The user did not say anything, or nobody did.
        RuntimeError
            The audio could not be converted.

        Returns
        --------
        :class:`bytes`
            The contents of the file.
        """
        user_id = None if user is None else _user_id(user)
        audio = await asyncio.to_thread(self._convert, user_id)
        if audio is None:
            who = "anybody" if user_id is None else f"the user {user_id}"
            raise ValueError(f"no audio of {who} was recorded")
        return audio

    async def get_file(
        self, user: SnowflakeLike | None = None, *, filename: str | None = None
    ) -> File:
        """|coro|

        Converts the audio of a user to a file that can be sent with a message.

        Parameters
        -----------
        user: :class:`SnowflakeLike` | :data:`None`
            The user or their ID. If this is :data:`None`, the audio of everybody is mixed together.
        filename: :class:`str` | :data:`None`
            The name of the file. Defaults to the ID of the user, or to ``recording``.

        Raises
        -------
        ValueError
            The user did not say anything, or nobody did.
        RuntimeError
            The audio could not be converted.

        Returns
        --------
        :class:`File`
            The created file.
        """
        audio = await self.get_audio(user)
        if filename is None:
            name = "recording" if user is None else _user_id(user)
            filename = f"{name}.{self.extension}"
        return File(audio, filename)


def _user_id(user: SnowflakeLike) -> int:
    return int(user) if isinstance(user, (int, str)) else int(user.id)


class PCMSink(RecordingSink):
    """Keeps the audio, and returns it without a header: signed 16-bit little-endian samples, with a
    sample rate of 48 kHz and two channels. One minute needs 11.5 MB.

    Parameters
    -----------
    keep_silence: :class:`bool`
        Whether the audio contains the pauses. See :class:`RecordingSink`.
    """

    extension: str = "pcm"

    def encode(self, pcm: Iterator[bytes]) -> bytes:
        """Joins the audio."""
        return b"".join(pcm)


class WAVSink(RecordingSink):
    """Keeps the audio, and returns it as WAV files. One minute needs 11.5 MB.

    Parameters
    -----------
    keep_silence: :class:`bool`
        Whether the audio contains the pauses. See :class:`RecordingSink`.
    """

    extension: str = "wav"

    def encode(self, pcm: Iterator[bytes]) -> bytes:
        """Adds the header of a WAV file."""
        buffer = io.BytesIO()
        with wave.open(buffer, "wb") as file:
            file.setnchannels(CHANNELS)
            file.setsampwidth(2)
            file.setframerate(SAMPLE_RATE)
            for part in pcm:
                file.writeframesraw(part)
        return buffer.getvalue()


class OggSink(RecordingSink):
    """Keeps the audio, and returns it as Ogg Opus files.

    This is the fastest format. The files are small and have the original quality, because the audio of a
    user is not converted. Discord can play them, and FFmpeg is not needed.

    Parameters
    -----------
    keep_silence: :class:`bool`
        Whether the audio contains the pauses. See :class:`RecordingSink`.
    """

    extension: str = "ogg"

    def _convert(self, user_id: int | None) -> bytes | None:
        return self._recording.to_ogg(user_id, self.keep_silence)

    def encode(self, pcm: Iterator[bytes]) -> bytes:
        """Not used, because the audio does not have to be decoded."""
        raise NotImplementedError


class FFmpegSink(RecordingSink):
    """Keeps the audio, and converts it with `FFmpeg <https://ffmpeg.org>`_, which has to be installed.

    .. code-block:: python3

        sink = rcrd.FFmpegSink("flac")
        quiet = rcrd.FFmpegSink("mp3", options=["-filter:a", "volume=0.5"])

    Parameters
    -----------
    extension: :class:`str`
        The extension of the files, which also determines the format.
    options: Sequence[:class:`str`]
        The options for the output that are passed to FFmpeg.
    executable: :class:`str`
        The name or path of FFmpeg.
    keep_silence: :class:`bool`
        Whether the audio contains the pauses. See :class:`RecordingSink`.

    Raises
    -------
    FileNotFoundError
        FFmpeg is not installed.
    """

    def __init__(
        self,
        extension: str,
        *,
        options: Sequence[str] = (),
        executable: str = "ffmpeg",
        keep_silence: bool = True,
    ) -> None:
        """Creates a sink. The parameters are described in the class."""
        super().__init__(keep_silence=keep_silence)
        # It is better to know this before the recording than after it.
        path = shutil.which(executable)
        if path is None:
            raise FileNotFoundError(
                f"{executable!r} was not found. Install FFmpeg (https://ffmpeg.org) and add it to PATH, or use OggSink or WAVSink, which do not need it"
            )
        self.extension = extension
        self.options = tuple(options)
        """tuple[:class:`str`, ...]: The options for the output that are passed to FFmpeg."""
        self.executable = path
        """:class:`str`: The path of FFmpeg."""

    def encode(self, pcm: Iterator[bytes]) -> bytes:
        """Converts the audio with FFmpeg."""
        # Some formats can only be written to a file, because their header is changed at the end.
        with tempfile.TemporaryDirectory(prefix="rcrd-") as directory:
            output = Path(directory, f"audio.{self.extension}")
            errors = Path(directory, "errors.txt")
            command = [
                self.executable,
                *("-hide_banner", "-loglevel", "error", "-nostats"),
                *("-f", "s16le", "-ar", str(SAMPLE_RATE), "-ac", str(CHANNELS)),
                *("-i", "pipe:0", *self.options, str(output)),
            ]
            with (
                errors.open("wb") as stderr,
                subprocess.Popen(
                    command,
                    stdin=subprocess.PIPE,
                    stdout=subprocess.DEVNULL,
                    stderr=stderr,
                    creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                ) as process,
            ):
                assert process.stdin is not None
                try:
                    for part in pcm:
                        process.stdin.write(part)
                    process.stdin.close()
                except OSError:
                    # It ended early. The reason is in its output.
                    pass
                except BaseException:
                    process.kill()
                    raise
                code = process.wait()
            if code != 0 or not output.exists():
                reason = errors.read_text(encoding="utf-8", errors="replace").strip()
                raise RuntimeError(
                    f"FFmpeg could not convert the audio (exit code {code}): {reason}"
                )
            return output.read_bytes()


class MP3Sink(FFmpegSink):
    """Keeps the audio, and returns it as MP3 files. This needs `FFmpeg <https://ffmpeg.org>`_.

    Parameters
    -----------
    bitrate: :class:`int`
        The number of kilobits per second.
    executable: :class:`str`
        The name or path of FFmpeg.
    keep_silence: :class:`bool`
        Whether the audio contains the pauses. See :class:`RecordingSink`.

    Raises
    -------
    FileNotFoundError
        FFmpeg is not installed.
    """

    def __init__(
        self,
        *,
        bitrate: int = 128,
        executable: str = "ffmpeg",
        keep_silence: bool = True,
    ) -> None:
        """Creates a sink. The parameters are described in the class."""
        options = ("-c:a", "libmp3lame", "-b:a", f"{bitrate}k")
        super().__init__(
            "mp3", options=options, executable=executable, keep_silence=keep_silence
        )


class M4ASink(FFmpegSink):
    """Keeps the audio, and returns it as M4A files with AAC audio. This needs
    `FFmpeg <https://ffmpeg.org>`_.

    Parameters
    -----------
    bitrate: :class:`int`
        The number of kilobits per second.
    executable: :class:`str`
        The name or path of FFmpeg.
    keep_silence: :class:`bool`
        Whether the audio contains the pauses. See :class:`RecordingSink`.

    Raises
    -------
    FileNotFoundError
        FFmpeg is not installed.
    """

    def __init__(
        self,
        *,
        bitrate: int = 128,
        executable: str = "ffmpeg",
        keep_silence: bool = True,
    ) -> None:
        """Creates a sink. The parameters are described in the class."""
        # The index is moved to the start, so that the file can be played while it is downloaded.
        options = ("-c:a", "aac", "-b:a", f"{bitrate}k", "-movflags", "+faststart")
        super().__init__(
            "m4a", options=options, executable=executable, keep_silence=keep_silence
        )
