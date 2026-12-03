# SubText 0.7.14 发布说明

发布日期：2026-12-03（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.14

## 新增

- **查找高级文本匹配选项**：*Distinguish characters strictly*、*Ignore diacritical marks*、
  *Ignore width differences* 现可用。默认匹配兼容规范等价字符；变音符开关移除组合标记；
  全半角只折叠 East Asian width 字符，不折叠连字、上标等其他兼容字符。命中位置映射回原文
  grapheme 范围，查找、查找全部与替换继续作用于原文。正则模式不受这三项文本选项影响。
- **⌘单击添加或移除插入点**：保留已存在的光标，再次单击已存在的位置移除它；macOS 使用
  Command，Windows/Linux 使用 Control。正常拖动仍延续原来的选择行为。

## 修复

- **URL Encode/Decode 对齐 CotEditor 7.2**：合法 `%XX` 序列不再二次编码，坏 UTF-8 编码序列
  周围仍正常编码；URL 解码遇到无效 `%` 序列或无效 UTF-8 时整段保持原样。编码用例逐条移植
  上游 `StringURLEncodeTests.encode` 的 11 条断言。
- **`Delete to End of Paragraph` 跨软换行删除到逻辑段落尾**：此前复用视觉行删除动作，光标在
  自动换行中间时只删到屏幕行尾。gpui-base 新增独立 `DeleteToEndOfParagraph`，⌃K 绑定到段落
  尾删除并写入 kill buffer，⌃Y 可取回。
- **滚动命令方向修正**：GPUI 编辑器以非正数表示纵向偏移；*Scroll Up* 向 0 移动，*Scroll Down*
  变得更负，*Scroll to End* 到达文档底部。滚动命令不移动插入点。

## 依赖

- `gpui-base` 的 `[patch.crates-io]` pin 更新至 `jincaiw/gpui-kit` 提交
  `4f5572e1`（分支 `feat/text-commands-paragraph-yank`）。包含 paragraph/page 文本动作、kill/yank、
  段落尾删除与平台修饰键单击光标切换；见 `docs/UPSTREAM-PRS.md`。

## 已知差异

- 查找的 *Use Unicode word boundaries*（TR#29）仍禁用；regex `\b` 与 TR#29 不是同一规则。
- 文件被其他应用修改时目前保存时检查，尚未做到上游的实时文件监听；见功能矩阵。
- AppKit 专属的打印、语音、系统拼写等能力仍按功能矩阵标为平台差异。

## 验证

- `tools/check.sh` 全绿：fmt、379 app 单元测试、458 core、59 syntax、7 theme、109 UI 测试、
  clippy `-D warnings`、第三方声明核对。
- 新增 UI 行为测试：⌘单击插入点；软换行段落尾删除；滚动方向且光标不动；查找高级匹配开关可用。
- gpui-base 的 `test_multi_cursor_command_click_toggles_an_insertion_point` 单测通过（macOS）。
- GitHub CI（47019213019）与 Release（47019231622）通过。已下载 `SHA256SUMS`，其 SHA-256 与 GitHub 记录一致，表内 9 个二进制产物的摘要也逐项与 GitHub 记录一致。
