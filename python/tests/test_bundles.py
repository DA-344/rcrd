import os
import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import rcrd
from rcrd import commands

USER = {
    "id": "5",
    "username": "user",
    "discriminator": "0",
    "global_name": None,
    "avatar": None,
}


def interaction(*path: str, **values: str) -> rcrd.Interaction:
    options = [{"name": k, "type": 3, "value": v} for k, v in values.items()]
    for depth, name in enumerate(reversed(path[1:])):
        options = [{"name": name, "type": 2 if depth else 1, "options": options}]
    return rcrd.Interaction.from_dict(
        {
            "id": "1",
            "application_id": "2",
            "type": 2,
            "token": "token",
            "version": 1,
            "user": USER,
            "data": {"id": "9", "name": path[0], "type": 1, "options": options},
        }
    )


def message(content: str) -> rcrd.Message:
    return rcrd.Message.from_dict(
        {
            "id": "10",
            "channel_id": "20",
            "type": 0,
            "author": USER,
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
        }
    )


class Base(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.client = rcrd.Client(intents=0, prefix="!")
        self.calls: list[Any] = []
        self.responses: list[str] = []
        original = commands.Context.respond

        async def respond(context, content="", **options):
            self.responses.append(content)

        setattr(commands.Context, "respond", respond)
        self.addCleanup(setattr, commands.Context, "respond", original)

        @self.client.event
        async def on_error(event, error):
            self.calls.append(repr(error))

    async def send(self, content: str) -> None:
        self.client.dispatch("MESSAGE_CREATE", message(content))
        for task in list(self.client._tasks):
            await task

    async def use(self, *path: str, **values: str) -> None:
        await self.client.commands.dispatch(interaction(*path, **values))


class PathTests(Base):
    async def test_paths(self):
        mod = self.client.create_group("mod")
        users = mod.group("users")

        @users.command()
        async def ban(interaction: rcrd.Interaction) -> None: ...

        @users.prefix_command(aliases=["w"])
        async def warn(ctx: rcrd.Context, reason: str) -> None:
            self.calls.append((ctx.command.parts, reason))

        self.assertIs(ban.parent, users)
        self.assertEqual(ban.parents, (users, mod))
        self.assertEqual(warn.parents, (users, mod))
        self.assertIs(ban.root, mod)
        self.assertIs(mod.root, mod)
        self.assertEqual(mod.parents, ())
        self.assertEqual(ban.parts, ("mod", "users", "ban"))
        self.assertEqual(warn.usage, "mod users warn <reason>")
        tree = self.client.commands
        self.assertIs(tree / "mod" / "users" / "ban", ban)
        self.assertIs(tree / "mod users warn", warn)
        self.assertEqual(list(tree.walk()), [mod, users, ban, warn])
        for start, name in ((tree, "nope"), (mod, "nope"), (ban, "nope"), (tree, "")):
            with self.assertRaises(KeyError):
                start / name
        await self.send("!mod users w too loud")
        self.assertEqual(self.calls, [(("mod", "users", "warn"), "too loud")])

    async def test_sync(self):
        mixed = self.client.create_group("mixed")
        only_prefix = self.client.create_group("text")
        nested = mixed.group("nested")

        @mixed.command()
        async def slash(interaction: rcrd.Interaction) -> None: ...

        @only_prefix.prefix_command()
        async def one(ctx: rcrd.Context) -> None: ...

        @nested.prefix_command()
        async def two(ctx: rcrd.Context) -> None: ...

        payloads: list[Any] = []

        async def sync_commands(payload, guild_id=None):
            payloads.extend(payload)
            return []

        http: Any = SimpleNamespace(sync_commands=sync_commands)
        await self.client.commands.sync(http)
        self.assertEqual([p["name"] for p in payloads], ["mixed"])
        self.assertEqual([o["name"] for o in payloads[0]["options"]], ["slash"])
        self.client.create_group("empty")
        with self.assertRaises(ValueError):
            await self.client.commands.sync(http)

    async def test_prefix_settings(self):
        guild_only = self.client.create_group(
            "guild", contexts=[rcrd.InteractionContextType.GUILD]
        )

        @guild_only.prefix_command()
        async def here(ctx: rcrd.Context) -> None:
            self.calls.append("here")

        @self.client.prefix_command("ping", guilds=[1])
        async def first(ctx: rcrd.Context) -> None: ...

        @self.client.prefix_command("ping", guilds=[2])
        async def second(ctx: rcrd.Context) -> None: ...

        with self.assertRaises(ValueError):
            self.client.add(
                commands.PrefixCommand(second.callback, name="ping", guilds=[2])
            )
        tree = self.client.commands
        self.assertIsNone(tree.find_text("ping", None))
        self.assertEqual(tree.find_text("ping", 2), (second, ""))
        await self.send("!guild here")
        self.errors, self.calls = self.calls, []
        self.assertEqual(self.calls, [])
        self.assertEqual(self.responses, [])
        self.assertEqual(
            self.errors, ["WrongContext('This command cannot be used here.')"]
        )


class HookTests(Base):
    async def test_order(self):
        seen: list[str] = []
        group = self.client.create_group("group")

        def record(name: str) -> Any:
            return lambda ctx: seen.append(name) or True

        for holder, name in ((self.client, "client"), (group, "group")):
            holder.check(record(f"{name} check"))
            holder.before_invoke(record(f"{name} before"))
            holder.after_invoke(record(f"{name} after"))

        @group.duet()
        async def both(ctx: rcrd.Context, text: str) -> None:
            seen.append(f"both {text} {dict(ctx.arguments)}")

        @both.before_invoke
        async def before(ctx: rcrd.Context) -> None:
            seen.append("command before")

        expected = [
            "client check",
            "group check",
            "client before",
            "group before",
            "command before",
            "both x {'text': 'x'}",
            "group after",
            "client after",
        ]
        await self.use("group", "both", text="x")
        self.assertEqual(seen, expected)
        seen.clear()
        await self.send("!group both x")
        self.assertEqual(seen, expected)

    async def test_failures(self):
        errors: list[Any] = []
        allowed: list[Any] = [None]

        @self.client.check
        async def check(ctx: rcrd.Context) -> Any:
            return allowed[0]

        @self.client.after_invoke
        async def after(ctx: rcrd.Context) -> None:
            errors.append(ctx.error)

        @self.client.command()
        async def fail(interaction: rcrd.Interaction) -> None:
            raise ValueError("broken")

        with self.assertRaises(commands.CheckFailed):
            await self.use("fail")
        self.assertEqual(self.responses, [])
        self.assertEqual(errors, [])
        allowed[0] = True
        with self.assertRaises(ValueError):
            await self.use("fail")
        self.assertEqual([repr(e) for e in errors], ["ValueError('broken')"])

        handled: list[Any] = []

        @fail.error
        async def on_fail(interaction: rcrd.Interaction, error: Exception) -> None:
            handled.append(type(error))

        allowed[0] = False
        await self.use("fail")
        self.assertEqual(handled, [commands.CheckFailed])

    async def test_error_handlers(self):
        calls = self.calls

        class Failing(rcrd.Bundle):
            group = rcrd.Group("group")

            @group.command()
            async def plain(self, interaction: rcrd.Interaction) -> None:
                raise ValueError

            @group.duet()
            async def both(self, ctx: rcrd.Context) -> None:
                raise ValueError

            @rcrd.error_handler
            async def on_failure(self, target: Any, error: Exception) -> None:
                calls.append(("bundle", self is bundle, type(target)))

        bundle = Failing()
        self.client.add(bundle)

        def handler(name: str) -> Any:

            async def handle(target: Any, error: Exception) -> None:
                calls.append((name, type(target)))

            return handle

        async def use_all() -> list[Any]:
            calls.clear()
            await self.use("group", "plain")
            await self.use("group", "both")
            await self.send("!group both")
            return list(calls)

        types = (rcrd.Interaction, rcrd.Context, rcrd.Context)
        self.client.commands.error(handler("client"))
        self.assertEqual(await use_all(), [("bundle", True, t) for t in types])
        bundle.group.error(handler("group"))
        self.assertEqual(await use_all(), [("group", t) for t in types])
        bundle.plain.error(handler("command"))
        bundle.both.error(handler("command"))
        self.assertEqual(await use_all(), [("command", t) for t in types])

        for node in (bundle.group, bundle.plain, bundle.both):
            node._error_handler = None
        bundle._hooks.clear()
        self.assertEqual(await use_all(), [("client", t) for t in types])
        self.client.commands._error_handler = None
        self.client.add(rcrd.error_handler(handler("added")))
        self.assertEqual(await use_all(), [("added", t) for t in types])
        self.client.commands._hooks.clear()
        for name in ("plain", "both"):
            with self.assertRaises(ValueError):
                await self.use("group", name)
        calls.clear()
        await self.send("!group both")
        self.assertEqual(calls, ["ValueError()"])
        self.assertEqual(self.responses, [])


class Greeter(rcrd.Bundle, contexts=[rcrd.InteractionContextType.BOT_DM], guilds=None):
    def __init__(self, calls: list[Any], name: str = "") -> None:
        self.calls = calls
        self.name = name

    tools = rcrd.Group("tools")

    @tools.command()
    async def wave(self, interaction: rcrd.Interaction, to: str) -> None:
        """Waves.

        Parameters
        -----------
        to: str
            Who to wave at.
        """
        self.calls.append((self.name, "wave", to))

    @wave.autocomplete("to")
    async def complete(self, interaction: rcrd.Interaction, value: str) -> list[str]:
        return [self.name]

    @rcrd.duet(contexts=[rcrd.InteractionContextType.GUILD])
    async def greet(self, ctx: rcrd.Context) -> None:
        """Greets."""
        raise ValueError(self.name)

    @greet.error
    async def on_greet_error(self, ctx: rcrd.Context, error: Exception) -> None:
        self.calls.append((self.name, type(error).__name__))

    @rcrd.prefix_command()
    async def hello(self, ctx: rcrd.Context) -> None:
        """Says hello."""
        self.calls.append((self.name, "hello", ctx.command.bundle is self))

    @rcrd.component_listener("page:{number}")
    async def page(self, interaction: rcrd.Interaction, number: int) -> None:
        pass

    @rcrd.modal_listener("form")
    async def form(self, interaction: rcrd.Interaction, idea: str) -> None:
        pass

    @rcrd.event
    async def on_message(self, message: rcrd.Message) -> None:
        self.calls.append((self.name, "message"))

    @rcrd.before_invoke
    async def before(self, ctx: rcrd.Context) -> None:
        self.calls.append((self.name, "before", ctx.command.name))


class BundleTests(Base):
    async def test_bundle(self):

        @self.client.command()
        async def outside(interaction: rcrd.Interaction) -> None: ...

        bundle = Greeter(self.calls, "one")
        self.client.add(bundle)
        await self.use("tools", "wave", to="you")
        await self.use("greet")
        await self.send("!hello")
        await self.use("outside")
        self.assertEqual(
            self.calls,
            [
                ("one", "before", "wave"),
                ("one", "wave", "you"),
                ("one", "before", "greet"),
                ("one", "ValueError"),
                ("one", "message"),
                ("one", "before", "hello"),
                ("one", "hello", True),
            ],
        )
        self.assertEqual(
            await bundle.wave._autocompleters["to"](interaction("x"), ""), ["one"]
        )
        self.assertEqual(bundle.wave.parameters["to"].description, "Who to wave at.")
        self.assertIs(bundle.wave.parent, bundle.tools)
        self.assertIs(bundle.tools.commands["wave"], bundle.wave)
        self.assertEqual(
            [node.usage for node in bundle.walk()],
            ["tools", "tools wave <to>", "greet", "hello"],
        )

        self.client.remove(bundle)
        self.assertEqual(list(self.client.commands), [outside])
        self.assertEqual(self.client.commands.prefix_commands, ())
        self.assertEqual(self.client._component_listeners, [])
        self.assertEqual(self.client._modal_listeners, [])
        self.assertFalse(any(self.client._handlers.values()))

    def test_instances_are_independent(self):
        first, second = Greeter([], "a"), Greeter([], "b")
        self.assertIsNot(first.wave, second.wave)
        for bundle in (first, second):
            self.assertIs(getattr(bundle.wave.callback, "__self__"), bundle)
        self.assertIsNone(Greeter.wave.bundle)

    def test_settings(self):

        class Parent(
            rcrd.Bundle,
            default_member_permissions=rcrd.Permissions.KICK_MEMBERS,
            nsfw=True,
            guilds=[1],
        ):
            @rcrd.command()
            async def plain(self, interaction: rcrd.Interaction) -> None: ...

            @rcrd.command(default_member_permissions=0, guilds=[2])
            async def admins(self, interaction: rcrd.Interaction) -> None: ...

            @rcrd.prefix_command()
            async def text(self, ctx: rcrd.Context) -> None: ...

            @rcrd.command()
            async def gone(self, interaction: rcrd.Interaction) -> None: ...

        class Child(Parent, guilds=[3]):
            gone = None

            @rcrd.command(description="New.")
            async def plain(self, interaction: rcrd.Interaction) -> None: ...

        parent, child = Parent(), Child()
        kick = rcrd.Permissions.KICK_MEMBERS
        self.assertEqual(parent.plain.default_member_permissions, kick)
        self.assertTrue(parent.plain.nsfw)
        self.assertEqual(parent.plain.guild_ids, {1})
        # Only administrators can use this command, which the bundle must not change.
        self.assertEqual(parent.admins.default_member_permissions, 0)
        self.assertEqual(parent.admins.guild_ids, {2})
        self.assertEqual(parent.text.default_member_permissions, kick)
        self.assertEqual(child.plain.guild_ids, {3})
        self.assertEqual(child.plain.description, "New.")
        self.assertEqual(child.plain.default_member_permissions, kick)
        self.assertEqual(
            sorted(item.name for item in child), ["admins", "plain", "text"]
        )
        self.assertEqual(Parent.plain.guild_ids, frozenset())

    def test_errors(self):
        for template in (Greeter.tools, Greeter.hello, Greeter.page, Greeter.before):
            with self.assertRaises(TypeError):
                self.client.add(template)

        @self.client.prefix_command()
        async def hello(ctx: rcrd.Context) -> None: ...

        with self.assertRaises(ValueError):
            self.client.add(Greeter([]))
        self.assertEqual(list(self.client.commands), [])
        self.assertEqual(self.client._component_listeners, [])

        outside = rcrd.Group("outside")
        with self.assertRaises(TypeError):

            class Invalid(rcrd.Bundle):
                @outside.command()
                async def lost(self, interaction: rcrd.Interaction) -> None: ...


MODULE = """
import rcrd

@rcrd.command(description="{text}")
async def ping(interaction: rcrd.Interaction) -> None: ...

class Extra(rcrd.Bundle):
    @rcrd.command()
    async def pong(self, interaction: rcrd.Interaction) -> None: ...

{prefix}def load(client):
    client.add(ping, Extra())
    client.log.append("load {text}")
    {failure}

{prefix}def unload(client):
    client.log.append("unload {text}")
"""


class ModuleTests(Base):
    def setUp(self):
        super().setUp()
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name).resolve()
        self.log: list[str] = []
        setattr(self.client, "log", self.log)

    def write(self, name: str, text: str, prefix: str = "", failure: str = "") -> Path:
        path = self.folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(MODULE.format(text=text, prefix=prefix, failure=failure))
        return path

    def imported(self) -> list[str]:
        return [
            name
            for name, module in sys.modules.items()
            if str(self.folder) in str(getattr(module, "__file__", None))
        ]

    def names(self) -> list[str]:
        return [command.name for command in self.client.commands]

    async def test_files(self):
        path = self.write("some.file.py", "one")
        module = await self.client.load_module(path)
        self.assertEqual(list(self.client.modules.values()), [module])
        self.assertEqual(self.names(), ["ping", "pong"])
        with self.assertRaises(ValueError):
            await self.client.load_module(str(path))
        self.write("some.file.py", "another")
        await self.client.reload_module(path)
        self.assertEqual((self.client.commands / "ping").description, "another")
        await self.client.unload_module(path)
        self.assertEqual(self.names(), [])
        self.assertEqual(
            self.log, ["load one", "unload one", "load another", "unload another"]
        )
        self.assertEqual(self.imported(), [])
        with self.assertRaises(ValueError):
            await self.client.unload_module(path)

    async def test_folders(self):
        init = self.write("folder/__init__.py", "folder", prefix="async ")
        init.write_text("from .other import VALUE\n" + init.read_text())
        (init.parent / "other.py").write_text("VALUE = 1")
        module = await self.client.load_module(init.parent)
        self.assertEqual(module.VALUE, 1)
        await self.client.close()
        self.assertEqual(self.log, ["load folder", "unload folder"])
        self.assertEqual(dict(self.client.modules), {})
        self.assertEqual(self.imported(), [])

    async def test_names(self):
        self.write("rcrd_test_bot/__init__.py", "bot")
        path = self.write("rcrd_test_bot/extra.py", "extra")
        sys.path.insert(0, str(self.folder))
        self.addCleanup(sys.path.remove, str(self.folder))
        self.addCleanup(sys.modules.pop, "rcrd_test_bot", None)
        module = await self.client.load_module("rcrd_test_bot.extra")
        with self.assertRaises(ValueError):
            await self.client.load_module(path)
        await self.client.unload_module(path)
        self.assertEqual(
            (await self.client.load_module(path)).__name__, module.__name__
        )

    async def test_failures(self):
        path = self.write("broken.py", "x", failure="raise RuntimeError('no')")
        with self.assertRaises(RuntimeError):
            await self.client.load_module(path)
        path.write_text("value = 1")
        with self.assertRaises(AttributeError):
            await self.client.load_module(path)
        for missing in ("rcrd_test_missing", os.fspath(self.folder / "missing.py")):
            with self.assertRaises(ImportError):
                await self.client.load_module(missing)
        self.assertEqual(self.names(), [])
        self.assertEqual(dict(self.client.modules), {})
        self.assertEqual(self.imported(), [])
