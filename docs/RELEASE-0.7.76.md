# SubText 0.7.76 发布说明

## 编辑区对账第六轮：视觉行尾删除

## 缺陷

上游 `deleteToEndOfLine` 有一条反方向的 CRLF 特判（2026-11，macOS 27）：

> 默认实现在视觉行尾是 CRLF 时把 CRLF 也删掉；这种情况改走 `deleteToEndOfParagraph`。

SubText 没有这一步。在 `"abc\r\ndef\r\n"` 中把光标放在 1、用自定义键位触发
`Delete to End of Line`：

| | 结果 |
| --- | --- |
| 修复前 | `"a\ndef\r\n"`（删了 `bc\r`，留孤立 `\n`） |
| 应为 | `"a\r\ndef\r\n"` |

## 修复

fork `jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `9f1aba3`：新增
`visual_line_tail_for_deletion`，当视觉行尾越过内容末尾且该处是 CRLF 时改用内容末尾。

删除和写入 kill buffer 共用这个函数，所以 ⌃Y 只恢复被删的内容，不会带上换行符。

## 验证

- `delete_to_end_of_line_stops_before_a_crlf_ending`：光标在行内与行尾（CRLF 之前）两种位置，删除后断言文档，再 ⌃Y 断言恢复
- 反向验证：pin 回 `ba51fd6`，行内情形失败（`left: "a\ndef\r\n"`）
- `tools/check.sh --full` 全绿
