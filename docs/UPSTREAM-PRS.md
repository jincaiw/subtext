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
`c15ba5ff…`. The branch is exactly v0.11.0 plus the four changes SubText uses; #4268 is
additive and not yet consumed, so it is not in the branch.

A consolidated tracking issue for a maintainer decision is open: https://github.com/longbridge/gpui-kit/issues/4252

## Switch-back plan

When the PRs are merged and a gpui-kit release carries them:

1. Drop the `[patch.crates-io]` section and bump the `gpui-kit` dependency to that release.
2. Keep the app-side wiring (`set_indent_with_tab`, `WrappingIndent::Hanging`,
   `line_number_width`, `index_for_mouse_position`); it is already exercised by tests.
3. Re-run `tools/check.sh --full` and publish a maintenance release.
