#!/usr/bin/env python3
"""Write CotEditor's default settings into the repository.

`DefaultSettings.swift` is where upstream declares what a fresh install starts
with — the values a user sees before touching anything. `.refs/` is not in
version control, so the table is snapshotted here and
`the_defaults_match_upstream` compares `Settings::default()` against it.

The snapshot is what makes "our defaults match CotEditor's" a checked fact. It
was not, and eleven defaults had drifted (wrap lines, invisible characters,
hanging indent, tab expansion, autosave, session restore…), each guarded by a
test that asserted the *wrong* value.

Run this after moving the CotEditor reference pin:

    tools/snapshot-defaults.py .refs/CotEditor-7.2.0

The default argument is `.refs/CotEditor-7.2.0`.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates" / "subtext-app" / "src" / "settings_upstream.rs"


def snapshot(reference: Path) -> list[tuple[str, str]]:
    source = reference / "CotEditor/Sources/Application/Defaults/DefaultSettings.swift"
    text = source.read_text(encoding="utf-8")
    rows: list[tuple[str, str]] = []
    for match in re.finditer(r"^\s+\.(\w+): (.+?),\s*$", text, re.M):
        key, value = match.group(1), match.group(2).strip()
        # Only the scalar booleans and numbers: the rest name Swift types,
        # encodings or archived fonts, which this crate stores differently.
        if value in ("true", "false") or re.fullmatch(r"-?\d+(\.\d+)?", value):
            rows.append((key, value))
    return rows


def main() -> int:
    reference = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / ".refs/CotEditor-7.2.0"
    rows = snapshot(reference)
    if len(rows) < 40:
        print(f"only {len(rows)} defaults were read; the upstream file changed shape", file=sys.stderr)
        return 1
    body = "\n".join(f'    ("{key}", "{value}"),' for key, value in rows)
    OUT.write_text(
        "//! CotEditor's default settings, as upstream declares them.\n"
        "//!\n"
        "//! Generated from `DefaultSettings.swift`; do not edit by hand.\n"
        "//! Regenerate with `tools/snapshot-defaults.py` after moving the pin.\n"
        "//!\n"
        "//! `.refs/` is not in version control, so the table is kept here and\n"
        "//! `the_defaults_match_upstream` compares `Settings::default()` against it.\n"
        "\n"
        "/// `(upstream key, default value)` pairs, in the order upstream lists them.\n"
        "pub const UPSTREAM_DEFAULTS: &[(&str, &str)] = &[\n"
        f"{body}\n"
        "];\n",
        encoding="utf-8",
    )
    print(f"wrote {OUT.relative_to(ROOT)} ({len(rows)} defaults)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
