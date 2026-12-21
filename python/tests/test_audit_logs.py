import asyncio
import json
import unittest
from typing import Any

import rcrd

GUILD: dict[str, Any] = {
    "id": "1",
    "name": "g",
    "owner_id": "2",
    "afk_timeout": 300,
    "verification_level": 0,
    "default_message_notifications": 0,
    "explicit_content_filter": 0,
    "roles": [],
    "emojis": [],
    "features": [],
    "mfa_level": 0,
    "system_channel_flags": 0,
    "premium_tier": 0,
    "preferred_locale": "en-US",
    "nsfw_level": 0,
    "premium_progress_bar_enabled": False,
}
MEMBER: dict[str, Any] = {
    "guild_id": "1",
    "user": {"id": "2", "username": "u", "discriminator": "0"},
    "roles": [],
    "joined_at": "2020-01-01T00:00:00Z",
    "deaf": False,
    "mute": False,
    "flags": 0,
}


def entry(action: rcrd.AuditLogAction, *changes: dict[str, Any]) -> rcrd.AuditLogEntry:
    data = {
        "id": "1",
        "guild_id": "1",
        "user_id": "2",
        "target_id": "3",
        "action_type": int(action),
        "changes": list(changes),
    }
    return rcrd.AuditLogEntry.from_dict(data)


class AuditLogTests(unittest.TestCase):
    def test_attributes_depend_on_the_action(self):
        role = entry(
            rcrd.AuditLogAction.ROLE_UPDATE,
            {"key": "permissions", "old_value": "0", "new_value": "8"},
            {"key": "icon_hash", "new_value": "a"},
        )
        self.assertEqual(role.target_type, rcrd.AuditLogTargetType.ROLE)
        self.assertEqual(role.before.permissions, rcrd.Permissions(0))
        self.assertIsInstance(role.after.permissions, rcrd.Permissions)
        self.assertEqual(role.after.permissions, rcrd.Permissions.ADMINISTRATOR)
        self.assertIsNone(role.before.icon)
        self.assertIn("/role-icons/3/a", role.after.icon.url)

        kind = {"key": "type", "new_value": 2}
        channel = entry(rcrd.AuditLogAction.CHANNEL_CREATE, kind)
        self.assertIs(channel.after.kind, rcrd.ChannelType.GUILD_VOICE)
        webhook = entry(rcrd.AuditLogAction.WEBHOOK_CREATE, kind)
        self.assertIs(webhook.after.kind, rcrd.WebhookType.CHANNEL_FOLLOWER)

    def test_namespace(self):
        after = entry(
            rcrd.AuditLogAction.GUILD_UPDATE,
            {"key": "name", "old_value": "a", "new_value": "b"},
            {"key": "added_later", "new_value": {"a": 1}},
        ).after
        self.assertEqual(dict(after), {"name": "b", "added_later": {"a": 1}})
        self.assertEqual(after.to_dict(), dict(after))
        self.assertEqual(len(after), 2)
        self.assertTrue("name" in after and "icon" not in after)
        self.assertIn("name", dir(after))
        self.assertEqual(getattr(after, "icon", "unchanged"), "unchanged")
        with self.assertRaises(AttributeError):
            _ = after.icon
        self.assertIn("name='b'", repr(after))

    def test_roles_of_a_member(self):
        member = entry(
            rcrd.AuditLogAction.MEMBER_ROLE_UPDATE,
            {"key": "$add", "new_value": [{"id": "5", "name": "a"}]},
        )
        self.assertIsInstance(member.after.roles[0], rcrd.PartialRole)
        self.assertEqual([role.id for role in member.after.roles], [5])
        self.assertEqual(member.before.roles, [])


class SyncCache(rcrd.BaseCache):
    def guild(self, guild_id: rcrd.SnowflakeLike) -> rcrd.Guild | None:
        return rcrd.Guild.from_dict(GUILD) if guild_id == 1 else None


class AsyncCache(rcrd.BaseCache):
    async def guild(self, guild_id: rcrd.SnowflakeLike) -> rcrd.Guild | None:
        await asyncio.sleep(0)
        return rcrd.Guild.from_dict(GUILD) if guild_id == 1 else None


class ParentTests(unittest.IsolatedAsyncioTestCase):
    async def test_given_guild(self):
        guild = rcrd.Guild.from_dict({**GUILD, "name": "given"})
        member = rcrd.Member.from_dict(MEMBER)
        self.assertIsNone(member.guild)
        self.assertIsNone(await member.get_guild())
        member = member.with_guild(guild)
        self.assertTrue(member.guild is not None and member.guild.name == "given")
        found = await member.get_guild()
        self.assertTrue(found is not None and found.name == "given")

        channel = rcrd.Channel.from_dict({"id": "5", "type": 0, "guild_id": "1"})
        channel = channel.with_guild(guild)
        self.assertIsInstance(channel, rcrd.TextChannel)
        self.assertTrue(channel.guild is not None and channel.guild.id == 1)

    async def test_caches(self):
        for cache, immediate in ((SyncCache(), True), (AsyncCache(), False)):
            client = rcrd.GatewayClient("token", 0, cache=cache)
            member = rcrd.Member.from_dict(MEMBER, client.http)
            self.assertEqual(member.guild is not None, immediate)
            guild = await member.get_guild()
            self.assertTrue(guild is not None and guild.name == "g")
            other = rcrd.Member.from_dict({**MEMBER, "guild_id": "9"}, client.http)
            self.assertIsNone(await other.get_guild())


class ActionTests(unittest.TestCase):
    def test_automod_actions(self):
        action = rcrd.AutoModerationAction.timeout(60)
        self.assertEqual(action.kind, rcrd.AutoModerationActionType.TIMEOUT)
        self.assertEqual(action.metadata.duration_seconds, 60)
        data = json.loads(
            json.dumps(rcrd.AutoModerationAction.block_message("no").to_dict())
        )
        self.assertEqual(data, {"type": 1, "metadata": {"custom_message": "no"}})


if __name__ == "__main__":
    unittest.main()
