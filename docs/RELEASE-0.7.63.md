# SubText 0.7.63 发布说明

## 这一版：把「做不到」的证据写实

功能矩阵里「语法检查」这一项原笔记只说「这台机器的系统 API 返回 0/12」——读起来像可能是
环境没配好，换个机器就行了。

这一轮补上第二重、更根本的限制。

## 两重限制

1. **系统 API 在这台机器上不产出结果**：`checkGrammarOfString:` 对明显语法错误的句子 × 4
   种语言全部返回 `NSNotFound`（实测 0/20，重测 0/12）；`checkString:` 带 Grammar 类型也
   返回 0 条。
2. **文本引擎没有语法面板**：SDK 要求客户端自己把 `details` 某一条呈现出来并调
   `updateSpellingPanelWithGrammarString:detail:`。

对照 gpui-base 源码：它唯一的 "grammar" 是**代码语言的 grammar**（语法高亮），没有自然语言
语法检查 API，也没有语法面板。

## 为什么拼写检查能补、语法检查不行

拼写检查能靠 `NSSpellChecker` + 自绘波浪线在应用层补上（见 `spelling.rs`）——波浪线是
gpui-base 的文本装饰层就能画的。

语法检查没有等价路径：它需要一个面板呈现 `details`，而文本引擎没有那个面板。

**两重限制叠加**：API 不产出结果，即便产出了也没地方呈现。这一项是真限制，不是没做。

## 顺带复核

50 条文本命令的 dispatch 里没有一条走 notice-only。只有 3 个菜单命令是已知的说明式响应
（`ToggleGrammarChecking`、`MakeLayoutOrientationVertical`、`OpenAppleScriptDictionary`），
且都在 `menu_contract` 守着。

## 验证

- `tools/check.sh --full` 全绿。
- 399 app / 493 core / 64 syntax / 141 UI。
