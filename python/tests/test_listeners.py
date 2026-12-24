import enum
import unittest
from typing import Any

import rcrd
from rcrd import commands
from rcrd.modals import ModalListener

USER = {
    "id": "5",
    "username": "u",
    "discriminator": "0",
    "global_name": None,
    "avatar": None,
}
RESOLVED = {
    "users": {"5": USER},
    "members": {
        "5": {"roles": [], "joined_at": "2024-01-01T00:00:00+00:00", "flags": 0}
    },
    "channels": {"7": {"id": "7", "type": 2, "name": "voice", "permissions": "0"}},
}


class Rating(enum.Enum):
    GOOD = "good"
    BAD = "bad"


def interaction(kind: int, **data: Any) -> rcrd.Interaction:
    return rcrd.Interaction.from_dict(
        {
            "id": "1",
            "application_id": "2",
            "type": kind,
            "token": "t",
            "version": 1,
            "guild_id": "3",
            "user": USER,
            "data": data,
        }
    )


def submitted(custom_id: str, **values: Any) -> rcrd.Interaction:
    fields = [
        {
            "type": 18,
            "component": {
                "type": 19 if isinstance(value, list) else 4,
                "custom_id": name,
                "values" if isinstance(value, list) else "value": value,
            },
        }
        for name, value in values.items()
    ]
    return interaction(5, custom_id=custom_id, components=fields, resolved=RESOLVED)


class ListenerTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.client = rcrd.Client(intents=0)
        self.calls: list[Any] = []

    async def dispatch(self, event: str, payload: Any) -> None:
        self.client.dispatch(event, payload)
        for task in list(self.client._tasks):
            await task

    async def test_modal_values(self):

        @self.client.modal_listener("ticket:{ticket_id}")
        async def on_ticket(
            interaction,
            ticket_id: int,
            subject: str,
            amount: int,
            rating: Rating,
            member: rcrd.Member,
            user: rcrd.User,
            places: list[rcrd.VoiceChannel],
            tags: list[str],
            agree: bool,
            details: str | None,
            note: str = "default",
        ):
            self.calls.append(
                (ticket_id, subject, amount, rating, tags, agree, details, note)
            )
            self.calls.append((type(member), member.guild_id, type(user)))
            self.calls.append([(type(place), place.id) for place in places])

        self.assertIsInstance(on_ticket, ModalListener)
        await self.dispatch(
            "INTERACTION_CREATE",
            submitted(
                "ticket:42",
                subject="Help",
                amount="3",
                rating=["good"],
                member=["5"],
                user=["5"],
                places=["7"],
                tags=[],
                agree=True,
                details="",
                note="",
            ),
        )
        self.assertEqual(
            self.calls,
            [
                (42, "Help", 3, Rating.GOOD, [], True, None, "default"),
                (rcrd.Member, 3, rcrd.User),
                [(rcrd.VoiceChannel, 7)],
            ],
        )

    async def test_classes(self):
        calls = self.calls

        class Forms(rcrd.Bundle):
            @rcrd.modal_listener("ticket:{ticket_id}")
            async def on_ticket(
                self, interaction: rcrd.Interaction, ticket_id: int, subject: str
            ) -> None:
                calls.append((self, ticket_id, subject))
                raise RuntimeError

            @on_ticket.error
            async def on_ticket_error(
                self, interaction: rcrd.Interaction, error: Exception
            ) -> None:
                calls.append((self, type(error)))

            @rcrd.component_listener("page:{number}")
            async def on_page(self, interaction: rcrd.Interaction, number: int) -> None:
                calls.append((self, number))

            @rcrd.component_listener("color")
            async def on_color(
                self, interaction: rcrd.Interaction, component: rcrd.StringSelect
            ) -> None:
                calls.append((self, type(component)))

        forms = Forms()
        self.client.add(forms)
        await self.dispatch("INTERACTION_CREATE", submitted("ticket:4", subject="a"))
        for kind, custom_id in ((2, "page:2"), (3, "color")):
            await self.dispatch(
                "INTERACTION_CREATE",
                interaction(3, custom_id=custom_id, component_type=kind),
            )
        self.assertEqual(
            calls,
            [
                (forms, 4, "a"),
                (forms, RuntimeError),
                (forms, 2),
                (forms, rcrd.StringSelect),
            ],
        )
        with self.assertRaises(TypeError):
            self.client.add(Forms.on_ticket)

    async def test_modal_errors(self):

        @self.client.modal_listener("form")
        async def on_form(interaction, amount: int):
            self.calls.append(amount)

        @on_form.error
        async def on_form_error(interaction, error):
            self.calls.append(str(error))

        await self.dispatch("INTERACTION_CREATE", submitted("form", amount="x"))
        await self.dispatch("INTERACTION_CREATE", submitted("form", amount=""))
        await self.dispatch("INTERACTION_CREATE", submitted("form"))
        await self.dispatch("INTERACTION_CREATE", submitted("other", amount="1"))
        self.assertEqual(
            self.calls,
            [
                "invalid literal for int() with base 10: 'x'",
                "the field 'amount' is empty",
                "the modal does not have a field with the custom ID 'amount', which is the name of a parameter (it has no fields)",
            ],
        )

    def test_invalid_modal_callbacks(self):

        def not_async(interaction): ...
        async def no_interaction(): ...
        async def mixed(interaction, value: int | rcrd.User): ...
        async def variadic(interaction, *values): ...

        for callback in (not_async, no_interaction, mixed, variadic):
            with self.subTest(callback=callback.__name__), self.assertRaises(TypeError):
                rcrd.modal_listener("form")(callback)

    async def test_components(self):

        @self.client.component_listener("vote:{choice}:{count}")
        async def on_vote(interaction, button: rcrd.Button, choice, count: int):
            self.calls.append((type(button), choice, count))

        @self.client.component_listener("close:{ticket_id}")
        async def on_close(interaction, ticket_id: int):
            self.calls.append(ticket_id)
            raise RuntimeError("failed")

        @on_close.error
        async def on_close_error(interaction, error):
            self.calls.append(str(error))

        button, menu = 2, 3
        for kind, custom_id in (
            (button, "vote:yes:2"),
            (menu, "vote:yes:2"),
            (button, "close:1"),
            (menu, "close:2"),
        ):
            await self.dispatch(
                "INTERACTION_CREATE",
                interaction(3, custom_id=custom_id, component_type=kind),
            )
        self.assertEqual(
            self.calls, [(rcrd.Button, "yes", 2), 1, "failed", 2, "failed"]
        )
        self.client.remove_component_listener(on_vote.callback)
        self.client.remove(on_close)
        self.assertEqual(self.client._component_listeners, [])

    def test_invalid_component_callbacks(self):

        async def no_annotation(interaction, button): ...
        async def wrong_class(interaction, text: rcrd.TextInput): ...
        async def missing_group(interaction, button: rcrd.Button, other: int): ...

        for callback in (no_annotation, wrong_class, missing_group):
            with self.subTest(callback=callback.__name__), self.assertRaises(TypeError):
                rcrd.component_listener("a:{value}")(callback)

    async def test_add(self):

        @rcrd.command()
        async def ping(interaction):
            self.calls.append("command")

        @rcrd.context_menu("Show")
        async def show(interaction, user: rcrd.User): ...

        @rcrd.component_listener("a")
        async def on_a(interaction):
            self.calls.append("component")

        @rcrd.modal_listener("a")
        async def on_modal(interaction):
            self.calls.append("modal")

        @rcrd.event
        async def on_message_delete(payload):
            self.calls.append("event")

        @rcrd.listen("message_delete")
        async def deleted(payload):
            raise RuntimeError("failed")

        @rcrd.event
        async def on_error(event, error):
            self.calls.append((event, str(error)))

        items = (ping, show, on_a, on_modal, on_message_delete, deleted, on_error)
        self.client.add(*items)
        await self.dispatch("INTERACTION_CREATE", interaction(2, name="ping", type=1))
        await self.dispatch(
            "INTERACTION_CREATE", interaction(3, custom_id="a", component_type=2)
        )
        await self.dispatch("INTERACTION_CREATE", submitted("a"))
        await self.dispatch("MESSAGE_DELETE", None)
        expected = [
            "command",
            "component",
            "modal",
            "event",
            ("MESSAGE_DELETE", "failed"),
        ]
        self.assertEqual(self.calls, expected)

        self.client.remove(*items)
        self.assertEqual(len(self.client.commands), 0)
        await self.dispatch("MESSAGE_DELETE", None)
        await self.dispatch("INTERACTION_CREATE", submitted("a"))
        self.assertEqual(self.calls, expected)
        invalid: Any = ping.callback
        with self.assertRaises(TypeError):
            self.client.add(invalid)

    def test_create_group(self):
        group = self.client.create_group("admin", "Admin.", nsfw=True)

        @group.command()
        async def kick(interaction): ...

        self.assertIs(self.client.commands.get("admin kick"), kick)
        self.assertIsInstance(group, commands.Group)
        self.assertTrue(group.to_dict()["nsfw"])
        with self.assertRaises(ValueError):
            self.client.create_group("admin")

    def test_modal_cache(self):
        for cache in (rcrd.BaseCache(), rcrd.GatewayClient("token", 0).cache):
            with self.subTest(cache=type(cache).__name__):
                cache.set_modal_data("a", 1, {"x": 1})
                cache.set_modal_data("a", 2, {"x": 2})
                cache.set_modal_data("b", 1, {"x": 3})
                self.assertIsNone(cache.get_modal_data("a", 1))
                self.assertEqual(cache.get_modal_data("b", 1), {"x": 3})
                self.assertEqual(cache.get_modal_data("a", 2), {"x": 2})


if __name__ == "__main__":
    unittest.main()


class ShadowedListenerTests(unittest.TestCase):
    def test_warning(self):
        client: rcrd.Client = rcrd.Client(intents=0)

        async def callback(interaction, **values): ...

        with self.assertNoLogs("rcrd", "WARNING"):
            client.component_listener("ticket:close")(callback)
            client.component_listener("ticket:{name}")(callback)
            client.component_listener("other:{name}")(callback)
            client.modal_listener("ticket:close")(callback)
        with self.assertLogs("rcrd", "WARNING") as logs:
            client.component_listener("ticket:open:{number}")(callback)
            client.component_listener("ticket:{other}")(callback)
        self.assertEqual(len(logs.output), 2)
        self.assertIn("'ticket:open:0'", logs.output[0])
