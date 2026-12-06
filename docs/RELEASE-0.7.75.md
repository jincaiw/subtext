# SubText 0.7.75 发布说明

## 编辑区对账第五轮：CRLF 行尾的 ⌃K

0.7.71 修了「⌃K 在行首删到内容末尾」。这一轮补上另一半：**光标已经在内容末尾**时。

## 缺陷

`deleteToEndOfParagraph` 的兜底是「向后删一个字符」，而 CRLF 是两个字符——删掉 `\r`
留下孤立的 `\n`。

实测 `"abc\r\ndef\r\n"`、光标在 3、⌃K：

| | 结果 |
| --- | --- |
| 修复前 | `"abc\ndef\r\n"` |
| 应为 | `"abcdef\r\n"` |

## 上游怎么做

同一个 AppKit 缺陷（macOS 27，FB25382354），上游用另一条调用绕开：

```swift
if … lineContentsEndIndex(at: location) == location, self.isCRLFLine(at: location) {
    return super.deleteToEndOfLine(sender)
}
```

## 修复

fork `jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `ba51fd6`：把删除范围收进
`paragraph_tail_for_deletion` —— 内容还有剩余就删到内容末尾，已经到末尾就删**下一个字素簇**
（CRLF 是一个簇，两个字节一起走）。

删除和写入 kill buffer 共用同一个范围。按 ⌃Y 可以完整恢复刚删掉的 CRLF。

## 验证

- `ctrl_k_at_a_crlf_line_end_takes_the_whole_ending`：⌃K 后断言文档，再 ⌃Y 断言 CRLF 完整恢复
- 反向验证：pin 回 `060dbc0`，失败（`left: "abc\ndef\r\n"`）
- 三条 ⌃K 相关测试通过，覆盖 CRLF 行首删除、CRLF 行末删除与恢复，以及 LF 行内删除与恢复
- `tools/check.sh --full` 全绿
