# SubText 0.7.24 发布说明

## 新增

- **拼写检查**（Edit ▸ Spelling ▸ Check Spelling）现在真的会检查文本。它读系统词典（macOS 的 `NSSpellChecker`），有选区就查选区、没有就查全文，命中的词用**红色波浪下划线**画在语法颜色之上——和 CotEditor 交给 `NSTextView` 画出来的一样。
- **连续拼写检查**（Check spelling while typing）开关：编辑后重新检查，关掉时清除下划线。
- 与平台无关的部分放在 `subtext_core::spelling`：查哪段文本、报告范围如何清洗与排序、字符边界与选区边缘如何处理。这些都有单元测试，因此即使没有词典也能验证。
- Windows 与 Linux 没有系统词典，命令保留并在状态栏说明原因，而不是静默无操作。

## 说明

- 语法检查仍为平台受限：`NSSpellChecker.checkGrammarOfString:` 存在，但语法结果是结构化的 `NSGrammarDetail`，需要一个「语法与拼写」面板来呈现，该面板尚未实现。
- 自动拼写纠正仍为平台受限：它依赖系统在输入时改写，GPUI 输入层没有这个钩子。

## 验证

- `tools/check.sh --full` 全绿。
- 新增 5 条 core 单测（选区/全文、越界与部分重叠、清洗与排序、非字符边界、光标命中）。
- 新增 2 条 app 单测，其中一条在本机实测系统词典确实报出 `mispeled` / `wrod` 并给出 `misspelled` 建议。
- 新增 1 条 UI 回归测试：命令通过真实菜单动作查出两处拼写错误，开关状态与下划线清除都验证。
