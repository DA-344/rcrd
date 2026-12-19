"""Tests of the components."""

import unittest

import rcrd
from rcrd import _rcrd, components


class ComponentTests(unittest.TestCase):
    """Tests layout components exposed by the native module."""

    def test_native_models_are_available_in_the_component_module(self):
        """Checks that the component module exposes the native classes."""
        bases = (components.MessageComponent, components.ModalComponent)
        classes = [
            cls
            for cls in vars(_rcrd).values()
            if isinstance(cls, type) and issubclass(cls, bases)
        ]
        self.assertEqual(len(classes), 24)
        for cls in classes:
            with self.subTest(component=cls.__name__):
                self.assertIs(getattr(components, cls.__name__), cls)
                self.assertIs(getattr(rcrd, cls.__name__), cls)

    def test_protocols_support_isinstance(self):
        """Checks which objects are accepted as components and IDs."""
        emoji = rcrd.PartialEmoji(name="a", id=5)
        for component in (
            components.Button(custom_id="a", label="A"),
            components.TextInput("a"),
            components.TextDisplay("a"),
        ):
            self.assertIsInstance(component, rcrd.Component)
        for other in (emoji, "text", {"type": 10}):
            self.assertNotIsInstance(other, rcrd.Component)
        for snowflake in (5, "5", emoji):
            self.assertIsInstance(snowflake, rcrd.SnowflakeLike)
        self.assertNotIsInstance(5.0, rcrd.SnowflakeLike)

    def test_component_categories_and_specific_fields(self):
        """Checks component categories and the fields exposed by specific components."""
        button = components.Button(custom_id="confirm", label="Confirm")
        input_box = components.TextInput("reason")
        text = components.TextDisplay("Shared text")

        self.assertIsInstance(button, components.MessageComponent)
        self.assertNotIsInstance(button, components.ModalComponent)
        self.assertIsInstance(input_box, components.ModalComponent)
        self.assertNotIsInstance(input_box, components.MessageComponent)
        self.assertIsInstance(text, components.MessageComponent)
        self.assertIsInstance(text, components.ModalComponent)
        self.assertEqual(button.custom_id, "confirm")
        self.assertEqual(text.content, "Shared text")

    def test_layout_preserves_known_models_and_unknown_payloads(self):
        """Checks that layouts preserve known components and unknown payloads."""
        unknown = {"type": 255, "future": True}
        layout = components.Container.from_dict(
            {
                "type": 17,
                "components": [{"type": 10, "content": "Known"}, unknown],
            }
        )
        child, unknown_payload = layout.children
        self.assertIsInstance(child, components.TextDisplay)
        self.assertEqual(unknown_payload, unknown)
