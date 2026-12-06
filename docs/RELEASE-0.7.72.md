# SubText 0.7.72 发布说明

## 编辑区对账第二轮：词边界与 transpose

## 词边界：已对齐

上游不用 AppKit 的词移动——默认实现「不停在 `.` 和 `:` 这类标点」（2019-06），所以它自己
定义了 `additionalWordSeparators = ".,:"`。

gpui-base 的 `trim_word_delimiter` 有同样的 `DELIMITERS: ['.', ',', ':']`，且已有 UI 测试
覆盖 `0 → 3 → 4 → 7` 的停靠序列。

**我这一轮先写了一条重复测试，期望值还写错了**（以为是 `3, 7, 11`，实际是 `3, 4, 7`）——
已有那条是对的。删掉了。

## transpose：补了两条规格覆盖

上游同样不调 super，为规避 CRLF 缺陷（macOS 27）。规格在
`StringTransposeTests.swift`，5 个精确用例。SubText 原有 4 条测试，缺 2 个：

| 上游用例 | 之前 | 现在 |
| --- | --- | --- |
| `transposeKeepingCRLF`（`"ab\r\ncd"` 在 CRLF 前转置） | 无覆盖 | 新增，**通过** |
| `transposeWithOverlappingSwap`（`"b😀"`，emoji 整体） | 无覆盖 | 新增，**通过** |

两个都通过——CRLF 不被拆开，emoji 整体交换。**这两条是补规格覆盖，不是修 bug。**

## 一个索引单位的坑

上游 `NSRange` 用 UTF-16 偏移，本 crate 用字节偏移。`"b😀"` 的文档末尾：

- 上游：3（`b` = 1 个 UTF-16 单元，emoji = 2）
- 这里：5（`b` = 1 字节，emoji = 4）

照抄上游数字会写出一个假的失败测试。我第一次写成 3，测试报「无变化」，看着像 bug，
其实是索引单位不同。

**照抄上游测试用例时，先换算索引单位。**

## 验证

- `tools/check.sh --full` 全绿。
- 494 core 测试（+2）/ 401 app / 64 syntax / 143 UI。
