import datetime
import enum
import unittest
from typing import Annotated, Any, Literal

import rcrd
from rcrd import commands
from rcrd.enums import ApplicationCommandOptionType as OptionType

USER = {
    "id": "5",
    "username": "u",
    "discriminator": "0",
    "global_name": None,
    "avatar": None,
}
MEMBER = {"roles": [], "joined_at": "2024-01-01T00:00:00+00:00", "flags": 0}
MESSAGE = {
    "id": "10",
    "channel_id": "20",
    "type": 0,
    "author": USER,
    "content": "hi",
    "timestamp": "2020-01-01T00:00:00Z",
    "edited_timestamp": None,
    "tts": False,
    "mention_everyone": False,
    "mentions": [],
    "mention_roles": [],
    "attachments": [],
    "embeds": [],
    "pinned": False,
}

type Place = rcrd.VoiceChannel | rcrd.StageChannel
type Mode = Annotated[Literal["soft", "hard"], commands.Option("The mode.")]


class Color(enum.Enum):
    RED = "r"
    BLUE = "b"


def interaction(kind: int = 2, **data: Any) -> rcrd.Interaction:
    return rcrd.Interaction.from_dict(
        {
            "id": "1",
            "application_id": "2",
            "type": kind,
            "token": "t",
            "version": 1,
            "guild_id": "3",
            "data": {"id": "9", "type": 1, **data},
        }
    )


def option(name: str, kind: OptionType, value: Any, **extra: Any) -> dict[str, Any]:
    return {"name": name, "type": int(kind), "value": value, **extra}


class SignatureTests(unittest.TestCase):
    def test_options(self):

        async def ban(
            interaction,
            reason: Annotated[str | None, commands.Option(max_length=50, name="why")],
            member: rcrd.Member,
            color: Color,
            place: Place,
            days: Annotated[
                int, commands.Option("The days.", min_value=0, max_value=7)
            ] = 1,
            mode: Mode = "soft",
        ):
            """Bans a member
            from the guild.

            More text.

            Parameters
            -----------
            member: :class:`rcrd.Member`
                The member
                to ban.
            place: Any
                The channel.

            Returns
            --------
            None
                Nothing.
            """

        data = commands.Command(ban).to_dict()
        self.assertEqual(
            (data["name"], data["description"]),
            ("ban", "Bans a member from the guild."),
        )
        self.assertEqual(
            [item["name"] for item in data["options"]],
            ["member", "color", "place", "why", "days", "mode"],
        )
        options = {item["name"]: item for item in data["options"]}
        self.assertEqual(
            options["member"],
            {
                "type": 6,
                "name": "member",
                "description": "The member to ban.",
                "required": True,
            },
        )
        self.assertEqual(
            options["color"]["choices"],
            [{"name": "RED", "value": "r"}, {"name": "BLUE", "value": "b"}],
        )
        self.assertEqual(options["place"]["channel_types"], [2, 13])
        self.assertEqual(
            options["why"],
            {
                "type": 3,
                "name": "why",
                "description": "...",
                "required": False,
                "max_length": 50,
            },
        )
        self.assertEqual(
            (options["days"]["min_value"], options["days"]["max_value"]), (0, 7)
        )
        self.assertEqual(
            [choice["value"] for choice in options["mode"]["choices"]], ["soft", "hard"]
        )
        self.assertEqual(options["mode"]["description"], "The mode.")

    def test_invalid_callbacks(self):

        def not_async(interaction): ...
        async def no_interaction(): ...
        async def no_annotation(interaction, value): ...
        async def unsupported(interaction, value: dict): ...
        async def nothing(interaction, value: None): ...
        async def wrong_limit(
            interaction, value: Annotated[str, commands.Option(min_value=1)]
        ): ...
        async def mixed(interaction, value: Literal["a", 1]): ...
        async def variadic(interaction, *values: str): ...

        for callback in (
            not_async,
            no_interaction,
            no_annotation,
            unsupported,
            nothing,
            wrong_limit,
            mixed,
            variadic,
        ):
            with self.subTest(callback=callback.__name__), self.assertRaises(TypeError):
                commands.Command(callback)

        async def valid(interaction): ...

        for name in ("Upper", "with space", "x" * 33):
            with self.subTest(name=name), self.assertRaises(ValueError):
                commands.Command(valid, name=name)

    def test_groups(self):
        admin = commands.Group(
            "admin", "Admin.", default_member_permissions=rcrd.Permissions.BAN_MEMBERS
        )
        users = admin.group("users", "Users.")

        @users.command()
        async def ban(interaction, user: rcrd.User):
            """Bans a user."""

        self.assertEqual(ban.qualified_name, "admin users ban")
        data = admin.to_dict()
        self.assertEqual(data["default_member_permissions"], "4")
        self.assertEqual(
            (data["options"][0]["type"], data["options"][0]["options"][0]["type"]),
            (2, 1),
        )
        with self.assertRaises(ValueError):
            users.group("deeper")
        with self.assertRaises(ValueError):
            users.add(ban)


class DispatchTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.tree = commands.CommandTree()
        self.calls: list[Any] = []

    async def test_converts_values(self):

        @self.tree.command()
        async def info(
            interaction,
            member: rcrd.Member,
            user: rcrd.User,
            color: Color,
            count: int = 4,
            note: str | None = None,
        ):
            self.calls.append((member, user, color, count, note))

        resolved = {"users": {"5": USER}, "members": {"5": MEMBER}}
        options = [
            option("member", OptionType.USER, "5"),
            option("user", OptionType.USER, "5"),
            option("color", OptionType.STRING, "b"),
        ]
        self.assertTrue(
            await self.tree.dispatch(
                interaction(name="info", options=options, resolved=resolved)
            )
        )
        member, user, color, count, note = self.calls[0]
        self.assertIsInstance(member, rcrd.Member)
        self.assertEqual((member.user.id, member.guild_id), (5, 3))
        self.assertIsInstance(user, rcrd.User)
        self.assertIsInstance(member, rcrd.Snowflake)
        self.assertIsInstance(member, rcrd.Messageable)

        def describe(target: rcrd.User | rcrd.Member) -> tuple[int, str, str, bool]:
            return (
                target.id,
                target.username,
                target.display_avatar.url,
                target.bot,
            )

        self.assertEqual(describe(member), describe(user))
        self.assertEqual((color, count, note), (Color.BLUE, 4, None))

    async def test_converters(self):
        calls: list[Any] = []

        class Prefixed(commands.Converter[str]):
            async def convert(self, ctx: rcrd.Context, text: str) -> str:
                return f"{ctx.guild_id}:{text}"

        async def plan(
            interaction,
            day: Annotated[datetime.date, datetime.date.fromisoformat],
            tag: Annotated[str, commands.Option("A tag."), Prefixed] = "default",
        ):
            calls.append((day, tag))

        command = commands.Command(plan)
        self.assertEqual(
            [(o["type"], o["description"]) for o in command.to_dict()["options"]],
            [(3, "..."), (3, "A tag.")],
        )
        day = option("day", OptionType.STRING, "2026-01-02")
        tag = option("tag", OptionType.STRING, "x")
        await command.invoke(interaction(name="plan", options=[day, tag]))
        await command.invoke(interaction(name="plan", options=[day]))
        date = datetime.date(2026, 1, 2)
        self.assertEqual(calls, [(date, "3:x"), (date, "default")])
        with self.assertRaises(commands.InvalidValue):
            wrong = option("day", OptionType.STRING, "soon")
            await command.invoke(interaction(name="plan", options=[wrong]))

    async def test_member_is_required(self):

        @self.tree.command()
        async def kick(interaction, member: rcrd.Member): ...

        @kick.error
        async def on_error(interaction, error):
            self.calls.append(error)

        await self.tree.dispatch(
            interaction(
                name="kick",
                options=[option("member", OptionType.USER, "5")],
                resolved={"users": {"5": USER}},
            )
        )
        self.assertIsInstance(self.calls[0], TypeError)

    async def test_subcommands_and_errors(self):
        group = self.tree.group("admin")

        @group.command()
        async def fail(interaction):
            raise RuntimeError("failed")

        used = interaction(
            name="admin", options=[{"name": "fail", "type": 1, "options": []}]
        )
        self.assertEqual(used.command_path, ["admin", "fail"])
        with self.assertRaises(RuntimeError):
            await self.tree.dispatch(used)

        @self.tree.error
        async def tree_error(interaction, error):
            self.calls.append("tree")

        await self.tree.dispatch(used)

        @group.error
        async def group_error(interaction, error):
            self.calls.append("group")

        await self.tree.dispatch(used)
        self.assertEqual(self.calls, ["tree", "group"])
        self.assertIs(self.tree.get("admin fail"), fail)

    async def test_autocomplete(self):

        @self.tree.command()
        async def roll(interaction, sides: int, label: str = ""): ...

        @roll.autocomplete("sides")
        async def sides(interaction, current):
            return [
                commands.Choice("Six", 6),
                *(value for value in range(100) if str(value).startswith(current)),
            ]

        self.assertTrue(roll.to_dict()["options"][0]["autocomplete"])
        typed = interaction(
            4,
            name="roll",
            options=[option("sides", OptionType.INTEGER, "2", focused=True)],
        )
        self.assertEqual(
            [choice.value for choice in await roll.suggest(typed)],
            [6, 2, *range(20, 30)],
        )
        with self.assertRaises(ValueError):
            roll.autocomplete("missing")

    async def test_context_menus(self):

        @self.tree.context_menu("Show ID")
        async def show(interaction, message: rcrd.Message):
            self.calls.append(message.id)

        @self.tree.context_menu("Info")
        async def info(interaction, user: rcrd.User):
            self.calls.append(type(user))

        self.assertEqual(
            (show.type, info.type),
            (rcrd.ApplicationCommandType.MESSAGE, rcrd.ApplicationCommandType.USER),
        )
        await self.tree.dispatch(
            interaction(
                name="Show ID",
                type=3,
                target_id="10",
                resolved={"messages": {"10": MESSAGE}},
            )
        )
        resolved = {"users": {"5": USER}, "members": {"5": MEMBER}}
        await self.tree.dispatch(
            interaction(name="Info", type=2, target_id="5", resolved=resolved)
        )
        self.assertEqual(self.calls, [10, rcrd.User])

    async def test_guild_commands(self):

        async def ping(interaction):
            self.calls.append("guild")

        async def ping_globally(interaction):
            self.calls.append("global")

        self.tree.add(commands.Command(ping, guilds=["3"]))
        self.tree.command("ping")(ping_globally)
        with self.assertRaises(ValueError):
            self.tree.add(commands.Command(ping, guilds=[3, 4]))
        await self.tree.dispatch(interaction(name="ping", guild_id="3"))
        await self.tree.dispatch(interaction(name="ping"))
        self.assertEqual(self.calls, ["guild", "global"])
        with self.assertRaises(commands.UnknownCommand) as raised:
            await self.tree.dispatch(interaction(name="unknown"))
        self.assertEqual(
            (raised.exception.name, raised.exception.group), ("unknown", None)
        )
        with self.assertRaises(commands.UnsyncedCommand):
            await self.tree.dispatch(interaction(name="ping", guild_id="9"))

    async def test_unsynced(self):

        @self.tree.command()
        async def roll(
            interaction,
            sides: Annotated[int, commands.Option(min_value=2)],
            color: Color = Color.RED,
            factor: float = 1,
            label: Annotated[str, commands.Option(max_length=3)] = "",
        ):
            self.calls.append((sides, color, factor, label))

        sides = option("sides", OptionType.INTEGER, 6)
        for options in (
            [],
            [option("sides", OptionType.STRING, "6")],
            [option("sides", OptionType.INTEGER, 1)],
            [sides, option("old", OptionType.STRING, "x")],
            [sides, option("color", OptionType.STRING, "gone")],
            [sides, option("label", OptionType.STRING, "long")],
        ):
            with self.subTest(options), self.assertRaises(commands.UnsyncedCommand):
                await self.tree.dispatch(interaction(name="roll", options=options))
        self.assertEqual(self.calls, [])
        valid = [
            sides,
            option("color", OptionType.STRING, "b"),
            option("factor", OptionType.INTEGER, 2),
            option("label", OptionType.STRING, "abc"),
        ]
        await self.tree.dispatch(interaction(name="roll", options=valid))
        self.assertEqual(self.calls, [(6, Color.BLUE, 2, "abc")])
        with self.assertRaises(commands.UnsyncedCommand):
            await self.tree.dispatch(
                interaction(4, name="roll", options=[{**sides, "focused": True}])
            )

        group = self.tree.group("admin")

        @group.command()
        async def kick(interaction): ...

        @group.error
        async def on_error(target, error):
            self.calls.append((type(target), type(error), error.command))

        self.calls.clear()
        old = [{"name": "old", "type": 1, "options": []}]
        self.assertFalse(
            await self.tree.dispatch(interaction(name="admin", options=old))
        )
        expected = (rcrd.Interaction, commands.UnsyncedCommand, group)
        self.assertEqual(self.calls, [expected])
        # The command was a group before.
        with self.assertRaises(commands.UnsyncedCommand) as raised:
            await self.tree.dispatch(interaction(name="roll", options=old))
        self.assertIs(raised.exception.command, roll)

    async def test_sync(self):

        class FakeHttp:
            def __init__(self):
                self.calls = []

            async def sync_commands(self, payload, *, guild_id=None):
                self.calls.append((guild_id, [command["name"] for command in payload]))
                return []

        async def ping(interaction): ...

        self.tree.command()(ping)
        self.tree.command("local", guilds=[3])(ping)
        http: Any = FakeHttp()
        await self.tree.sync(http)
        await self.tree.sync(http, guild=3)
        self.assertEqual(http.calls, [(None, ["ping"]), (3, ["local"]), (3, ["local"])])
        self.tree.group("empty")
        with self.assertRaises(ValueError):
            await self.tree.sync(http)
        self.assertEqual(len(http.calls), 3)

    async def test_client(self):
        client = rcrd.Client(intents=0)

        @client.command()
        async def ping(interaction):
            raise RuntimeError("failed")

        @client.event
        async def on_error(event, error):
            self.calls.append((event, str(error)))

        client.dispatch("INTERACTION_CREATE", interaction(name="ping"))
        for task in list(client._tasks):
            await task
        self.assertEqual(self.calls, [("command:ping", "failed")])


if __name__ == "__main__":
    unittest.main()
