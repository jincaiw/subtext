#!/usr/bin/env python3
"""Catch `cfg!`-vs-`#[cfg]` mistakes that only a cross-target build would see.

`tools/check.sh --full` cross-checks the *core* crate for Linux and Windows, but
the app crate pulls in C dependencies that need cross toolchains this project
does not ship — so a `cfg!` bug in `subtext-app` reaches CI instead of failing
locally. That happened once: `text_replacements` was written as

    if cfg!(target_os = "macos") { return macos_replacements(); }

and `macos_replacements` was itself `#[cfg(target_os = "macos")]`, so the Linux
and Windows builds failed with "cannot find function" while macOS passed.

This script looks for that exact shape: a function defined under
`#[cfg(target_os = …)]` (or `#[cfg(not(target_os = …))]`) whose name is called
from somewhere that is not itself behind the same gate. It reads the sources as
text, which is enough because the pattern is syntactic.

Exit status is 1 when a suspicious call is found, so `check.sh` can fail on it.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# `#[cfg(target_os = "macos")]` or `#[cfg(not(target_os = "macos"))]`
GATE = re.compile(r'#\[cfg\((not\()?target_os = "([a-z]+)"\)?\)\]')
FN = re.compile(r"\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?fn\s+(\w+)")
# A call of the form `name(`, excluding the definition itself.
CALL = re.compile(r"\b(\w+)\s*\(")


def gated_functions(lines: list[str]) -> dict[str, tuple[int, str]]:
    """Function name → (line number, cfg expression) for one-sided definitions.

    A name defined *twice*, once under `#[cfg(target_os = "x")]` and once under
    `#[cfg(not(target_os = "x"))]`, exists on every platform and is not a
    problem: that is the correct way to write a per-platform implementation.
    Only a name with a single gated definition can be missing on some target.
    """
    definitions: dict[str, list[tuple[int, str]]] = {}
    for index, line in enumerate(lines):
        match = GATE.search(line)
        if not match:
            continue
        # Skip the rest of a multi-attribute stack (`#[allow]`, `#[inline]`, …).
        cursor = index + 1
        while cursor < len(lines) and lines[cursor].strip().startswith("#["):
            cursor += 1
        if cursor >= len(lines):
            continue
        function = FN.match(lines[cursor])
        if function:
            definitions.setdefault(function.group(1), []).append((cursor + 1, line.strip()))

    found: dict[str, tuple[int, str]] = {}
    for name, entries in definitions.items():
        # Both halves of a platform split: covered everywhere.
        positive = {GATE.search(gate).group(2) for _, gate in entries if not GATE.search(gate).group(1)}
        negative = {GATE.search(gate).group(2) for _, gate in entries if GATE.search(gate).group(1)}
        if positive and positive == negative:
            continue
        found[name] = entries[0]
    return found


# A `#[link(name = "…")]` asks the linker for a library. Some of those exist on
# one platform only — `z` is zlib, which Windows does not ship as `z.lib` — and
# the failure is a link error at build time, not a compile error, so no amount of
# `cargo check` on macOS shows it. The 0.7.26 release failed exactly this way.
LINK = re.compile(r'#\[link\(\s*name\s*=\s*"([^"]+)"')


def unguarded_links(paths: list[Path]) -> list[str]:
    """`#[link]` attributes that are not inside a `#[cfg(target_os = …)]` item.

    The check is deliberately simple: an attribute is fine when the nearest
    enclosing `fn` or `mod` carries a `cfg(target_os = …)` gate. Anything else is
    reported, because the linker flag reaches every target the crate builds for.
    """
    problems: list[str] = []
    for path in paths:
        lines = path.read_text(encoding="utf-8").splitlines()
        for index, line in enumerate(lines):
            # Only a real attribute: a doc comment that *mentions* `#[link]` is
            # prose, not an instruction to the linker.
            if not line.strip().startswith("#[") or not LINK.search(line):
                continue
            if _inside_platform_gate(lines, index):
                continue
            problems.append(
                f"{path.relative_to(ROOT)}:{index + 1}: "
                f"`{line.strip()}` is not inside a platform gate"
            )
    return problems


def _inside_platform_gate(lines: list[str], index: int) -> bool:
    """Whether the item containing line `index` is gated by `cfg(target_os)`.

    Walks upwards over the attributes attached to the enclosing item and the
    `mod`/`fn` headers above it, stopping at the first item that starts at column
    zero (the file's own top level) — a gate there covers everything below.
    """
    cursor = index - 1
    while cursor >= 0:
        line = lines[cursor]
        if GATE.search(line):
            return True
        stripped = line.strip()
        # An item header or the start of a block ends the search for this line.
        if stripped.startswith(("fn ", "pub fn ", "mod ", "pub mod ", "impl ", "unsafe extern")):
            # Keep walking: the gate may sit on this very item, above the header.
            cursor -= 1
            continue
        if stripped and not stripped.startswith(("#[", "//", "///", "//!")) and not line.startswith(" "):
            return False
        cursor -= 1
    return False


# A module declared under a platform gate has the same problem as a function: a
# reference to it from ungated code compiles on macOS and fails everywhere else
# with `E0433: cannot find <name> in the crate root`. That shape broke the
# Linux/Windows builds three times (0.7.45, 0.7.46, 0.7.51) because the check
# below only knew about functions.
MOD = re.compile(r"\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*[;{]")
# Any `#[cfg(...)]` that mentions a target, including `any(...)`/`not(...)` forms
# the stricter GATE above does not match.
ANY_CFG = re.compile(r"#\[cfg\((.+)\)\]")
TEST_CFG = re.compile(r"#\[cfg\((?:.*\b)?test\b.*\)\]")


def _platform_cfg(line: str) -> bool:
    """Whether `line` is a `#[cfg(...)]` attribute that mentions a target."""
    match = ANY_CFG.search(line)
    return bool(match and "target_os" in match.group(1))


def gated_modules(lines: list[str]) -> dict[str, tuple[int, str]]:
    """Module name → (line number, gate) for modules declared under a gate."""
    found: dict[str, tuple[int, str]] = {}
    for index, line in enumerate(lines):
        match = MOD.match(line)
        if not match:
            continue
        cursor = index - 1
        while cursor >= 0 and lines[cursor].strip().startswith("#["):
            if _platform_cfg(lines[cursor]):
                found[match.group(1)] = (index + 1, lines[cursor].strip())
                break
            cursor -= 1
    return found


def _under_test_gate(lines: list[str], index: int) -> bool:
    """Whether line `index` sits inside a `#[cfg(test)]` module.

    A gated module that is also declared for `test` (the usual
    `#[cfg(any(target_os = "macos", test))]`) is present in test builds, so a
    reference from a test module is fine and must not be reported.
    """
    cursor = index - 1
    while cursor >= 0:
        line = lines[cursor]
        if TEST_CFG.search(line) and not _platform_cfg(line):
            return True
        if line.startswith("mod ") or line.startswith("pub mod "):
            return False
        if line and not line.startswith((" ", "\t", "#[", "//", "}", ")")):
            return False
        cursor -= 1
    return False


def _gated_above(lines: list[str], index: int) -> bool:
    """Whether the item enclosing line `index` carries a platform gate.

    Walks up over a multi-line signature (a `fn` header spans several lines) and
    over the attribute stack above it, stopping at the first column-zero item —
    a gate there covers everything below it in the file.
    """
    cursor = index - 1
    while cursor >= 0:
        line = lines[cursor]
        if _platform_cfg(line):
            return True
        stripped = line.strip()
        if stripped.startswith(("#[", "//", "///", "//!")) or not stripped:
            cursor -= 1
            continue
        # An item header at column zero ends the walk, but its own attributes sit
        # above it — that is where the gate is. A signature's closing line
        # (`) -> T {`) is column zero too and is not an item, so it keeps walking.
        if not line.startswith((" ", "\t")) and not stripped.startswith((")", "}", "{")):
            cursor -= 1
            while cursor >= 0 and lines[cursor].strip().startswith("#["):
                if _platform_cfg(lines[cursor]):
                    return True
                cursor -= 1
            return False
        cursor -= 1
    return False


def ungated_module_references(paths: list[Path]) -> list[str]:
    """References to a platform-gated module from code that is not gated.

    Scoped per file: `mod platform` exists in several modules, each with its own
    gate, so a reference is only checked against the declarations in the same
    file plus the crate root. Matching a name across files reports `platform::`
    in `apple_events.rs` against the unrelated `platform` in `spelling.rs`.
    """
    problems: list[str] = []
    # A crate-root module (`lib.rs`/`main.rs`) is declared once and used from
    # every other file, so its declarations are checked against the whole crate.
    # This is the exact shape that broke the 0.7.45/0.7.46/0.7.51 builds:
    # `pub(crate) mod apple_events` gated in `lib.rs`, referenced ungated from
    # `workspace.rs`.
    roots: dict[Path, dict[str, tuple[int, str]]] = {}
    for path in paths:
        if path.name in ("lib.rs", "main.rs"):
            lines = path.read_text(encoding="utf-8").splitlines()
            found = gated_modules(lines)
            if found:
                roots[path] = found
    for owner, modules in roots.items():
        crate_dir = owner.parent
        siblings = [
            other
            for other in paths
            if other.parent == crate_dir or crate_dir in other.parents
        ]
        for name, (declared, gate) in modules.items():
            reference = re.compile(rf"\b{re.escape(name)}::")
            for path in siblings:
                if path == owner:
                    continue
                lines = path.read_text(encoding="utf-8").splitlines()
                for index, line in enumerate(lines):
                    if not reference.search(line):
                        continue
                    if line.strip().startswith(("//", "///", "//!")):
                        continue
                    if _gated_above(lines, index) or _under_test_gate(lines, index):
                        continue
                    problems.append(
                        f"{path.relative_to(ROOT)}:{index + 1}: refers to `{name}::`, "
                        f"declared under `{gate}` in {owner.relative_to(ROOT)}"
                    )

    for path in paths:
        lines = path.read_text(encoding="utf-8").splitlines()
        modules = gated_modules(lines)
        if not modules:
            continue
        for name, (declared, gate) in modules.items():
            reference = re.compile(rf"\b{re.escape(name)}::")
            for index, line in enumerate(lines):
                if not reference.search(line):
                    continue
                stripped = line.strip()
                if stripped.startswith(("//", "///", "//!")):
                    continue
                # The declaration line itself, and the gated half of a split.
                if index + 1 == declared:
                    continue
                # The enclosing item's own gate, immediately above.
                if _gated_above(lines, index):
                    continue
                if _inside_platform_gate(lines, index) or _under_test_gate(lines, index):
                    continue
                problems.append(
                    f"{path.relative_to(ROOT)}:{index + 1}: refers to `{name}::`, "
                    f"which is declared under `{gate}` at line {declared}"
                )
    return problems


def main() -> int:
    problems: list[str] = []
    # `tests/` too: a UI test that calls a macOS-only function inside
    # `if available()` fails to compile on Windows just as a library would, and
    # that is how the 0.7.27 release broke the Windows build.
    paths = sorted(
        [
            *ROOT.glob("crates/*/src/**/*.rs"),
            *ROOT.glob("crates/*/tests/**/*.rs"),
        ]
    )
    problems.extend(unguarded_links(paths))
    problems.extend(ungated_module_references(paths))
    for path in paths:
        # UTF-8 explicitly: the sources carry Chinese comments, and Python on
        # Windows defaults to the locale code page (cp1252), which cannot decode
        # them — that crashed the Windows CI leg the first time this ran.
        lines = path.read_text(encoding="utf-8").splitlines()
        gated = gated_functions(lines)
        if not gated:
            continue
        for name, (definition_line, gate) in gated.items():
            for index, line in enumerate(lines):
                if index + 1 == definition_line or name not in line:
                    continue
                if not CALL.search(line):
                    continue
                if GATE.search(line):
                    continue
                # A `#[cfg]` block above the call is the correct shape; accept a
                # call that sits under the same gate within the previous 20 lines
                # of the enclosing block. This is deliberately loose: the point
                # is to catch the unguarded call, not to re-implement rustc.
                window = lines[max(0, index - 20) : index]
                if any(GATE.search(previous) for previous in window):
                    continue
                problems.append(
                    f"{path.relative_to(ROOT)}:{index + 1}: calls `{name}`, which is "
                    f"defined under `{gate}` at line {definition_line}"
                )
    if problems:
        print("cfg-gated functions called from ungated code:", file=sys.stderr)
        for problem in problems:
            print(f"  {problem}", file=sys.stderr)
        print(
            "\nWrap the call in `#[cfg(...)]` or give the gated function an "
            "ungated stub. `if cfg!(...)` still type-checks the call.",
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
