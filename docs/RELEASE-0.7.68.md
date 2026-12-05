# SubText 0.7.68 发布说明

## 这一版：设置面板对账第二轮——5 个维度，无缺口

上一轮查默认值（发现并修复 11 项错误）。这一轮把剩下的维度补齐。

| 维度 | 范围 | 结论 |
| --- | --- | --- |
| 非标量默认值 | 字符串 / 枚举 / 数字 | 全部一致或等价 |
| 取值范围与步长 | 6 个带约束的设置 | 全部一致 |
| 设置项依赖关系 | 2 处子开关随主开关禁用 | 全部已实现 |
| 控件顺序 | Edit 面板 11 项 | 逐项同序 |
| 分组标签 | 10 个标签 | 逐字一致 |

## 非标量默认值：等价，不是缺失

| 上游 | SubText | 语义 |
| --- | --- | --- |
| `syntax: "Plain Text"` | `default_syntax: None` → `plain_text()` | 等价 |
| `documentAppearance: .default` | `DocumentAppearance::System` | 等价 |
| `windowTabbing: -1` | `WindowTabbing::RespectSystem` | 等价 |
| `encoding: utf8` | `TextEncoding::UTF8` | 一致 |
| `remoteEditingPort: 52698` | `52698` | 一致 |
| `theme: "Anura"` | `default_theme()` 找 `Anura` | 一致 |

## 范围约束

| 设置 | 上游 | SubText |
| --- | --- | --- |
| `tabWidth` | 1...99 | `max(1)` / `min(99)` |
| `lineHeight` | 0.1...10 | `clamp(0.1, 10.0)` |
| `selectionInstanceHighlightDelay` | 0...10 步长 0.25 | 同 |
| `pageGuideColumn` | 1...999 | `max(1)` / `min(999)` |
| `hangingIndentWidth` | 0...99 | `max(0.0)` / `min(99.0)` |
| `overscrollRate` | 0...1 步长 0.1 | 同 |

## 依赖关系

上游两处 `.disabled(!主开关)`：

- `trimsWhitespaceOnlyLines` 随 `autoTrimsTrailingWhitespace`
- `selectionInstanceHighlightDelay` 随 `highlightSelectionInstance`

SubText 用 `child_switch` 的第 4 个参数与 `stepper_when` 的第 3 个参数实现。

## 结论

设置面板的**结构、默认值、范围、依赖、顺序、标签**六个维度全部对账完毕。

这一轮没有修任何东西——它的产出是「确认没有缺口」。这也是目标的一部分：把「我认为对」
变成「我逐项核对过」。

## 验证

- `tools/check.sh --full` 全绿。
- 400 app / 493 core / 64 syntax / 141 UI。
