import enum
import unittest
from types import SimpleNamespace
from typing import Annotated, Any, Literal

import rcrd
from rcrd import commands
from rcrd.commands.prefixed import split_word


def user(user_id: int, **extra: Any) -> dict[str, Any]:
    return {
        "id": str(user_id),
        "username": f"user{user_id}",
        "discriminator": "0",
        "global_name": None,
        "avatar": None,
        **extra,
    }


MEMBER = {"roles": [], "joined_at": "2024-01-01T00:00:00+00:00", "flags": 0}


def message(content: str, **extra: Any) -> rcrd.Message:
    return rcrd.Message.from_dict(
        {
            "id": "10",
            "channel_id": "20",
            "guild_id": "3",
            "type": 0,
            "author": user(5),
            "member": MEMBER,
            "content": content,
            "timestamp": "2020-01-01T00:00:00Z",
            "edited_timestamp": None,
            "tts": False,
            "mention_everyone": False,
            "mentions": [],
            "mention_roles": [],
            "attachments": [],
            "embeds": [],
            "pinned": False,
            **extra,
        }
    )


class Color(enum.Enum):
    RED = "r"
    BLUE = "b"


class Scaled(commands.Converter[int]):
    def __init__(self, factor: int = 10) -> None:
        self.factor = factor

    async def convert(self, ctx: rcrd.Context, text: str) -> int:
        if text == "none":
            raise commands.UsageError("Nothing to scale.")
        return int(text) * self.factor + (ctx.guild_id or 0)


async def reverse(text: str) -> str:
    return text[::-1]


type Reversed = Annotated[str, reverse]


class FakeHttp:
    async def fetch_member(self, guild_id, user_id):
        return rcrd.Member.from_dict(
            {**MEMBER, "user": user(user_id), "guild_id": str(guild_id)}
        )

    async def fetch_channel(self, channel_id):
        guild_id = "4" if channel_id == 100000000000000000 else "3"
        kind = 2 if channel_id == 100000000000000002 else 0
        return rcrd.Channel.from_dict(
            {"id": str(channel_id), "type": kind, "guild_id": guild_id, "nsfw": False}
        )


class PrefixTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.client = rcrd.Client(intents=0, prefix="!")
        gateway: Any = SimpleNamespace(http=FakeHttp(), cache=rcrd.BaseCache())
        self.client._gateway = gateway
        self.calls: list[Any] = []
        self.responses: list[str] = []
        original = commands.Context.respond

        async def respond(context, content="", **options):
            self.responses.append(content)

        setattr(commands.Context, "respond", respond)
        self.addCleanup(setattr, commands.Context, "respond", original)

        @self.client.event
        async def on_error(event, error):
            self.calls.append((event, repr(error)))

    async def send(self, content: str, **extra: Any) -> None:
        self.client.dispatch("MESSAGE_CREATE", message(content, **extra))
        for task in list(self.client._tasks):
            await task

    def test_split_word(self):
        self.assertEqual(split_word(' "a b" c  d'), ("a b", "c  d"))
        self.assertEqual(split_word('it"s fine'), ('it"s', "fine"))
        self.assertEqual(split_word('"open end'), ('"open', "end"))
        self.assertEqual(split_word("  "), ("", ""))

    async def test_values(self):

        @self.client.commands.error
        async def on_command_error(ctx, error):
            self.responses.append(str(error))

        @self.client.prefix_command(aliases=["a"])
        async def add(
            ctx,
            count: int,
            color: Color,
            mode: Literal["soft", "hard"],
            loud: bool = False,
            *,
            text: str = "none",
        ):
            self.calls.append((count, color, mode, loud, text))

        await self.send('!add 3 Red hard yes some "quoted" text')
        await self.send('!A 3 b SOFT no "only quoted"')
        await self.send("! add 3 b soft")
        self.assertEqual(
            self.calls,
            [
                (3, Color.RED, "hard", True, 'some "quoted" text'),
                (3, Color.BLUE, "soft", False, "only quoted"),
                (3, Color.BLUE, "soft", False, "none"),
            ],
        )
        self.assertEqual(add.usage, "add <count> <color> <mode> [loud] [text]")
        await self.send("!add")
        await self.send("!add x")
        await self.send("!add nan")
        await self.send("!add 1 green")
        await self.send("!add 1 red soft maybe")
        self.assertEqual(
            self.responses,
            [
                "`count` is missing. Usage: `add <count> <color> <mode> [loud] [text]`",
                "`count` must be a whole number.",
                "`count` must be a whole number.",
                "`color` must be one of `RED`, `BLUE`.",
                "`loud` must be `yes` or `no`.",
            ],
        )
        self.assertEqual(len(self.calls), 3)

    async def test_objects(self):

        @self.client.commands.error
        async def on_command_error(ctx, error):
            self.responses.append(str(error))

        @self.client.prefix_command()
        async def info(
            ctx,
            member: rcrd.Member,
            target: rcrd.User,
            place: rcrd.TextChannel,
            file: rcrd.Attachment | None,
        ):
            self.calls.append(
                (type(member), member.user and member.user.id, type(target), place.id)
            )
            self.calls.append(file and file.filename)

        mentions = [user(6)]
        files = [
            {"id": "1", "filename": "a.txt", "size": 1, "url": "", "proxy_url": ""}
        ]
        await self.send(
            "!info 100000000000000005 <@6> <#100000000000000001>",
            mentions=mentions,
            attachments=files,
        )
        self.assertEqual(
            self.calls,
            [(rcrd.Member, 100000000000000005, rcrd.User, 100000000000000001), "a.txt"],
        )
        # Channels of other guilds cannot be used, and neither can ones of another type.
        await self.send("!info <@5> <@6> <#100000000000000000>", mentions=mentions)
        await self.send("!info <@5> <@6> <#100000000000000002>", mentions=mentions)
        await self.send("!info someone")
        self.assertEqual(
            self.responses,
            [
                "`place` was not found. Use a mention or an ID.",
                "`place` is not the right type of channel.",
                "`member` was not found. Use a mention or an ID.",
            ],
        )

    async def test_variadic(self):
        errors: list[Exception] = []

        @self.client.commands.error
        async def on_command_error(ctx, error):
            errors.append(error)

        @self.client.prefix_command()
        async def add(ctx, name: str, *numbers: int):
            self.calls.append((name, numbers, dict(ctx.arguments)))

        @self.client.prefix_command()
        async def words(ctx, *items: str, file: rcrd.Attachment | None = None):
            self.calls.append((items, file and file.filename))

        @self.client.prefix_command()
        async def upload(ctx, *files: rcrd.Attachment, text: str = "none"):
            self.calls.append(([file.filename for file in files], text))

        files = [
            {"id": "1", "filename": name, "size": 1, "url": "", "proxy_url": ""}
            for name in ("a", "b")
        ]
        await self.send('!add "x y" 1 2  3 ')
        await self.send("!add x")
        await self.send('!words a "b c" d', attachments=files)
        await self.send("!words")
        await self.send("!upload some text", attachments=files)
        await self.send("!upload")
        self.assertEqual(
            self.calls,
            [
                ("x y", (1, 2, 3), {"name": "x y", "numbers": (1, 2, 3)}),
                ("x", (), {"name": "x", "numbers": ()}),
                (("a", "b c", "d"), "a"),
                ((), None),
                (["a", "b"], "some text"),
                ([], "none"),
            ],
        )
        self.assertEqual(add.usage, "add <name> [numbers...]")
        self.assertEqual(errors, [])
        await self.send("!add x 1 two 3")
        await self.send("!add")
        self.assertEqual(
            [type(error) for error in errors],
            [commands.InvalidValue, commands.MissingValue],
        )

    async def test_rest(self):

        @self.client.prefix_command()
        async def pick(ctx, first: int, *, mode: Literal["dark red", "blue"]):
            self.calls.append((first, mode))

        @self.client.duet()
        async def flip(ctx, *, text: Reversed):
            self.calls.append(text)

        @self.client.prefix_command()
        async def word(ctx, text: Reversed):
            self.calls.append(text)

        await self.send("!pick 1 Dark Red")
        await self.send("!flip abc def")
        await self.send("!word abc def")
        self.assertEqual(self.calls, [(1, "dark red"), "fed cba", "cba"])

        async def two(ctx, *, a: str, b: str): ...
        async def both(ctx, *a: str, b: str): ...
        async def files(ctx, *a: rcrd.Attachment, b: rcrd.Attachment): ...
        async def keywords(ctx, **a: str): ...

        for callback in (two, both, files, keywords):
            with self.subTest(callback=callback.__name__):
                with self.assertRaises(TypeError):
                    commands.PrefixCommand(callback)
                with self.assertRaises(TypeError):
                    commands.Duet(callback)

        async def variadic(ctx, *a: str): ...

        with self.assertRaisesRegex(TypeError, "prefix commands"):
            commands.Duet(variadic)
        # Slash commands do not read a message, so the parameters do not matter.
        commands.Command(two)

    async def test_converters(self):
        errors: list[Any] = []

        @self.client.commands.error
        async def on_command_error(ctx, error):
            errors.append(error)

        @self.client.prefix_command()
        async def scale(
            ctx,
            a: Annotated[int, Scaled],
            b: Annotated[int, Scaled(2), commands.Option(max_length=3)] | None,
            *more: Annotated[int, Scaled(1)],
        ):
            self.calls.append((a, b, more))

        await self.send("!scale 1 2 3 4")
        await self.send("!scale 1")
        self.assertEqual(self.calls, [(13, 7, (6, 7)), (13, None, ())])
        await self.send("!scale x")
        await self.send("!scale none")
        await self.send("!scale 1 2000")
        self.assertEqual(
            [(type(error), str(error)) for error in errors],
            [
                (commands.InvalidValue, "`a` is not valid."),
                (commands.UsageError, "Nothing to scale."),
                (commands.InvalidValue, "`b` must have at most 3 characters."),
            ],
        )
        self.assertEqual((errors[0].option.name, errors[0].text), ("a", "x"))
        self.assertIsInstance(errors[0].__cause__, ValueError)

    async def test_ignored_messages(self):

        @self.client.prefix_command()
        async def ping(ctx):
            self.calls.append("ping")

        @self.client.command()
        async def slash(interaction):
            self.calls.append("slash")

        await self.send("ping")
        await self.send("!!!")
        await self.send("!")
        await self.send("!ping", author=user(5, bot=True))
        await self.send("!ping", webhook_id="9")
        self.assertEqual((self.calls, self.responses), ([], []))

    async def test_prefixes(self):

        @self.client.prefix_command()
        async def ping(ctx):
            self.calls.append(ctx.message.content)

        async def prefix(message):
            return ["?", "??"] if message.guild_id == 3 else None

        self.client.prefix = prefix
        await self.send("??ping")
        await self.send("?ping")
        await self.send("!ping")
        await self.send("?ping", guild_id="4")
        self.assertEqual(self.calls, ["??ping", "?ping"])

    async def test_duet(self):
        group = self.client.create_group("fun")

        @group.duet(aliases=["hi"])
        async def greet(ctx: rcrd.Context, name: str, times: int = 1):
            """Greets someone."""
            self.calls.append((ctx.interaction is None, name, times, ctx.guild_id))

        data = group.to_dict()["options"][0]
        self.assertEqual((data["name"], len(data["options"])), ("greet", 2))
        self.assertEqual(greet.usage, "fun greet <name> [times]")
        await self.send("!fun greet Bob 2")
        await self.send('!fun hi "Bob B"')
        await self.send("!greet Bob")
        await self.send("!fun")
        used = {
            "name": "fun",
            "type": 1,
            "options": [
                {
                    "name": "greet",
                    "type": 1,
                    "options": [{"name": "name", "type": 3, "value": "Bob"}],
                }
            ],
        }
        self.client.dispatch(
            "INTERACTION_CREATE",
            rcrd.Interaction.from_dict(
                {
                    "id": "1",
                    "application_id": "2",
                    "type": 2,
                    "token": "t",
                    "version": 1,
                    "guild_id": "3",
                    "data": used,
                }
            ),
        )
        for task in list(self.client._tasks):
            await task
        errors = [call for call in self.calls if call[0] == "prefix"]
        self.assertEqual(
            [call for call in self.calls if call not in errors],
            [(True, "Bob", 2, 3), (True, "Bob B", 1, 3), (False, "Bob", 1, 3)],
        )
        self.assertEqual(
            [error.startswith("UnknownCommand") for _, error in errors], [True, True]
        )

    async def test_group_aliases(self):
        used = []
        config = self.client.create_group("config", aliases=["cfg"])
        roles = config.group("roles", aliases=["r"])

        @roles.duet(name="list")
        async def show(ctx):
            used.append(ctx.command.qualified_name)

        self.assertEqual((config.aliases, roles.aliases), (("cfg",), ("r",)))
        self.assertNotIn("aliases", config.to_dict())
        for text in "!config roles list", "!cfg r list", "!cfg roles list":
            await self.send(text)
        self.assertEqual(used, ["config roles list"] * 3)

        # A name comes before the alias of another group.
        other = self.client.create_group("cfg")

        @other.duet(name="list")
        async def show_other(ctx):
            used.append(ctx.command.qualified_name)

        await self.send("!cfg list")
        self.assertEqual(used[3:], ["cfg list"])

        class Settings(commands.Group, name="settings", aliases=["set"]):
            """Settings."""

        self.assertEqual(Settings().aliases, ("set",))
        with self.assertRaises(TypeError):
            self.client.create_group("text", aliases="abc")

    async def test_duet_restrictions(self):
        granted = rcrd.Permissions(0)

        class FakeMember:
            async def fetch_permissions(self):
                return granted

        original = commands.Context.member
        setattr(commands.Context, "member", property(lambda context: FakeMember()))
        self.addCleanup(setattr, commands.Context, "member", original)

        group = self.client.create_group(
            "mod", default_member_permissions=rcrd.Permissions.KICK_MEMBERS
        )

        @group.duet()
        async def kick(ctx):
            self.calls.append("kick")

        @self.client.duet(default_member_permissions=0)
        async def admin(ctx):
            self.calls.append("admin")

        @self.client.duet(contexts=[rcrd.InteractionContextType.BOT_DM])
        async def private(ctx):
            self.calls.append("private")

        @self.client.duet(nsfw=True)
        async def adult(ctx):
            self.calls.append("adult")

        @self.client.duet(guilds=[4])
        async def local(ctx):
            self.calls.append("local")

        denied = "You do not have permission to use this command."
        for content in ("!mod kick", "!admin", "!private", "!adult", "!local"):
            await self.send(content)
        self.assertEqual(self.responses, [])
        self.assertEqual(
            [error for _, error in self.calls],
            [
                f"MissingPermissions({denied!r})",
                f"MissingPermissions({denied!r})",
                "WrongContext('This command cannot be used here.')",
                "WrongContext('This command can only be used in age-restricted channels.')",
                # The command is only available in another guild.
                "UnknownCommand(\"there is no command called 'local'\")",
            ],
        )
        self.calls.clear()
        granted = rcrd.Permissions.KICK_MEMBERS
        await self.send("!mod kick")
        await self.send("!admin")
        self.assertEqual(len(self.calls), 2)
        self.assertEqual(self.calls.pop()[0], "prefix:admin")
        granted = rcrd.Permissions.ADMINISTRATOR
        await self.send("!mod kick")
        await self.send("!admin")
        await self.send("!local", guild_id="4")
        self.assertEqual(self.calls, ["kick", "kick", "admin", "local"])

    async def test_errors(self):

        @self.client.duet()
        async def fail(ctx, number: int = 0):
            raise RuntimeError("failed")

        await self.send("!fail")
        self.assertEqual(self.calls, [("prefix:fail", "RuntimeError('failed')")])

        @fail.error
        async def on_fail(ctx, error):
            self.calls.append(type(error))

        await self.send("!fail")
        await self.send("!fail x")
        self.assertEqual(self.calls[1:], [RuntimeError, commands.InvalidValue])

    async def test_specific_errors(self):
        errors: list[Any] = []

        @self.client.commands.error
        async def on_command_error(ctx, error):
            errors.append((ctx, error))

        await self.send("!nothing")
        self.assertEqual(errors, [])
        group = self.client.create_group("fun")

        @group.prefix_command()
        async def add(ctx, count: int): ...

        @self.client.command()
        async def slash(interaction): ...

        for content in (
            "!Nope x",
            "!slash",
            "!fun",
            "!fun nope x",
            "!fun add",
            "!fun add x",
        ):
            await self.send(content)
        unknown = [error for _, error in errors[:4]]
        self.assertEqual(
            [(type(e), e.name, e.group) for e in unknown],
            [
                (commands.UnknownCommand, "nope", None),
                (commands.UnknownCommand, "slash", None),
                (commands.UnknownCommand, "fun", group),
                (commands.UnknownCommand, "fun nope", group),
            ],
        )
        self.assertIn("is a group", str(unknown[2]))
        with self.assertRaises(RuntimeError):
            errors[0][0].command
        self.assertIn("command=None", repr(errors[0][0]))
        missing, invalid = errors[4][1], errors[5][1]
        self.assertIsInstance(missing, commands.MissingValue)
        self.assertIs(missing.option, add.parameters["count"])
        self.assertIsInstance(invalid, commands.InvalidValue)
        self.assertEqual((invalid.option.name, invalid.text), ("count", "x"))
        self.assertIs(errors[5][0].command, add)

        @group.error
        async def on_group_error(ctx, error):
            self.calls.append(error.name)

        await self.send("!fun nope")
        self.assertEqual((self.calls, len(errors)), (["fun nope"], 6))

    def test_warnings(self):
        with self.assertLogs("rcrd", "WARNING") as logs:
            self.client._check_prefix()
        self.assertIn("MESSAGE_CONTENT", logs.output[0])
        self.client.intents = rcrd.Intents.MESSAGE_CONTENT
        with self.assertNoLogs("rcrd", "WARNING"):
            self.client._check_prefix()
        self.client.prefix = None
        group = self.client.create_group("group")

        @group.duet()
        async def both(ctx): ...

        with self.assertNoLogs("rcrd", "WARNING"):
            self.client._check_prefix()

        @group.prefix_command()
        async def text(ctx): ...

        with self.assertLogs("rcrd", "WARNING"):
            self.client._check_prefix()

    def test_names(self):

        async def ping(ctx): ...

        self.client.add(rcrd.prefix_command(aliases=["p"])(ping))
        with self.assertRaises(ValueError):
            self.client.add(rcrd.prefix_command("p")(ping))
        with self.assertRaises(ValueError):
            rcrd.prefix_command(aliases=["has space"])(ping)
        with self.assertRaises(TypeError):
            rcrd.prefix_command(aliases="p")(ping)


class ContextTests(unittest.IsolatedAsyncioTestCase):
    async def test_interaction(self):
        calls: list[Any] = []

        class FakeInteraction:
            async def respond(self, content, **options):
                calls.append(("respond", content, options["ephemeral"]))

            async def followup(self, content, **options):
                calls.append(("followup", content, options["ephemeral"]))

            async def defer(self, *, ephemeral):
                calls.append(("defer", ephemeral))

        async def ping(ctx): ...

        for deferred in (False, True):
            fake: Any = FakeInteraction()
            context = commands.Context(commands.Duet(ping), interaction=fake)
            if deferred:
                await context.defer(ephemeral=True)
            await context.respond("a", ephemeral=True)
            await context.respond("b")
        self.assertEqual(
            calls,
            [
                ("respond", "a", True),
                ("followup", "b", False),
                ("defer", True),
                ("followup", "a", True),
                ("followup", "b", False),
            ],
        )

    async def test_native_methods(self):

        async def ping(ctx): ...

        used = rcrd.Interaction.from_dict(
            {"id": "1", "application_id": "2", "type": 2, "token": "t", "version": 1}
        )
        options: Any = {"ephemeral": True, "allowed_mentions": {"parse": []}}
        sources: list[dict[str, Any]] = [
            {"interaction": used},
            {"message": message("!ping")},
        ]
        for source in sources:
            context = commands.Context(commands.Duet(ping), **source)
            # The objects do not have a client, which is only noticed after the conversion.
            for context._responded in (False, True):
                with self.assertRaises(rcrd.ClientException):
                    await context.respond("a", **options)


if __name__ == "__main__":
    unittest.main()
