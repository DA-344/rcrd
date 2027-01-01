"""Imports the type stubs of the native module instead of the native module.

The documentation is built from ``_rcrd.pyi`` for two reasons: the fields of the native classes are
only known when an instance is used, so Sphinx cannot find them, and the library does not have to
be compiled.
"""

import ast
import sys
import tomllib
from importlib import metadata
from importlib.abc import MetaPathFinder
from importlib.machinery import ModuleSpec, SourceFileLoader
from importlib.util import spec_from_file_location
from pathlib import Path
from types import CodeType

from packaging.version import Version

PACKAGE = Path(__file__).resolve().parent.parent / "python"

FILES = {
    "rcrd._rcrd": PACKAGE / "rcrd" / "_rcrd.pyi",
    "rcrd._component_types": PACKAGE / "rcrd" / "_component_types.py",
}


class _StubLoader(SourceFileLoader):
    def get_code(self, fullname: str) -> CodeType:
        tree = ast.parse(self.get_data(self.path), self.path)
        if fullname == "rcrd._rcrd":
            # These modules use classes of the native module, so they are imported after it.
            late = [
                node
                for node in tree.body
                if isinstance(node, ast.ImportFrom)
                and node.module in ("channels", "protocols", "sinks")
            ]
            tree.body = [node for node in tree.body if node not in late] + late
            # The stubs only have its type, but it is the default of many parameters.
            index = next(
                index
                for index, node in enumerate(tree.body)
                if isinstance(node, ast.AnnAssign)
                and ast.unparse(node.target) == "UNSET"
            )
            tree.body[index : index + 1] = ast.parse("UNSET = Unset()").body
        else:
            # The stubs inherit from these classes, so they do not have to be registered.
            tree.body = [
                node
                for node in tree.body
                if not (isinstance(node, ast.ImportFrom) and node.module is None)
                and "ABCMeta.register" not in ast.unparse(node)
            ]
        return compile(tree, self.path, "exec")


class _StubFinder(MetaPathFinder):
    def find_spec(self, fullname, path=None, target=None) -> ModuleSpec | None:
        if fullname not in FILES:
            return None
        file = str(FILES[fullname])
        return spec_from_file_location(
            fullname, file, loader=_StubLoader(fullname, file)
        )


def _use_cargo_version() -> None:
    """Makes the version available although the package is not installed."""
    cargo = tomllib.loads((PACKAGE.parent / "Cargo.toml").read_text(encoding="utf-8"))
    # Python versions are written differently: 0.2.0-alpha is 0.2.0a0.
    current = str(Version(cargo["package"]["version"]))
    installed = metadata.version

    def version(name: str) -> str:
        return current if name == "rcrd" else installed(name)

    metadata.version = version


def install() -> None:
    _use_cargo_version()
    sys.path.insert(0, str(PACKAGE))
    sys.meta_path.insert(0, _StubFinder())
