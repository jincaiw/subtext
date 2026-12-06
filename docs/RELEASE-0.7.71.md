# SubText 0.7.71 发布说明

## 这一版：CRLF 文档里的 ⌃K / ⌃E（编辑区对账第一轮）

上游 `EditorTextView+CursorMovement.swift` 有大量针对 AppKit CRLF 缺陷的自己实现：

| 上游方法 | 特殊处理 |
| --- | --- |
| `moveLeftAndModifySelection` 等 | 默认实现无法正确处理 CRLF（macOS 12 起） |
| `moveToEndOfParagraph` | 用 `lineContentsEndIndex`，停在行尾符之前 |
| `deleteToEndOfParagraph` | macOS 27 默认实现删不掉 CRLF，改走 `deleteToEndOfLine`（FB25382354） |
| `deleteToEndOfLine` | 反过来会连 CRLF 一起删，改走 `deleteToEndOfParagraph` |

## 实测的缺陷

在 `"abc\r\ndef\r\n"` 行首：

| 命令 | 期望 | 实际（修前） |
| --- | --- | --- |
| ⌃K | `"\r\ndef\r\n"`（留 CRLF） | `"\ndef\r\n"`（删了 `\r`，留孤立 `\n`） |
| ⌃E | 光标到 3（`abc` 之后） | 光标到行尾符之后 |

## 根因与修复

gpui-base 的 `paragraph_end_at` 用 `line_end_offset`，而它包含行尾符——CRLF 是两个字符。
上游的 `lineContentsEndIndex` 不含行尾符。

**fork 修复**：`jincaiw/gpui-kit` 分支 `fix/paragraph-end-crlf`（commit `017529e`）让
`paragraph_end_at` 排除尾部 `\r`/`\n`。这一个改动同时对齐了光标移动与删除两个语义。
pin 从 `7d1af4a` 升到 `017529e`。

## 反向验证

把 pin 改回旧值：

```
test ctrl_k_in_a_crlf_document_keeps_the_line_ending ... FAILED
  left: "\ndef\r\n"  right: "\r\ndef\r\n"
```

证明修复确实来自 fork 改动。

中途试过直接改 cargo 缓存里的 checkout 文件做反向验证——cargo 用内容哈希判定，不重新编译，
测试仍通过，那个方法是无效的。改用换 pin 才验成。

## 验证

- `tools/check.sh --full` 全绿。
- 矩阵：160 完整 / 23 等价 / 6 平台受限，共 189 行。
