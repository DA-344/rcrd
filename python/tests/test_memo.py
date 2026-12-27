"""The converted fields of models, which are remembered."""

import gc
import sys
import threading
import unittest
import weakref

import rcrd

USER = {
    "id": "90000000000000009",
    "username": "a_long_user_name",
    "discriminator": "0",
    "global_name": "Name",
    "avatar": "abc",
}
MESSAGE = {
    "id": "7",
    "channel_id": "42",
    "guild_id": "3",
    "timestamp": "2020-01-01T00:00:00Z",
    "author": USER,
    "member": {"roles": ["1"], "joined_at": None},
    "content": "hello",
    "mentions": [USER, USER],
    "flags": 4,
}


class MemoTests(unittest.TestCase):
    def test_values_are_converted_once(self):
        message = rcrd.Message.from_dict(MESSAGE)
        self.assertIs(message.author, message.author)
        self.assertIs(message.author.username, message.author.username)
        self.assertIs(message.content, message.content)
        self.assertIs(message.author.avatar, message.author.avatar)
        self.assertIs(message.author.mention, message.author.mention)
        member = message.member
        assert member is not None
        self.assertIs(member.username, member.username)
        self.assertIs(member.display_name, member.display_name)
        self.assertIs(member.display_avatar, member.display_avatar)

        channel = rcrd.Channel.from_dict({"id": "4", "type": 0, "name": "general"})
        self.assertIs(channel.name, channel.name)

    def test_lists_can_be_changed(self):
        message = rcrd.Message.from_dict(MESSAGE)
        mentions = message.mentions
        self.assertIs(mentions[0], message.mentions[0])
        mentions.clear()
        self.assertEqual(len(message.mentions), 2)

    def test_data_can_be_changed(self):
        entry = rcrd.Message.from_dict({**MESSAGE, "embeds": [{"title": "t"}]})
        data = entry.to_dict()
        data["embeds"][0]["title"] = "changed"
        self.assertEqual(entry.to_dict()["embeds"][0]["title"], "t")

        for name in dir(entry):
            if name.startswith("_") or callable(getattr(entry, name)):
                continue
            value = getattr(entry, name)
            if isinstance(value, dict | list):
                self.assertIsNot(value, getattr(entry, name), name)

    def test_repeated_reads_do_not_use_more_memory(self):
        message = rcrd.Message.from_dict(MESSAGE)

        def read():
            return (message.author.username, message.author, message.mentions[0])

        read()
        gc.collect()
        before = sys.getallocatedblocks()
        kept = [read() for _ in range(10_000)]
        used = sys.getallocatedblocks() - before
        # Only the tuples and the list are new. Without the memo there are 3 more objects for each.
        self.assertLess(used, 11_000)
        self.assertEqual(len({id(item) for items in kept for item in items}), 3)

    def test_values_are_released_with_the_object(self):
        class Custom(rcrd.TextChannel):
            pass

        channel = Custom.from_dict({"id": "4", "type": 0, "name": "x" * 50})
        name, reference = channel.name, weakref.ref(channel)
        count = sys.getrefcount(name)
        del channel
        self.assertIsNone(reference())
        self.assertEqual(sys.getrefcount(name), count - 1)

    def test_threads_get_the_same_object(self):
        for _ in range(50):
            message = rcrd.Message.from_dict(MESSAGE)
            barrier = threading.Barrier(4)
            found = []

            def read(message=message, barrier=barrier, found=found):
                barrier.wait()
                found.append(message.author)

            threads = [threading.Thread(target=read) for _ in range(4)]
            for thread in threads:
                thread.start()
            for thread in threads:
                thread.join()
            self.assertEqual(len({id(author) for author in found}), 1)


if __name__ == "__main__":
    unittest.main()
