"""The parts of the documentation that are specific to this library.

- The short names used in docstrings, such as ``Interaction``, are linked to the right module.
- The ``events`` directive lists the gateway events with the type of their data.
- A warning is logged for public objects that are missing in the reference.
"""

from __future__ import annotations

import inspect
import re
import typing
from typing import Any

import rcrd
import rcrd._events
import rcrd.client
import rcrd.commands
from docutils import nodes
from sphinx.addnodes import pending_xref
from sphinx.application import Sphinx
from sphinx.environment import BuildEnvironment
from sphinx.util import logging
from sphinx.util.docutils import SphinxDirective
from sphinx.util.nodes import make_refnode

log = logging.getLogger(__name__)

MODULES = (
    "rcrd",
    "rcrd.commands",
    "rcrd.components",
    "rcrd.modals",
    "rcrd.commands.core",
    "rcrd.Client",
)


INTERNAL = {
    "AnyCommand",
    "Addable",
    "AutocompleteCallback",
    "ChoiceValue",
    "CommandCallback",
    "ComponentCallback",
    "CoroutineFunction",
    "Handler",
    "HookCallback",
    "ModuleSource",
    "Prefix",
    "_Field",
    "_MaybeAwaitable",
    "_Resolved",
    # Type variables.
    "F",
    "ModelT",
}

PRIVATE_BASES = {"Bindable", "HookHolder"}


def resolve_short_name(
    app: Sphinx, env: BuildEnvironment, node: pending_xref, content: nodes.TextElement
) -> nodes.reference | None:
    if node.get("refdomain") != "py":
        return None
    objects = env.domains.python_domain.objects
    # Annotations have the module a class is defined in, such as rcrd.commands.core.Command.
    target = re.sub(r"^rcrd\.([a-z_]+\.)*(?=\w)", "", node["reftarget"])
    for module in MODULES:
        found = objects.get(f"{module}.{target}")
        if found is not None:
            return make_refnode(
                app.builder, node["refdoc"], found.docname, found.node_id, content
            )
    return None


def ignore_internal(app: Sphinx, domain: Any, node: pending_xref) -> bool | None:
    if node.get("refdomain") == "py":
        return node["reftarget"].rpartition(".")[2] in INTERNAL or None
    return None


def hide_bases(
    app: Sphinx, name: str, obj: Any, options: Any, bases: list[Any]
) -> None:
    result: list[Any] = []
    for base in bases:
        while isinstance(base, type) and (
            base.__name__.startswith("_") or base.__name__ in PRIVATE_BASES
        ):
            base = base.__base__
        if base not in result:
            result.append(base)
    bases[:] = [base for base in result if base is not object] or [object]


class Events(SphinxDirective):
    def run(self) -> list[nodes.Node]:
        short: dict[str, list[str]] = {}
        for alias, name in rcrd.client.ALIASES.items():
            short.setdefault(name, []).append(alias)
        lines = [
            ".. list-table::",
            "   :header-rows: 1",
            "",
            "   * - Event",
            "     - Coroutine name",
            "     - Data",
        ]
        for function in typing.get_overloads(rcrd._events._Listeners.listen):
            types = {
                key: value if isinstance(value, str) else str(value)
                for key, value in inspect.get_annotations(function).items()
            }
            name = re.fullmatch(r"Literal\[['\"](\w+)['\"]\]", types["event"])
            if name is None:
                continue
            data = re.search(r"Handler\[(.*?)\]\], Handler", types["return"])
            assert data is not None
            kind = re.sub(r"\b([A-Z]\w+)\b", r":class:`\1`", data[1])
            kind = {":class:`Any`": "Any", ":class:`None`": "None"}.get(kind, kind)
            if not kind.startswith(":class:") or not kind.endswith("`"):
                kind = f"``{data[1]}``"
            names = [*short.get(name[1], ()), name[1]]
            lines += [
                f"   * - ``{name[1]}``",
                "     - " + ", ".join(f"``on_{n.lower()}``" for n in names),
                f"     - {kind}",
            ]
        return self.parse_text_to_nodes("\n".join(lines))


def check_complete(app: Sphinx, env: BuildEnvironment) -> None:
    documented = env.domains.python_domain.objects
    for module in (rcrd, rcrd.commands):
        for name, value in vars(module).items():
            origin = getattr(value, "__module__", "") or ""
            if (
                name.startswith("_")
                or inspect.ismodule(value)
                or not origin.startswith("rcrd")
                or any(f"{m}.{name}" in documented for m in MODULES)
            ):
                continue
            log.warning("%s.%s is not in the reference", module.__name__, name)


def setup(app: Sphinx) -> dict[str, Any]:
    app.add_directive("events", Events)
    app.connect("missing-reference", resolve_short_name)
    app.connect("warn-missing-reference", ignore_internal)
    app.connect("autodoc-process-bases", hide_bases)
    app.connect("env-check-consistency", check_complete)
    return {"parallel_read_safe": True, "parallel_write_safe": True}
