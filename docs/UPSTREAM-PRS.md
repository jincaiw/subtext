# Upstream gpui-kit work (temporary fork integration)

SubText currently patches `gpui-base` to a fork integration branch while five PRs await a
maintainer decision:

| PR | Purpose |
| --- | --- |
| [longbridge/gpui-kit#4241](https://github.com/longbridge/gpui-kit/pull/4241) | `InputBaseState::indent_with_tab` / `set_indent_with_tab` (Tab inserts a literal tab) |
| [longbridge/gpui-kit#4242](https://github.com/longbridge/gpui-kit/pull/4242) | expose `index_for_mouse_position` (pointer→offset) |
| [longbridge/gpui-kit#4243](https://github.com/longbridge/gpui-kit/pull/4243) | expose `line_number_width` (gutter width) |
| [longbridge/gpui-kit#4248](https://github.com/longbridge/gpui-kit/pull/4248) | `WrappingIndent::Hanging(columns)` (fixed hanging indent) |
| [longbridge/gpui-kit#4268](https://github.com/longbridge/gpui-kit/pull/4268) | expose `DisplayMap::offset_to_display_row` / `display_row_column_to_offset` (offset ↔ visual row) |

`Cargo.toml` pins `gpui-base` to `jincaiw/gpui-kit` branch `integration/v0.11-all` at commit
`8debd317…`. The branch is exactly v0.11.0 plus all five changes; SubText consumes four of them
directly (Tab mode, pointer→offset, gutter width, hanging indent) and the fifth through
`select_column`, which now walks the display map's visual rows.

A consolidated tracking issue for a maintainer decision is open: https://github.com/longbridge/gpui-kit/issues/4252

## Status (recorded, not a blocker)

All five are `OPEN`, `mergeable: MERGEABLE`, `mergeStateStatus: BLOCKED` — blocked only because they
await CI and a maintainer's review, not because a reviewer asked for a change. huacnlee's review on
each is a correctness note ("the diff is right", "small and tested") that ends by deferring the
decision; no review has requested a change. The tracking issue carries the same five.

Whether they land does not gate SubText: all five are wired and exercised by tests, and they ride
the fork through the `[patch.crates-io]` pin below. What landing buys is the switch-back plan.

## Three-platform CI

`.github/workflows/ci.yml` runs the same gates on `macos-latest`, `ubuntu-22.04` and
`windows-latest`: `cargo test --workspace`, the UI integration suite, and
`cargo clippy --all-targets -D warnings`. `cargo fmt --check` and the notices check run on macOS
only, because they read the same bytes everywhere. The Linux leg installs the X11/Wayland
development packages `gpui-pre` links against.

This is what the platform blockers were worth checking against. The first all-green run of the
Windows and Linux legs found two warnings on code paths that only exist off macOS — a `rtf` binding
that no non-macOS writer reads, and a `return` inside a `#[cfg]` block — both now fixed. `release.yml`
still builds the artifacts; CI is the gate.


## Local gpui-base commits

Beyond the five upstream PRs, the fork branch carries these SubText behavior
commits, all included in the current pin:

| Commit | Purpose |
| --- | --- |
| `7d6aaa2d` (`feat/word-word-delimiters`) | Word boundaries also split on `.` `,` `:`; shared boundary functions preserve multi-cursor movement/selection/deletion |
| `96aadf0f` (`feat/text-commands-paragraph-yank`) | Logical paragraph movement/selection/deletion, page selection, and AppKit kill buffer + `Yank` |
| `9132a01b` | Add `DeleteToEndOfParagraph`, distinct from visual-line deletion and kill-aware |
| `4e678b82` | `EditorState::toggle_selection` and un-dragged platform-modifier click adds/removes a cursor; preserves normal drag behavior |
| `4f5572e1` | Restrict modifier behavior to Command on macOS / Control elsewhere; fix an ambiguous empty vector in a fork unit test |
| `a1832df4` (`feat/text-substitutions-smart-insert-delete`) | AppKit-style automatic quote/dash/period substitution on the interactive typing path only, and smart insert/delete for word-granularity copy/paste and deletion |

`Cargo.toml` pins `gpui-base` to `a1832df4`. These local behavior changes
should be proposed upstream with their regression tests after the integration
branch's five PRs are resolved.

## Switch-back plan

When the PRs are merged and a gpui-kit release carries them:

1. Drop the `[patch.crates-io]` section and bump the `gpui-kit` dependency to that release.
2. Keep the app-side wiring (`set_indent_with_tab`, `WrappingIndent::Hanging`,
   `line_number_width`, `index_for_mouse_position`); it is already exercised by tests.
3. Re-run `tools/check.sh --full` and publish a maintenance release.
