# SubText 0.7.12 发布说明

发布日期：2026-12-03（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.12

## 新增

**文本编辑命令补齐到 45/50 条**（上游 `TextKeyBindingCommand` 全 50 条中）：

- *Move to Left/Right End of Line*（及其 Extending Selection 变体）
- *Move Left/Right Extending Selection*
- *Move to Beginning/End of Paragraph Extending Selection*
- *Delete to Beginning of Paragraph*
- 全部 6 条滚动命令：*Scroll Line Up/Down*、*Scroll Page Up/Down*、
  *Scroll to Beginning/End of Document*（移动视图、光标不动，走编辑器公开的滚动 API）
- *Transpose*（⌃T，经 `textops::transpose`，多字节安全）

Shortcuts 面板现按上游 5 个分类（Movement / Selection / Deletion / Editing /
Scrolling）分组显示。

## 重构

- **文本编辑命令表移入独立手写模块 `crates/subtext-app/src/text_commands.rs`。**
  `keymap.rs` 是 `tools/generate_menu.py` 的生成物（AGENTS §3），此前文本命令被手写在
  其中，重跑生成器会丢失——这是一个隐患。现已恢复 `keymap.rs` 为纯生成物：
  `TEXT_SHORTCUTS`/`TEXT_BINDINGS`/`TextAction`/`TextCategory`/
  `text_bindings_with_overrides` 及相关测试全部迁到 `text_commands.rs`。
  已实测重跑 `tools/generate_menu.py` 后 `keymap.rs`/`menu.rs` 与提交一致。

## 已知差异（记账，不阻塞）

- 余 5 条：`Yank`（需 kill ring）、`Move Paragraph Backward/Forward Extending
  Selection`、`Move Page Up/Down Extending Selection`。gpui-base 无对应动作，且不宜
  用错误动作冒充，见 `docs/PLAN.md` 缺口表。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows
x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、379 lib、453 core、59 syntax、102 UI 测试、clippy
  `-D warnings`、第三方声明。
- 新增测试：`textops::transpose` 4 条单元测试（多字节安全、行尾特例）；
  UI `transpose_swaps_the_characters_around_the_caret` 走 `dispatch` 验证接线；
  Shortcuts 面板 5 个分类标题 + 45 条命令逐行渲染。
- CI 与 Release **一次全绿**（Linux/Windows/macOS×2 + Check + Publish）；全部 **9 个**
  产物 digest 与 `SHA256SUMS` 逐一比对一致。
