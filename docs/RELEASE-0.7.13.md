# SubText 0.7.13 发布说明

发布日期：2026-12-03（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.13

本轮主题：**文本编辑命令 50/50 全部实现**，并把 ⌃A/⌃E 的语义修正到 AppKit 的
「段落（逻辑行）」而非「视觉行」。

## 新增

- **补齐最后 5 条文本编辑命令**：*Move Paragraph Backward/Forward Extending
  Selection*、*Move Page Up/Down Extending Selection*、*Delete to Beginning of
  Paragraph*、*Yank*。上游 `TextKeyBindingCommand` 的 50 条至此全部可用。
- **⌃Y 取回上一次 kill 的文本**（AppKit kill/yank 语义）：⌃K、⌃U 与
  `deleteToBeginningOfParagraph` 会把删掉的文本存进 kill 缓冲，⌃Y 放回；
  与系统剪贴板互不干扰。
- 默认键位逐条照抄上游 `shortcuts` 属性。上游大部分方向键命令（*Move to
  Left/Right End of Line*、词选择、行选择、全部 6 条滚动命令等）**没有**默认键
  ——AppKit 自己绑的——所以 Shortcuts 面板键列与上游一样留空。

## 修复

- **⌃A/⌃E 是段落命令，⌘←/⌘→ 才是视觉行**。此前两者都映射到 `MoveHome`/`MoveEnd`，
  软换行下 ⌃A 会先停在视觉行首，与 AppKit `moveToBeginningOfParagraph:` 不符。
  现在 ⌃A/⌃E 走新的段落动作（逻辑行首/尾），⌘←/⌘→ 仍是视觉行。
- 框架默认绑定按 AppKit 重新对齐：⌃A/⌃E 段落、⌃Y yank、⌥⇞/⌥⇟ 与 ⌥⇧⇞/⌥⇧⇟
  翻页与翻页选择。

## 依赖

- `gpui-base` 的 `[patch.crates-io]` 修订 `7d6aaa2d` → `96aadf0f`
  （`jincaiw/gpui-kit` 分支 `feat/text-commands-paragraph-yank`），新增：
  `MoveToBeginningOfParagraph`/`MoveToEndOfParagraph`/`MoveParagraphBackward`/
  `MoveParagraphForward` 及其选择变体、`SelectPageUp`/`SelectPageDown`、
  `DeleteToBeginningOfParagraph`、`Yank`（含 kill 缓冲）。
  已在 `docs/UPSTREAM-PRS.md` 记账，待向上游提 PR。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows
x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、379 lib、453 core、59 syntax、**104** UI 测试、
  clippy `-D warnings`、第三方声明。
- 新增 UI 测试：
  - `the_paragraph_commands_reach_the_paragraph_ends`：`aaa\nbbb` 里光标在第二段，
    ⌃A 停在 4（本段开头）而非 0，⌃E 停在 7（本段末尾）而非文档末尾。
  - `kill_then_yank_restores_the_killed_text`：`abc\ndef` 光标在 1，⌃K 后文本变
    `a\ndef`，⌃Y 复原为 `abc\ndef` 且光标落到 3。
- `tools/generate_menu.py` 重跑后 `menu.rs`/`keymap.rs` 与提交一致（文本命令已在
  独立手写模块，生成物不受影响）。
