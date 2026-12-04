#!/usr/bin/env python3
"""Check that every row the feature matrix marks complete has code behind it.

`docs/FEATURE-MATRIX.md` is the project's claim about how close it is to CotEditor,
and a claim is only worth reading if something checks it. This reads the table's
✅ rows, pulls the backticked identifiers out of the middle column (the upstream
API and the SubText module that implements it), and fails when an identifier names
neither a symbol in the sources nor a file on disk.

It is a floor, not a proof: an identifier can exist and do nothing. What it catches
is the drift that actually happened — a row marked complete whose module was later
renamed or removed, which would otherwise be found by a reader months later.

Exit status is 1 when a ✅ row's evidence is missing, so `check.sh` fails on it.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MATRIX = ROOT / "docs" / "FEATURE-MATRIX.md"

# Identifiers in the middle column that are prose rather than code: upstream API
# names (`NSTextView`, `NSMenu`) and this project's own crate paths. Those are
# checked by the name of the crate, not by a symbol lookup.
CRATES = ("subtext_core", "subtext_syntax", "subtext_theme", "subtext_app")


def sources() -> tuple[set[str], set[str]]:
    """Every identifier in the Rust sources, and every source file's stem."""
    names: set[str] = set()
    stems: set[str] = set()
    for path in ROOT.glob("crates/*/src/**/*.rs"):
        stems.add(path.stem)
        text = path.read_text(encoding="utf-8")
        names.update(re.findall(r"\b([A-Za-z_][A-Za-z0-9_]*)\b", text))
    return names, stems


def complete_rows() -> list[tuple[int, str, str]]:
    """(line number, first column, middle column) for every ✅ row."""
    rows = []
    for index, line in enumerate(MATRIX.read_text(encoding="utf-8").splitlines(), 1):
        if not line.startswith("|"):
            continue
        cells = [cell.strip() for cell in line.strip().strip("|").split("|")]
        if len(cells) < 3 or not cells[-1].startswith("✅"):
            continue
        rows.append((index, cells[0], cells[1]))
    return rows


def evidence(identifier: str, names: set[str], stems: set[str]) -> bool:
    """Whether `identifier` names something in the sources.

    The middle column mixes two kinds of name: upstream's API (`NSTextView`,
    `terminate:`, `SettingsWindowController`) and this project's own (`SettingsWindow`,
    `set_font_standard`). Only the second kind can be looked up here — upstream's
    names are absent by definition, and checking them would fail on every row. So a
    name is evidence-bearing only when it looks like this project's: `snake_case`,
    `PascalCase` with a crate prefix, or a file stem. An upstream name is skipped
    rather than reported.

    A wildcard (`convert_indentation_to_*`, `select_previous/next_outline_item`,
    `set_font(None)`) names a family: each alternative has to resolve, and the
    parenthesised arguments are not part of the name.
    """
    identifier = identifier.split("(")[0]
    # An alternation names several functions; all of them must exist.
    alternatives = [part for part in identifier.split("/") if part]
    if len(alternatives) > 1:
        return all(evidence(part, names, stems) for part in alternatives)
    # A trailing `_*` means "this prefix".
    prefix = identifier.endswith("_*")
    if prefix:
        identifier = identifier[:-2]
    parts = [part for part in re.split(r"[^A-Za-z0-9_]+", identifier) if part]
    if not parts:
        return True
    if prefix:
        return any(name.startswith(identifier) for name in names)
    # A path that names a crate is evidence by itself.
    if parts[0] in CRATES:
        return True
    # A file the row names.
    if parts[-1] in stems or parts[0] in stems:
        return True
    if all(part in names for part in parts):
        return True
    # Upstream's own API: it cannot be in this tree, so it is not this check's job.
    return looks_upstream(identifier)


# Upstream's API in the middle column: AppKit classes, Objective-C selectors, and
# CotEditor's Swift types. These are the specification the row is measured against,
# not this project's implementation, so their absence is expected.
UPSTREAM = re.compile(
    # AppKit classes: NSView, NSSpellChecker, …
    r"^NS[A-Z]"
    # Objective-C selectors: `terminate:`, `setFont:`.
    r"|^[a-z][A-Za-z]*:$"
    # CotEditor's Swift types: SettingsWindowController, ScriptDescriptor, TextView.
    r"|^[A-Z][A-Za-z]*(Controller|Descriptor|View|Window|Manager|Command)$"
)
# A `snake_case` name is deliberately *not* treated as upstream: this project's own
# functions are snake_case too, and an earlier version of this check waved every one
# of them through, which meant a renamed module went unreported. The cost is that a
# Swift property upstream (`enables_remote_editing`) has to be written with its type
# beside it, which the rows already do.


def looks_upstream(identifier: str) -> bool:
    """Whether `identifier` is an upstream name rather than this project's."""
    # `set_font`-style upstream selectors are indistinguishable from this project's
    # functions by shape alone, so this is deliberately narrow: it only accepts the
    # shapes upstream actually uses.
    return bool(UPSTREAM.match(identifier))


def main() -> int:
    names, stems = sources()
    rows = complete_rows()
    if len(rows) < 100:
        print(
            f"only {len(rows)} complete rows were read; the table's shape changed",
            file=sys.stderr,
        )
        return 1

    problems: list[str] = []
    for line_number, title, middle in rows:
        for identifier in re.findall(r"`([^`]+)`", middle):
            if not evidence(identifier, names, stems):
                problems.append(
                    f"{MATRIX.relative_to(ROOT)}:{line_number}: "
                    f"「{title}」 is marked complete, but `{identifier}` is in no source"
                )
    if problems:
        print("complete rows without code behind them:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        return 1

    print(f"{len(rows)} complete rows, every backticked identifier resolves")
    return 0


if __name__ == "__main__":
    sys.exit(main())
