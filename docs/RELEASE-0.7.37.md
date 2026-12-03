# SubText 0.7.37 发布说明

## 新增

- **书写方向（LTR / RTL）真正生效。** 上游设 `NSTextView.baseWritingDirection`，
  它决定每个段落从哪一边开始——即使段落里的字符读起来是另一个方向，英文句子在
  从右到左的文档里仍然从右边起排。

  gpui-base fork 新增 `BaseWritingDirection`（`Natural` / `LeftToRight` /
  `RightToLeft`）与 `set_base_writing_direction`，`LineLayout::start_align` 接受它。
  `Natural` 仍是默认值，即按首个强字符推断（UAX #9 P2/P3），所以没设方向的调用方
  行为完全不变。pin 升到 `7d1af4a5`。

- **四个替换开关与两个面板命令落地**（之前只是「平台受限」提示）：

  | 命令 | 现在的行为 |
  | --- | --- |
  | Smart Quotes / Smart Dashes | 写设置并推送到每个窗格，打字时按上下文替换 |
  | Text Replacement | 同上 |
  | Smart Insert Delete | 同上；删除时按 AppKit 语义跨过词周空白 |
  | Show Substitutions | 打开设置里的 Edit 面板——同一批开关的另一个入口 |
  | Show Fonts | 打开设置里的 Appearance 面板——AppKit 字体面板写的就是那两个字族/字号字段 |

- 平台受限项从 13 项降到 5 项。

## 验证

- `tools/check.sh --full` 全绿。
- fork 侧新增 `an_explicit_direction_overrides_the_content`：显式方向覆盖内容推断，
  包括全是弱字符（`12 !`）这种推断必然猜错的段落。
- SubText 侧新增 `the_writing_direction_commands_reach_the_editor`（设置与编辑器两侧
  都断言）与 `the_substitution_switches_flip_their_mode_option`（四个开关互不影响）。
