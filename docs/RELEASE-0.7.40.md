# SubText 0.7.40 发布说明

## 修复

- **「编码（重新解释）」错记为等价实现。** 矩阵说「能力在，但没有入口」，实际上入口
  是状态栏的编码选择器——选中后询问「转换还是重新解释」，与上游同一个门。已改为 ✅。

  补了一条端到端测试：同一份 Shift-JIS 字节先以 Latin-1 误读成乱码，再以 Shift-JIS
  重解释恢复成「日本語」，并断言**磁盘字节未变**——重新解释不是转换。

## 核实：两项平台受限的实测证据

之前矩阵对这两项只写了「需要面板」「无此能力」，读者无法判断是真做不到还是没做。
这一版把探测结果写进去：

- **语法检查**：这台 macOS 的语法检查**不产出结果**。
  `checkGrammarOfString:` 对 5 个明显语法错误的句子 × 4 种语言（en / en_US / de / fr）
  全部返回 `NSNotFound`（0/20 命中）；`checkString:` 带 `NSTextCheckingTypeGrammar`
  也返回 0 条。词典本身有 44 种语言，语言已设为 `en`，所以不是配置问题。
  SDK 注释还要求客户端自己把 `details` 里的某一条呈现出来并调
  `updateSpellingPanelWithGrammarString:detail:`，即需要一个语法面板。

- **AppleScript 字典**：上游用 `orderFrontScriptingDictionary:` 打开 app bundle 里的
  `.sdef`。该 selector 在 macOS 26 上**已不存在**（`respondsToSelector` 返回 0），
  SubText.app 也没有 `.sdef`。要支持得先定义整套脚本对象模型（文档、选区、文本），
  是 bundle 级能力，不是应用层开关。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：157/181 完整（87%），等价 17，平台受限 7。
