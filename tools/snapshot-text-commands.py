#!/usr/bin/env python3
"""Write CotEditor's text-command table into the repository.

`TextKeyBindingCommand` is where upstream declares the 50 text-editing commands
— their Swift names, the labels the Shortcuts pane shows, and their default
chords. `.refs/` is not in version control, so the table is snapshotted here and
`the_table_matches_upstream` compares `TEXT_BINDINGS` against it. That test is
what makes "all 50 commands match upstream" a checked fact rather than a claim
someone made once.

Run this after moving the CotEditor reference pin:

    tools/snapshot-text-commands.py .refs/CotEditor-7.2.0

The default argument is `.refs/CotEditor-7.2.0`.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "crates/subtext-app/src/text_commands_upstream.rs"
SOURCE = Path("CotEditor/Sources/Models/Key Binding/TextKeyBindingCommand.swift")
# The enum's `Category` cases are not commands; they title the pane's sections.
CATEGORIES = {"movement", "selection", "deletion", "editing", "scrolling"}
MODIFIERS = {"control": "ctrl", "option": "alt", "shift": "shift", "command": "cmd"}


# The order the application writes chords in, which is the order the keymap and
# the Shortcuts pane already use (`ctrl-alt-shift-h`): GPUI parses the names, not
# the order, but a snapshot that disagrees with the table on spelling would report
# a difference that is not one.
CHORD_ORDER = ("ctrl", "alt", "shift", "cmd")


def chord(key: str, modifiers: str) -> str:
    """`("f", "[.control, .option]")` → `ctrl-alt-f`."""
    names = {MODIFIERS[name] for name in re.findall(r"\.(\w+)", modifiers.strip("[]"))}
    return "-".join([name for name in CHORD_ORDER if name in names] + [key]) if names else key


def read(root: Path) -> list[tuple[str, str, list[str]]]:
    text = (root / SOURCE).read_text(encoding="utf-8")
    # Each label block is `case .name:` followed by `.init(… defaultValue: "Title" …)`.
    labels = re.findall(
        r'case \.(\w+):\s*\n\s*\.init\([^)]*?defaultValue: "([^"]+)"', text
    )
    # The chords live in a separate `shortcuts` property, one `case` per command.
    start, end = text.index("var shortcuts"), text.index("var label")
    blocks = re.split(r"\n\s*case \.(\w+):\s*\n", text[start:end])
    shortcuts: dict[str, list[str]] = {}
    for index in range(1, len(blocks) - 1, 2):
        name, rest = blocks[index], blocks[index + 1]
        pairs = re.findall(
            r'Shortcut\("([^"]*)"(?:,\s*modifiers:\s*(\.\w+|\[[^\]]*\]))?\)', rest
        )
        shortcuts[name] = [chord(key, modifiers or ".none") for key, modifiers in pairs]

    rows = []
    for case, title in labels:
        if case in CATEGORIES:
            continue
        rows.append((case, title, shortcuts.get(case, [])))
    if len(rows) != 50:
        raise SystemExit(f"expected 50 commands, found {len(rows)}")
    return rows


def render(rows: list[tuple[str, str, list[str]]]) -> str:
    lines = [
        "//! CotEditor's text commands, as upstream declares them.",
        "//!",
        "//! Generated from `TextKeyBindingCommand.swift`; do not edit by hand.",
        "//! Regenerate with `tools/snapshot-text-commands.py` after moving the pin.",
        "//!",
        "//! `.refs/` is not in version control, so the table is kept here and",
        "//! `the_table_matches_upstream` compares `TEXT_BINDINGS` against it.",
        "",
        "/// One upstream command: its Swift case name, the label the Shortcuts pane",
        "/// shows, and its default chords (`ctrl-alt-shift-key`; empty when unbound).",
        "pub const UPSTREAM: &[(&str, &str, &[&str])] = &[",
    ]
    for case, title, keys in rows:
        inner = ", ".join(f'"{key}"' for key in keys)
        lines.append(f'    ("{case}", "{title}", &[{inner}]),')
    lines.append("];")
    return "\n".join(lines) + "\n"


def main() -> int:
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / ".refs/CotEditor-7.2.0"
    if not (root / SOURCE).exists():
        print(f"no {SOURCE} under {root}", file=sys.stderr)
        return 1
    TARGET.write_text(render(read(root)), encoding="utf-8")
    print(f"wrote {TARGET.relative_to(ROOT)} (50 commands)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
