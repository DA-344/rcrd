import unittest

import rcrd


class ChannelTests(unittest.IsolatedAsyncioTestCase):
    def test_numeric_tag_selects_concrete_class(self):
        types = {
            0: rcrd.TextChannel,
            1: rcrd.DMChannel,
            2: rcrd.VoiceChannel,
            3: rcrd.GroupDMChannel,
            4: rcrd.CategoryChannel,
            5: rcrd.AnnouncementChannel,
            10: rcrd.AnnouncementThread,
            11: rcrd.PublicThread,
            12: rcrd.PrivateThread,
            13: rcrd.StageChannel,
            14: rcrd.DirectoryChannel,
            15: rcrd.ForumChannel,
            16: rcrd.MediaChannel,
            255: rcrd.UnknownChannel,
        }
        for tag, cls in types.items():
            with self.subTest(tag=tag):
                payload = {"id": "42", "type": tag}
                channel = rcrd.Channel.from_dict(payload)
                self.assertIs(type(channel), cls)
                self.assertEqual(channel.to_dict()["type"], tag)
                self.assertIs(type(cls.from_dict(payload)), cls)
                self.assertIsInstance(channel, rcrd.Snowflake)

        with self.assertRaises(ValueError):
            rcrd.VoiceChannel.from_dict({"id": "42", "type": 0})

        class CustomVoice(rcrd.VoiceChannel):
            pass

        self.assertIs(type(CustomVoice.from_dict({"id": "42", "type": 2})), CustomVoice)

    def test_capabilities(self):
        text = rcrd.Channel.from_dict({"id": "42", "type": 0})
        dm = rcrd.Channel.from_dict({"id": "42", "type": 1})
        voice = rcrd.Channel.from_dict({"id": "42", "type": 2})
        category = rcrd.Channel.from_dict({"id": "42", "type": 4})
        thread = rcrd.Channel.from_dict({"id": "42", "type": 11})
        forum = rcrd.Channel.from_dict({"id": "42", "type": 15})

        self.assertIn(rcrd.Messageable, type(text).__mro__)
        self.assertIn(rcrd.Postable, type(forum).__mro__)
        self.assertIsInstance(dm, rcrd.PrivateChannel)
        self.assertIsInstance(thread, rcrd.Thread)
        self.assertIsInstance(forum, rcrd.GuildChannel)
        self.assertIsInstance(voice, rcrd.Connectable)
        self.assertIsInstance(forum, rcrd.Postable)
        self.assertNotIsInstance(text, rcrd.Connectable)
        self.assertNotIsInstance(category, rcrd.MessageSource)
        self.assertNotIsInstance(forum, rcrd.Messageable)
        self.assertFalse(hasattr(forum, "send"))
        self.assertFalse(hasattr(text, "create_post"))

    def test_models_do_not_have_a_dict(self):
        for name, cls in vars(rcrd).items():
            if isinstance(cls, type) and hasattr(cls, "from_dict"):
                with self.subTest(name=name):
                    self.assertEqual(cls.__dictoffset__, 0)

    def test_nested_channels_are_dispatched(self):
        message = rcrd.Message.from_dict(
            {
                "id": "7",
                "channel_id": "42",
                "timestamp": "2020-01-01T00:00:00Z",
                "author": {"id": "9", "username": "bot", "discriminator": "0"},
                "thread": {"id": "81", "type": 11},
            }
        )
        self.assertIsInstance(message.thread, rcrd.PublicThread)

    async def test_voice_channels_use_their_attached_client(self):
        gateway = rcrd.GatewayClient("test", 0)
        data = {"id": "42", "type": 13, "guild_id": "10"}
        with self.assertRaisesRegex(rcrd.ClientException, "no HTTP client"):
            await rcrd.StageChannel.from_dict(data).connect()

        stage = rcrd.StageChannel.from_dict(data, gateway.http)
        with self.assertRaisesRegex(rcrd.ClientException, "not ready"):
            await stage.connect(self_mute=True)

        guild = gateway.guild(10)
        self.assertIsInstance(guild, rcrd.GuildRef)
        with self.assertRaises(rcrd.GatewayException):
            guild.request_members()
        channel = guild.voice_channel(42)
        self.assertIsInstance(channel, rcrd.VoiceChannelRef)
        self.assertEqual((channel.guild_id, channel.id), (10, 42))
        with self.assertRaisesRegex(rcrd.ClientException, "not ready"):
            await channel.connect()
