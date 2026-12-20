"""Imports the modules that are loaded with :meth:`Client.load_module`."""

from __future__ import annotations

import hashlib
import importlib
import importlib.util
import os
import sys
from dataclasses import dataclass, field
from pathlib import Path
from types import ModuleType
from typing import Any

__all__ = ()

type ModuleSource = str | os.PathLike[str]


@dataclass
class LoadedModule:
    module: ModuleType
    source: ModuleSource
    items: list[Any] = field(default_factory=list)


def module_path(source: ModuleSource) -> Path | None:
    if isinstance(source, str) and not (
        source.endswith(".py") or "/" in source or "\\" in source
    ):
        return None
    path = Path(source).resolve()
    return path / "__init__.py" if path.is_dir() else path


def _import_name(path: Path) -> str | None:
    target = path.parent if path.name == "__init__.py" else path.with_suffix("")
    for entry in sys.path:
        base = Path(entry).resolve()
        if target == base or not target.is_relative_to(base):
            continue
        parts = target.relative_to(base).parts
        if not all(part.isidentifier() for part in parts):
            continue
        name = ".".join(parts)
        try:
            spec = importlib.util.find_spec(name)
        except (ImportError, ValueError):
            continue
        # Another module can have the same name.
        if spec is not None and spec.origin and Path(spec.origin).resolve() == path:
            return name
    return None


def import_source(source: ModuleSource) -> ModuleType:
    importlib.invalidate_caches()
    path = module_path(source)
    if path is None:
        return importlib.import_module(str(source))
    if not path.is_file():
        raise ModuleNotFoundError(f"there is no module at {str(path)!r}")
    # The usual name is used if there is one, so that an import statement returns the same module.
    name = _import_name(path)
    if name is not None:
        return importlib.import_module(name)

    is_package = path.name == "__init__.py"
    stem = path.parent.name if is_package else path.stem
    digest = hashlib.sha256(str(path).encode()).hexdigest()[:8]
    # Dots would make Python look for a parent package.
    name = f"rcrd_module_{stem.replace('.', '_')}_{digest}"
    spec = importlib.util.spec_from_file_location(
        name,
        path,
        submodule_search_locations=[str(path.parent)] if is_package else None,
    )
    if spec is None or spec.loader is None:
        raise ImportError(f"{str(path)!r} is not a Python file")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    try:
        spec.loader.exec_module(module)
    except BaseException:
        forget(name)
        raise
    return module


def forget(name: str) -> None:
    for loaded in tuple(sys.modules):
        if loaded == name or loaded.startswith(f"{name}."):
            del sys.modules[loaded]
