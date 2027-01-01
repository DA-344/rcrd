import array
import asyncio
import io
import shutil
import unittest
import wave
from typing import Any, assert_type

import rcrd

# Opus frames of 20 milliseconds that can be decoded: silence.
FRAME = b"\xf8\xff\xfe"
HAS_FFMPEG = shutil.which("ffmpeg") is not None


class FakeReceiver:
    def __init__(self, connection):
        self.connection = connection

    async def next_events(self):
        return await self.connection.events.get()


class FakeConnection:
    """What the sinks use of a voice connection. The events are put in a queue by the tests."""

    def __init__(self):
        self.events = asyncio.Queue()
        self.sink = None
        self.decode = None
        self.fetched = []

    def _receive(self, decode):
        self.decode = decode
        return FakeReceiver(self)

    def _set_sink(self, sink):
        self.sink = sink

    def _stop_receiving(self):
        self.events.put_nowait([])

    async def _fetch_user(self, user_id):
        self.fetched.append(user_id)
        if user_id == 404:
            raise LookupError("unknown user")
        return rcrd.User.from_dict(
            {"id": str(user_id), "username": f"user{user_id}", "discriminator": "0"}
        )

    def put(self, *events):
        self.events.put_nowait(list(events))


async def start(sink) -> Any:
    connection: Any = FakeConnection()
    await rcrd.sinks._start(connection, sink)
    return connection


async def stop(connection) -> Any:
    return await asyncio.wait_for(rcrd.sinks._stop(connection), 5)


def audio(user_id, time, **options):
    return ("audio", (rcrd.AudioFrame(user_id, FRAME, time=time, **options),))


class AudioSinkTests(unittest.IsolatedAsyncioTestCase):
    async def test_methods_and_listeners_are_called_in_order(self):
        calls = []

        class Sink(rcrd.AudioSink):
            async def on_speaking_start(self, user):
                await asyncio.sleep(0.01)
                calls.append(("method", user.username))

        sink = Sink()

        @sink.event
        async def on_start() -> None:
            calls.append("start")

        @sink.listen("speaking_start")
        async def first(user: rcrd.Member | rcrd.User) -> None:
            calls.append(("first", user.id))

        @sink.listen("speaking_start")
        async def second(user: rcrd.Member | rcrd.User) -> None:
            calls.append(("second", user.id))

        @sink.listen("audio")
        async def on_frame(frame: rcrd.AudioFrame) -> None:
            assert_type(frame.pcm, bytes)
            calls.append((frame.user_id, frame.time, frame.pcm))

        @sink.listen("ssrc")
        async def on_ssrc(user_id: int, ssrc: int) -> None:
            calls.append((user_id, ssrc))

        @sink.listen("stop")
        async def ended() -> None:
            calls.append("stop")

        connection = await start(sink)
        self.assertTrue(connection.decode)
        connection.put(("ssrc", (5, 1)), ("user_connect", (6,)))
        connection.put(("speaking_start", (5,)), audio(5, 0.5, pcm=b"\1\0\2\0"))
        connection.put(("speaking_stop", (5,)), ("speaking_start", (5,)))
        self.assertIs(await stop(connection), sink)
        speaking = [("method", "user5"), ("first", 5), ("second", 5)]
        self.assertEqual(
            calls,
            ["start", (5, 1), *speaking, (5, 0.5, b"\1\0\2\0"), *speaking, "stop"],
        )
        # Only users that somebody listens to are fetched, and only once.
        self.assertEqual(connection.fetched, [5])

    async def test_errors_do_not_end_the_recording(self):
        errors = []

        class Sink(rcrd.AudioSink):
            async def on_speaking_start(self, user):
                raise KeyError("broken")

            async def on_error(self, event, error):
                errors.append((event, type(error)))

        sink = Sink()
        received = []

        @sink.event
        async def on_speaking_start(user):
            received.append(user.id)

        connection = await start(sink)
        connection.put(("speaking_start", (404,)), ("speaking_start", (5,)))
        await stop(connection)
        self.assertEqual(received, [5])
        self.assertEqual(
            errors, [("speaking_start", LookupError), ("speaking_start", KeyError)]
        )

        sink = rcrd.AudioSink()
        sink.listen("start")(Sink().on_speaking_start)  # ty: ignore[invalid-argument-type]
        connection = await start(sink)
        with self.assertLogs("rcrd", "ERROR"):
            await stop(connection)

    async def test_a_sink_can_stop_its_own_recording(self):
        sink = rcrd.PCMSink()
        stopped = asyncio.Event()
        connection = await start(sink)

        @sink.listen("speaking_stop")
        async def finish(user: rcrd.Member | rcrd.User) -> None:
            await rcrd.sinks._stop(connection)

        @sink.event
        async def on_stop() -> None:
            stopped.set()

        connection.put(("speaking_stop", (5,)))
        await asyncio.wait_for(stopped.wait(), 5)
        await asyncio.sleep(0)
        self.assertIsNone(connection.sink)
        self.assertIsNone(sink.connection)

    async def test_invalid_use(self):
        sink = rcrd.PCMSink()
        connection = await start(sink)
        with self.assertRaises(rcrd.ClientException):
            await rcrd.sinks._start(connection, rcrd.PCMSink())
        with self.assertRaises(rcrd.ClientException):
            await start(sink)
        with self.assertRaises(TypeError):
            await start(rcrd.PCMSink)
        await stop(connection)
        with self.assertRaises(rcrd.ClientException):
            await stop(connection)

        with self.assertRaises(ValueError):
            sink.listen("speaking")  # ty: ignore[no-matching-overload]
        with self.assertRaises(ValueError):

            @sink.event
            async def speaking_start(user): ...

        with self.assertRaises(TypeError):

            @sink.event
            def on_audio(frame): ...

        with self.assertRaisesRegex(ValueError, "was not decoded"):
            rcrd.AudioFrame(5, FRAME).pcm
        with self.assertRaises(ValueError):
            rcrd.AudioFrame(5, FRAME, time=-1)


class MultiSinkTests(unittest.IsolatedAsyncioTestCase):
    async def test_every_sink_receives_everything(self):
        calls = []
        errors = []

        class Broken(rcrd.AudioSink):
            async def on_audio(self, frame):
                raise KeyError

            async def on_error(self, event, error):
                errors.append(event)

        pcm, ogg = rcrd.PCMSink(), rcrd.OggSink()
        sink = rcrd.MultiSink(Broken(), rcrd.MultiSink(pcm), ogg)

        @sink.event
        async def on_speaking_start(user: rcrd.Member | rcrd.User) -> None:
            calls.append("parent")

        @ogg.listen("speaking_start")
        async def started(user: rcrd.Member | rcrd.User) -> None:
            calls.append(user.id)

        @ogg.event
        async def on_stop() -> None:
            calls.append("stop")

        connection = await start(sink)
        self.assertTrue(connection.decode)
        self.assertIs(ogg.connection, connection)
        self.assertIs(pcm.connection, connection)
        for used in (ogg, rcrd.MultiSink(pcm)):
            with self.assertRaises(rcrd.ClientException):
                await start(used)
        connection.put(("speaking_start", (5,)), audio(5, 0), audio(5, 0.02))
        self.assertIs(await stop(connection), sink)
        self.assertEqual(calls, [5, "parent", "stop"])
        self.assertEqual(errors, ["audio", "audio"])
        self.assertEqual(connection.fetched, [5])
        self.assertEqual(len(await pcm.get_audio(5)), 2 * 960 * 4)
        self.assertTrue((await ogg.get_audio(5)).startswith(b"OggS"))
        self.assertIsNone(ogg.connection)
        await stop(await start(ogg))

    async def test_audio_is_only_decoded_if_needed(self):
        sink = rcrd.MultiSink(rcrd.PCMSink(), rcrd.OggSink())
        connection = await start(sink)
        self.assertFalse(connection.decode)
        await stop(connection)

        @sink.event
        async def on_audio(frame: rcrd.AudioFrame) -> None: ...

        connection = await start(sink)
        self.assertTrue(connection.decode)
        await stop(connection)

    async def test_invalid_sinks(self):
        sink = rcrd.PCMSink()
        with self.assertRaises(ValueError):
            rcrd.MultiSink()
        with self.assertRaises(ValueError):
            rcrd.MultiSink(sink, rcrd.MultiSink(sink))
        with self.assertRaises(TypeError):
            rcrd.MultiSink(rcrd.PCMSink)  # ty: ignore[invalid-argument-type]


class RecordingSinkTests(unittest.IsolatedAsyncioTestCase):
    async def record(self, sink):
        connection = await start(sink)
        self.assertFalse(connection.decode)
        connection.put(audio(5, 0), audio(6, 1), audio(6, 1.02), audio(5, 2))
        await stop(connection)

    async def test_pcm(self):
        sink = rcrd.PCMSink()
        with self.assertRaisesRegex(ValueError, "no audio of anybody"):
            await sink.get_audio()
        await self.record(sink)
        self.assertEqual(sink.users, [5, 6])
        second = 48000 * 4
        frame = second // 50
        self.assertEqual(len(await sink.get_audio(5)), 2 * second + frame)
        user = rcrd.User.from_dict({"id": "6", "username": "u", "discriminator": "0"})
        self.assertEqual(len(await sink.get_audio(user)), second + 2 * frame)
        self.assertEqual(len(await sink.get_audio()), 2 * second + frame)
        with self.assertRaisesRegex(ValueError, "no audio of the user 7"):
            await sink.get_audio(7)

        sink.keep_silence = False
        self.assertEqual(len(await sink.get_audio(5)), 2 * frame)
        # It continues after the existing audio, which ended after 2.02 seconds.
        sink.keep_silence = True
        await self.record(sink)
        self.assertEqual(len(await sink.get_audio()), 4 * second + 2 * frame)
        sink.clear()
        self.assertEqual(sink.users, [])

    async def test_files(self):
        sink = rcrd.WAVSink()
        await self.record(sink)
        file = await sink.get_file(6)
        self.assertEqual(file.filename, "6.wav")
        with wave.open(io.BytesIO(file.data)) as audio_file:
            self.assertEqual(audio_file.getnframes(), 48000 + 1920)
        self.assertEqual((await sink.get_file()).filename, "recording.wav")
        self.assertEqual((await sink.get_file(6, filename="a.wav")).filename, "a.wav")

        ogg = rcrd.OggSink()
        await self.record(ogg)
        for user in (5, None):
            self.assertTrue((await ogg.get_audio(user)).startswith(b"OggS"))

    async def test_frames_can_be_filtered_and_formats_added(self):
        class Loudest(rcrd.RecordingSink):
            extension = "txt"

            async def on_audio(self, frame):
                if frame.user_id == 5:
                    await super().on_audio(frame)

            def encode(self, pcm):
                samples = array.array("h", b"".join(pcm))
                return str(max(samples)).encode()

        sink = Loudest()
        await self.record(sink)
        self.assertEqual(sink.users, [5])
        self.assertEqual((await sink.get_file(5)).data, b"0")

    async def test_missing_ffmpeg_is_known_before_recording(self):
        for cls in (rcrd.MP3Sink, rcrd.M4ASink):
            with self.assertRaisesRegex(FileNotFoundError, "no-such-ffmpeg"):
                cls(executable="no-such-ffmpeg")

    @unittest.skipUnless(HAS_FFMPEG, "FFmpeg is not installed")
    async def test_ffmpeg(self):
        mp3 = rcrd.MP3Sink(bitrate=96)
        await self.record(mp3)
        data = await mp3.get_audio()
        self.assertTrue(data.startswith((b"ID3", b"\xff\xfb")))
        m4a = rcrd.M4ASink()
        await self.record(m4a)
        file = await m4a.get_file(5)
        self.assertEqual((file.filename, file.data[4:8]), ("5.m4a", b"ftyp"))
        flac = rcrd.FFmpegSink("flac")
        await self.record(flac)
        self.assertTrue((await flac.get_audio(5)).startswith(b"fLaC"))

        broken = rcrd.FFmpegSink("mp3", options=["-c:a", "no-such-codec"])
        await self.record(broken)
        with self.assertRaisesRegex(RuntimeError, "no-such-codec"):
            await broken.get_audio()


if __name__ == "__main__":
    unittest.main()
