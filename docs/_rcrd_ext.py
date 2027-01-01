"""The parts of the documentation that are specific to this library.

- The short names used in docstrings, such as ``Interaction``, are linked to the right module.
- Type parameters are shown after the name with the type they accept, such as
  ``Client[InteractionT: Interaction]``, instead of as a ``Generic`` base.
- The ``events`` directive lists the gateway events with the type of their data.
- A warning is logged for public objects that are missing in the reference.
"""

from __future__ import annotations

import inspect
import re
import sys
import typing
from typing import Any

import rcrd
import rcrd._events
import rcrd.client
import rcrd.commands
from docutils import nodes
from sphinx import addnodes
from sphinx.addnodes import pending_xref
from sphinx.application import Sphinx
from sphinx.domains.python._annotations import _parse_type_list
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
    "AnyConverter",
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
    "_ListenerDecorator",
    "_MaybeAwaitable",
    "_Resolved",
}

PRIVATE_BASES = {"Bindable", "HookHolder"}


def is_private_base(base: Any) -> bool:
    return isinstance(base, type) and (
        base.__name__.startswith("_") or base.__name__ in PRIVATE_BASES
    )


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
        # A private base can have type arguments, such as _Listeners[InteractionT].
        origin = typing.get_origin(base)
        if is_private_base(origin):
            base = origin
        while is_private_base(base):
            base = base.__base__
        # The type parameters are shown after the name of the class.
        if (typing.get_origin(base) or base) is typing.Generic:
            continue
        if base not in result:
            result.append(base)
    bases[:] = [base for base in result if base is not object] or [object]


def bound_name(parameter: Any) -> str:
    """The type accepted by a type parameter, without the type arguments of that type."""
    try:
        bound = parameter.__bound__
    except NameError as error:
        # The bound is an alias that is only imported for type checking.
        return error.name
    if bound is None:
        return "typing.Any"
    if isinstance(bound, typing.ForwardRef):
        bound = bound.__forward_arg__
    if not isinstance(bound, str):
        bound = getattr(bound, "__name__", None) or str(bound)
    return bound.partition("[")[0]


def documented_object(signature: addnodes.desc_signature) -> Any:
    value: Any = sys.modules.get(signature.get("module") or "")
    for name in signature.get("fullname", "").split("."):
        value = getattr(value, name, None)
    return value


def type_parameters(value: Any) -> tuple[Any, ...]:
    if isinstance(value, type):
        return getattr(value, "__parameters__", ())
    return getattr(value, "__type_params__", ())


def overloads_of(value: Any) -> list[Any]:
    return list(typing.get_overloads(value)) if inspect.isfunction(value) else []


def show_type_parameters(
    app: Sphinx, domain: str, objtype: str, content: addnodes.desc_content
) -> None:
    if domain != "py" or not isinstance(content.parent, addnodes.desc):
        return
    # Every class has this base.
    first = next(iter(content.children), None)
    if objtype in ("class", "exception") and first is not None:
        if first.astext() == "Bases: object":
            content.remove(first)
    signatures = [
        node
        for node in content.parent.children
        if isinstance(node, addnodes.desc_signature)
    ]
    for index, signature in enumerate(signatures):
        value = documented_object(signature)
        overloads = overloads_of(value)
        if len(overloads) == len(signatures):
            value = overloads[index]
        parameters = type_parameters(value)
        if not parameters:
            continue
        text = ", ".join(f"{p.__name__}: {bound_name(p)}" for p in parameters)
        shown = _parse_type_list(text, app.env)
        for parameter in shown.children:
            parameter[0]["classes"].append("type-parameter")
        name = next(signature.findall(addnodes.desc_name))
        name.parent.insert(name.parent.index(name) + 1, shown)


def resolve_type_parameter(
    app: Sphinx, env: BuildEnvironment, node: pending_xref, content: nodes.TextElement
) -> nodes.inline | None:
    """Type parameters have no page, so they are only marked for the stylesheet."""
    if node.get("refdomain") != "py":
        return None
    target = node["reftarget"].rpartition(".")[2]
    parent = node.parent
    while parent is not None:
        if isinstance(parent, addnodes.desc) and parent.get("domain") == "py":
            value = documented_object(parent[0])
            for candidate in (value, *overloads_of(value)):
                if any(p.__name__ == target for p in type_parameters(candidate)):
                    return nodes.inline(target, target, classes=["type-parameter"])
        parent = parent.parent
    return None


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
            match = re.search(r"Handler\[(.*?)\]\], Handler", types["return"])
            assert match is not None
            data = match[1]
            variable = getattr(rcrd._events, data, None)
            if isinstance(variable, typing.TypeVar):
                data = bound_name(variable)
            kind = re.sub(r"\b([A-Z]\w+)\b", r":class:`\1`", data)
            kind = {":class:`Any`": "Any", ":class:`None`": "None"}.get(kind, kind)
            if not kind.startswith(":class:") or not kind.endswith("`"):
                kind = f"``{data}``"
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
    app.connect("missing-reference", resolve_type_parameter)
    app.connect("warn-missing-reference", ignore_internal)
    app.connect("autodoc-process-bases", hide_bases)
    app.connect("object-description-transform", show_type_parameters)
    app.connect("env-check-consistency", check_complete)
    return {"parallel_read_safe": True, "parallel_write_safe": True}
