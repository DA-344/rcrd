import asyncio
import gc
import sys
import unittest
import weakref

import rcrd
from fake_discord import FakeDiscord, until


class Player(rcrd.VoiceProtocol):
    def __init__(self, channel):
        super().__init__(channel)
        self.calls = []
        self.queue = ["song"]

    async def connect(self, info):
        self.calls.append(("connect", info.channel_id, info.token))

    async def update(self, info):
        await asyncio.sleep(0)
        self.calls.append(("update", info.channel_id, info.token))

    async def disconnect(self):
        await asyncio.sleep(0)
        self.calls.append(("disconnect",))


class VoiceTests(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        self.discord = await self.enterAsyncContext(FakeDiscord())
        self.client = rcrd.Client(
            intents=rcrd.default_intents(),
            base_url=self.discord.base_url,
            compress=False,
        )
        self.assertEqual(self.client.voice_connections, [])
        await self.client.login("test")
        self.task = asyncio.create_task(self.client.connect())
        await until(lambda: self.client.is_ready)
        self.channel = rcrd.VoiceChannel.from_dict(
            {"id": "42", "type": 2, "guild_id": "30"}, self.client.http
        )
        self.guild = self.client.guild(30)

    async def asyncTearDown(self):
        await self.client.close()
        self.task.cancel()

    async def test_the_client_keeps_the_connection(self):
        player = await self.channel.connect(cls=Player)
        self.assertIs(type(player), Player)
        self.assertIs(player.channel, self.channel)
        self.assertEqual(player.calls, [("connect", 42, "token")])
        del player
        gc.collect()

        player = self.guild.voice_connection(Player)
        assert player is not None
        self.assertEqual(player.queue, ["song"])
        self.assertIs(self.guild.voice_connection(), player)
        self.assertEqual(self.client.voice_connections, [player])
        with self.assertRaisesRegex(TypeError, "is a Player, not a .*VoiceConnection"):
            self.guild.voice_connection(rcrd.VoiceConnection)

        message = {
            "id": "7",
            "channel_id": "9",
            "guild_id": "30",
            "timestamp": "2020-01-01T00:00:00Z",
            "author": {"id": "9", "username": "u", "discriminator": "0"},
        }
        received = rcrd.Message.from_dict(message, self.client.http)
        ctx = rcrd.Context(None, message=received, client=self.client)
        self.assertIs(ctx.voice_connection(Player), player)
        del message["guild_id"]
        direct = rcrd.Message.from_dict(message, self.client.http)
        self.assertIsNone(direct.voice_connection())

        await player.leave()
        self.assertEqual(player.calls[-1], ("disconnect",))
        self.assertIsNone(self.guild.voice_connection())
        self.assertEqual(self.client.voice_connections, [])
        await until(lambda: self.discord.voice_updates == ["42", None])

        # Nothing keeps it after leaving.
        reference = weakref.ref(player)
        del player
        await until(lambda: gc.collect() is not None and reference() is None)

    async def test_updates_are_received_in_order(self):
        player = await self.channel.connect(cls=Player)
        self.discord.send_state("43")
        self.discord.send_state("43")  # Nothing changed, for example after muting.
        self.discord.send_server("new")
        await until(lambda: len(player.calls) == 3)
        self.assertEqual(
            player.calls[1:], [("update", 43, "token"), ("update", 43, "new")]
        )

        # Somebody disconnects the client.
        self.discord.send_state(None)
        await until(lambda: player.calls[-1] == ("disconnect",))
        self.assertIsNone(self.guild.voice_connection())
        # An old connection cannot disconnect the one that replaced it.
        other = await self.channel.connect(cls=Player)
        await player.leave()
        self.assertIs(self.guild.voice_connection(), other)

    async def test_changes_while_connecting_are_not_lost(self):
        discord = self.discord

        class Slow(Player):
            async def connect(self, info):
                await super().connect(info)
                discord.send_server("newer")
                await asyncio.sleep(0.1)

        player = await self.channel.connect(cls=Slow)
        await until(lambda: len(player.calls) == 2)
        self.assertEqual(player.calls[1], ("update", 42, "newer"))

    async def test_joining_again_replaces_the_connection(self):
        first = await self.channel.connect(cls=Player)
        second = await self.guild.voice_channel(43).connect(cls=Player)
        self.assertEqual(first.calls[-1], ("disconnect",))
        self.assertIsInstance(second.channel, rcrd.VoiceChannelRef)
        self.assertEqual(self.client.voice_connections, [second])
        self.assertEqual(self.discord.voice_updates, ["42", "43"])

    async def test_failing_to_connect_leaves_the_channel(self):
        class Broken(Player):
            async def connect(self, info):
                raise LookupError("no node")

        with self.assertRaisesRegex(LookupError, "no node"):
            await self.channel.connect(cls=Broken)
        await until(lambda: self.discord.voice_updates == ["42", None])
        self.assertIsNone(self.guild.voice_connection())

        class Hanging(Player):
            async def connect(self, info):
                await asyncio.Event().wait()

        task = asyncio.ensure_future(self.channel.connect(cls=Hanging))
        await until(lambda: len(self.discord.voice_updates) == 3)
        await asyncio.sleep(0.05)
        self.assertIsNone(self.guild.voice_connection())
        task.cancel()
        with self.assertRaises(asyncio.CancelledError):
            await task
        await until(lambda: self.discord.voice_updates[2:] == ["42", None])

    async def test_invalid_classes_do_not_join(self):
        class Abstract(rcrd.VoiceProtocol):
            pass

        for cls in (int, Abstract):
            with self.subTest(cls=cls), self.assertRaises(TypeError):
                await self.channel.connect(cls=cls)  # ty: ignore
        self.assertEqual(self.discord.voice_updates, [])

    async def test_closing_the_client_disconnects(self):
        player = await self.channel.connect(cls=Player)
        await self.client.close()
        self.assertEqual(player.calls[-1], ("disconnect",))

    async def test_exceptions_of_disconnect_are_reported(self):
        class Broken(Player):
            async def disconnect(self):
                raise LookupError("already gone")

        player = await self.channel.connect(cls=Broken)
        errors = []
        previous, sys.unraisablehook = sys.unraisablehook, errors.append
        try:
            await player.leave()
        finally:
            sys.unraisablehook = previous
        self.assertEqual([str(e.exc_value) for e in errors], ["already gone"])
        self.assertIsNone(self.guild.voice_connection())


if __name__ == "__main__":
    unittest.main()
