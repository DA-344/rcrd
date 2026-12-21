from __future__ import annotations

import re
from importlib.metadata import version
from typing import Literal, NamedTuple

LEVELS: dict[str | None, Literal["alpha", "beta", "candidate", "final"]] = {
    "dev": "alpha",
    "a": "alpha",
    "b": "beta",
    "rc": "candidate",
    None: "final",
}


class VersionInfo(NamedTuple):
    """The version of the library, with the same fields as :data:`sys.version_info`."""

    major: int
    minor: int
    micro: int
    releaselevel: Literal["alpha", "beta", "candidate", "final"]
    serial: int


def parse(value: str) -> VersionInfo:
    match = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:\.?(a|b|rc|dev)(\d+))?", value)
    if match is None:
        raise ValueError(f"invalid version: {value!r}")
    major, minor, micro, level, serial = match.groups()
    return VersionInfo(
        int(major), int(minor), int(micro), LEVELS[level], int(serial or 0)
    )


# The version is only written in Cargo.toml: maturin copies it to the metadata of the package.
__version__ = version("rcrd")
version_info = parse(__version__)
