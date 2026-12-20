import asyncio
import functools
import unittest
from typing import TYPE_CHECKING, Any, assert_type

import rcrd
from rcrd import commands

if TYPE_CHECKING:
    from ty_extensions import Intersection, Not

USER = {
    "id": "5",
    "username": "user",
    "discriminator": "0",
    "global_name": None,
    "avatar": None,
}


def interaction(*path: str) -> rcrd.Interaction:
    options: list[dict[str, Any]] = []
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


class MyInteraction(rcrd.Interaction):
    extra: int

    def label(self) -> str:
        return f"interaction {self.id}"


class MyContext(rcrd.Context["Bot"]):
    def label(self) -> str:
        return f"{self.client.name}: {self.command.name}"


class Tree(commands.CommandTree["Bot"]):
    def __init__(self, client: "Bot | None" = None) -> None:
        super().__init__(client)
        self.errors: list[Exception] = []

    async def on_error(
        self, target: rcrd.Context | rcrd.Interaction | None, error: Exception
    ) -> None:
        self.errors.append(error)


class Bot(rcrd.Client[MyInteraction, MyContext, Tree]):
    def __init__(self) -> None:
        super().__init__(intents=0, prefix="!")
        self.name = "bot"


class TrackedCommand(commands.Command):
    def __init__(self, callback: Any, *, tag: str = "", **options: Any) -> None:
        super().__init__(callback, **options)
        self.tag = tag


class TrackedTree(commands.CommandTree):
    command_cls = TrackedCommand


async def run_tasks(client: rcrd.Client) -> None:
    while client._tasks:
        await asyncio.gather(*client._tasks)
        # The tasks are removed by their done callbacks.
        await asyncio.sleep(0)


class ClientClassTests(unittest.IsolatedAsyncioTestCase):
    async def test_classes_from_type_arguments(self):
        bot = Bot()
        received: list[Any] = []
        self.assertIsInstance(bot.commands, Tree)
        self.assertIs(bot.commands.client, bot)

        @bot.listen("INTERACTION_CREATE")
        async def on_interaction(interaction: MyInteraction) -> None:
            received.append(interaction.label())

        @bot.command()
        async def ping(interaction: MyInteraction) -> None:
            received.append(type(interaction))

        @bot.duet()
        async def pong(ctx: MyContext) -> None:
            received.append(ctx.label())

        bot.dispatch("INTERACTION_CREATE", interaction("ping"))
        bot.dispatch("INTERACTION_CREATE", interaction("pong"))
        bot.dispatch("MESSAGE_CREATE", message("!pong"))
        await run_tasks(bot)
        self.assertCountEqual(
            received,
            ["interaction 1", "interaction 1", MyInteraction, "bot: pong", "bot: pong"],
        )

    async def test_tree_handles_remaining_errors(self):
        bot = Bot()

        @bot.command()
        async def fail(interaction: MyInteraction) -> None:
            raise RuntimeError("failed")

        bot.dispatch("INTERACTION_CREATE", interaction("fail"))
        bot.dispatch("INTERACTION_CREATE", interaction("missing"))
        await run_tasks(bot)
        self.assertEqual(
            [type(error) for error in bot.commands.errors],
            [RuntimeError, commands.UnknownCommand],
        )

    def test_partial_type_arguments(self):
        client = rcrd.Client[MyInteraction](intents=0)
        self.assertIs(client._types()[0], MyInteraction)
        self.assertIs(type(client.commands), commands.CommandTree)
        context = client.get_context(interaction("x"))
        self.assertIs(type(context), rcrd.Context)
        self.assertIs(context.client, client)

        class Later(rcrd.Client[rcrd.Interaction, rcrd.Context, "TrackedTree"]):
            pass

        self.assertIs(type(Later(intents=0).commands), TrackedTree)

        class Inherited(Later):
            pass

        self.assertIs(type(Inherited(intents=0).commands), TrackedTree)

    def test_invalid_type_arguments(self):
        class Wrong(rcrd.Client[rcrd.Interaction, rcrd.Interaction]):  # ty: ignore[invalid-type-arguments]
            pass

        with self.assertRaises(TypeError):
            Wrong(intents=0)

    def test_interaction_subclass_copies(self):
        base = interaction("ping")
        copy = MyInteraction(base)
        self.assertEqual((copy.id, copy.command_path), (base.id, ["ping"]))
        self.assertEqual(copy.label(), "interaction 1")
        copy.extra = 1
        self.assertEqual(copy.extra, 1)


class CommandClassTests(unittest.TestCase):
    def test_cls_and_partial(self):
        @rcrd.command(cls=functools.partial(TrackedCommand, tag="a"))
        async def ping(interaction: rcrd.Interaction) -> None: ...

        self.assertIsInstance(ping, TrackedCommand)
        self.assertEqual(getattr(ping, "tag"), "a")

        tracked = functools.partial(rcrd.command, cls=TrackedCommand)

        @tracked(description="Pong.")
        async def pong(interaction: rcrd.Interaction) -> None: ...

        assert_type(pong, TrackedCommand)
        self.assertEqual(pong.description, "Pong.")

        with self.assertRaises(TypeError):
            rcrd.command(cls=lambda callback, **options: object())(  # ty: ignore[no-matching-overload]
                ping.callback
            )

    def test_tree_defaults(self):
        client = rcrd.Client[rcrd.Interaction, rcrd.Context, TrackedTree](intents=0)

        @client.command()
        async def ping(interaction: rcrd.Interaction) -> None: ...

        self.assertIsInstance(ping, TrackedCommand)
        group = client.create_group("admin")
        self.assertIs(type(group), rcrd.Group)


class Tags(rcrd.Group, name="tag", default_member_permissions=8):
    """Commands for tags.

    This is not part of the description.
    """

    def __init__(self, prefix: str) -> None:
        super().__init__()
        self.prefix = prefix
        self.calls: list[Any] = []

    @rcrd.command()
    async def show(self, interaction: rcrd.Interaction, name: str) -> None:
        self.calls.append(f"{self.prefix}{name}")

    edit = rcrd.Group("edit", "Changes tags.")

    @edit.command()
    async def rename(self, interaction: rcrd.Interaction) -> None:
        self.calls.append("rename")

    @rcrd.command(name="add")
    async def add_tag(self, interaction: rcrd.Interaction) -> None:
        raise RuntimeError("failed")

    @rcrd.check
    async def allowed(self, ctx: rcrd.Context) -> bool:
        return self.prefix != "blocked"

    @rcrd.error_handler
    async def on_error(self, target: Any, error: Exception) -> None:
        self.calls.append(type(error))


class GroupClassTests(unittest.IsolatedAsyncioTestCase):
    async def test_commands_are_bound(self):
        tags = Tags("#")
        self.assertEqual(
            (tags.name, tags.description, tags.default_member_permissions),
            ("tag", "Commands for tags.", 8),
        )
        self.assertEqual(set(tags.commands), {"show", "edit", "add"})
        self.assertIs(tags.show.parent, tags)
        self.assertIs(tags.rename.parent, tags.edit)
        self.assertIs(tags / "edit" / "rename", tags.rename)

        tree = commands.CommandTree()
        tree.add(tags)
        other = Tags("+")
        await tree.dispatch(interaction("tag", "edit", "rename"))
        await tree.dispatch(interaction("tag", "add"))
        self.assertEqual(tags.calls, ["rename", RuntimeError])
        self.assertEqual(other.calls, [])
        await other.rename.invoke(interaction("tag", "edit", "rename"))
        self.assertEqual(other.calls, ["rename"])

        blocked = Tags("blocked")
        blocked_tree = commands.CommandTree()
        blocked_tree.add(blocked)
        await blocked_tree.dispatch(interaction("tag", "edit", "rename"))
        self.assertEqual(blocked.calls, [commands.CheckFailed])

    def test_settings(self):
        tags = Tags.__new__(Tags)
        rcrd.Group.__init__(tags, "other", "Other.", nsfw=True)
        self.assertEqual(
            (tags.name, tags.description, tags.nsfw), ("other", "Other.", True)
        )

        class Plain(rcrd.Group):
            @rcrd.command()
            async def ping(self, interaction: rcrd.Interaction) -> None: ...

        self.assertEqual((Plain().name, Plain().description), ("plain", "..."))
        with self.assertRaises(TypeError):
            rcrd.Group()

    def test_invalid_classes(self):
        with self.assertRaises(TypeError):

            class Shadowing(rcrd.Group):
                @rcrd.command()
                async def add(  # ty: ignore[incompatible-attribute-override]
                    self, interaction: rcrd.Interaction
                ) -> None: ...

        with self.assertRaises(TypeError):

            class Listener(rcrd.Group):
                @rcrd.modal_listener("x")
                async def on_modal(self, interaction: rcrd.Interaction) -> None: ...

        outside = rcrd.Group("outside")
        with self.assertRaises(TypeError):

            class Borrowing(rcrd.Group):
                @outside.command()
                async def ping(self, interaction: rcrd.Interaction) -> None: ...

    async def test_group_in_bundle(self):
        class Moderation(rcrd.Bundle, nsfw=True):
            tags = Tags("!")

        moderation = Moderation()
        bound = moderation.tags
        self.assertIsNot(bound, Moderation.tags)
        self.assertIs(bound.bundle, moderation)
        self.assertIs(bound.show.bundle, moderation)
        self.assertIs(bound.show.parent, bound)
        self.assertTrue(bound.nsfw)
        tree = commands.CommandTree()
        tree.add(bound)
        await tree.dispatch(interaction("tag", "edit", "rename"))
        self.assertEqual(Moderation.tags.calls, ["rename"])


async def _types(
    bot: Bot, client: rcrd.Client, ctx: rcrd.Context, mine: MyContext
) -> None:
    assert_type(bot.commands, Tree)
    assert_type(bot.commands.client, Bot)
    assert_type(bot.get_context(message("!")), MyContext)
    assert_type(mine.client, Bot)
    assert_type(await bot.wait_for("INTERACTION_CREATE"), MyInteraction)
    assert_type(client.commands, commands.CommandTree)
    assert_type(await client.wait_for("INTERACTION_CREATE"), rcrd.Interaction)
    assert_type(ctx.client, rcrd.Client[Any, Any, Any])
    assert_type(
        rcrd.Client[MyInteraction](intents=0).get_context(message("!")), rcrd.Context
    )

    # A client of subclasses is still a client, which modules receive.
    async def load(client: rcrd.Client) -> None: ...

    await load(bot)

    group = Tags("#")
    assert_type(group.edit, rcrd.Group)
    assert_type(group.show, commands.Command)
    assert_type(group.group("sub", cls=Tags), Tags)
    assert_type(client.create_group("x", cls=Tags), Tags)
    assert_type(bot.commands.group("x"), rcrd.Group)

    rcrd.command(cls=rcrd.Group)  # ty: ignore[no-matching-overload]
    Tags("#").group("x", cls=commands.Command)  # ty: ignore[no-matching-overload]

    @bot.listen("INTERACTION_CREATE")
    async def mine_only(interaction: MyInteraction) -> None: ...

    @client.listen("INTERACTION_CREATE")  # ty: ignore[invalid-argument-type]
    async def wrong(interaction: MyInteraction) -> None: ...


if TYPE_CHECKING:

    def _intersection(value: Intersection[MyInteraction, Not[MyContext]]) -> None:
        assert_type(value.label(), str)


if __name__ == "__main__":
    unittest.main()
