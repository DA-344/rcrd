"""Updates the version and ``CHANGELOG.rst`` for a release. Used by the CI workflow.

``check TAG``
    Fails if the tag is not a version, is older than the version in ``Cargo.toml``, or if the
    "Unreleased" section of the changelog is empty.
``stamp TAG``
    Writes the version of the tag to ``Cargo.toml`` and ``Cargo.lock``, before a build.
``finish TAG``
    Starts the next version after a release: the "Unreleased" section gets the version that was
    released, a new one is added, and 0.1.0 is followed by 0.2.0-alpha. Nothing changes after a
    pre-release, or if the next version was already started.
"""

import re
import sys
from datetime import UTC, datetime
from pathlib import Path
from typing import NamedTuple, Self

ROOT = Path(__file__).resolve().parent.parent
CARGO = ROOT / "Cargo.toml"
LOCK = ROOT / "Cargo.lock"
CHANGELOG = ROOT / "CHANGELOG.rst"

# https://keepachangelog.com
SECTIONS = ("Added", "Changed", "Deprecated", "Removed", "Fixed", "Security")
UNRELEASED = re.compile(
    r"^Unreleased\n-+\n(?P<body>.*?)(?=^[^\n]+\n-{3,}\n|\Z)", re.MULTILINE | re.DOTALL
)
SECTION = re.compile(r"^([^\n]+)\n~{3,}\n", re.MULTILINE)


class Version(NamedTuple):
    """A version, in the order in which versions are released."""

    major: int
    minor: int
    patch: int
    stage: str = "stable"  # After "alpha", "beta" and "rc" in alphabetical order.
    number: int = 0

    @classmethod
    def parse(cls, value: str) -> Self:
        match = re.fullmatch(
            r"v?(\d+)\.(\d+)\.(\d+)(?:-(alpha|beta|rc)(?:\.(\d+))?)?", value
        )
        if match is None:
            sys.exit(f"{value!r} is not a version like 1.2.3 or 1.2.3-beta.1")
        major, minor, patch, stage, number = match.groups()
        return cls(
            int(major), int(minor), int(patch), stage or "stable", int(number or 0)
        )

    def __str__(self) -> str:
        text = f"{self.major}.{self.minor}.{self.patch}"
        if self.stage != "stable":
            text += f"-{self.stage}"
            if self.number:
                text += f".{self.number}"
        return text


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def write(path: Path, text: str) -> None:
    path.write_text(text, encoding="utf-8", newline="\n")


def current_version() -> Version:
    match = re.search(r'^version = "(.+)"$', read(CARGO), re.MULTILINE)
    if match is None:
        sys.exit("Cargo.toml has no version")
    return Version.parse(match[1])


def set_version(version: Version) -> None:
    for path, before in ((CARGO, r"^"), (LOCK, r'^name = "rcrd"\n')):
        text, count = re.subn(
            rf'({before}version = )".+"$',
            rf'\g<1>"{version}"',
            read(path),
            count=1,
            flags=re.MULTILINE,
        )
        if not count:
            sys.exit(f"{path.name} has no version")
        write(path, text)


def underlined(title: str, character: str) -> str:
    return f"{title}\n{character * len(title)}\n"


def unreleased(text: str) -> tuple[re.Match[str], str]:
    """Finds the "Unreleased" section, and returns its content without the empty sections."""
    match = UNRELEASED.search(text)
    if match is None:
        sys.exit("CHANGELOG.rst has no 'Unreleased' section")
    intro, *parts = SECTION.split(match["body"])
    blocks = [intro.strip()] if intro.strip() else []
    for title, content in zip(parts[::2], parts[1::2], strict=True):
        if title not in SECTIONS:
            sys.exit(f"{title!r} is not one of the sections: {', '.join(SECTIONS)}")
        if content.strip():
            blocks.append(f"{underlined(title, '~')}\n{content.strip()}")
    if not blocks:
        sys.exit("The 'Unreleased' section of CHANGELOG.rst is empty")
    return match, "\n\n".join(blocks)


def check(version: Version) -> None:
    current = current_version()
    if version < current:
        sys.exit(f"{version} is older than {current}, the version in Cargo.toml")
    unreleased(read(CHANGELOG))


def finish(version: Version) -> None:
    if version.stage != "stable":
        print(f"{version} is a pre-release, so its changes stay in 'Unreleased'")
        return
    if version < current_version():
        print(f"The version after {version} was already started")
        return
    text = read(CHANGELOG)
    match, body = unreleased(text)
    empty = "\n".join(underlined(title, "~") for title in SECTIONS)
    released = underlined(f"{version} ({datetime.now(UTC):%Y-%m-%d})", "-")
    new = f"{underlined('Unreleased', '-')}\n{empty}\n{released}\n{body}\n"
    rest = text[match.end() :]
    write(CHANGELOG, text[: match.start()] + new + (f"\n{rest}" if rest else ""))
    set_version(Version(version.major, version.minor + 1, 0, "alpha"))


if __name__ == "__main__":
    commands = {"check": check, "stamp": set_version, "finish": finish}
    if len(sys.argv) != 3 or sys.argv[1] not in commands:
        sys.exit("usage: release.py {check,stamp,finish} TAG")
    commands[sys.argv[1]](Version.parse(sys.argv[2]))
