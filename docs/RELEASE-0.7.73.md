# SubText 0.7.73 发布说明

## 编辑区对账第三轮：软换行下的上下移动

## 两边做法不同，行为一致

**上游**：`moveUp`/`moveDown` 在多插入点时自己实现，用 `upperInsertionLocation` /
`lowerInsertionLocation` —— 拿字形的边界矩形、向上或向下偏移一个点，再反查字符索引。
注释写明「This API requires TextKit 1」，是纯几何做法。

**gpui-base**：`move_vertical` 用 `column_anchor` / `preferred_column` 记住列。

## 实测确认

320px 窗口里 `"word "` 重复 60 次，一行折成 23 字符宽的视觉行：

| | 值 |
| --- | --- |
| 起始光标 | 6 |
| 按 ↓ 之后 | 29 |
| 前进 | 23（正好一个视觉行） |
| `6 % 23` / `29 % 23` | 6 / 6 —— 列保持 |

新增测试 `down_keeps_the_visual_column_across_a_soft_wrap`。

## 一次断言写错

我最初用 `% 5`（词长）判断列是否保持，测出 `(1, 4)` 就判失败。

实际折行宽度是 23 字符，用 `% 23` 才对——`(6, 6)`。

**问题在我的断言用了错的模数，不是实现有问题。** 如果当时不多想，可能会去"修"一个正确的实现。

## 验证

- `tools/check.sh --full` 全绿。
- 144 UI 测试（+1）/ 494 core / 401 app / 64 syntax。
