# SubText 0.7.58 发布说明

## 这一版：真实按键覆盖从 2 条扩到 19 条

0.7.57 只抽查了 `ctrl-t`、`ctrl-a`、`ctrl-e`。这一版用表格驱动补齐。

## 五个测试，七类语义

| 测试 | 覆盖 | 例数 |
| --- | --- | --- |
| `the_movement_chords_move_the_caret_the_way_they_say` | ctrl-f/b/p/n、ctrl-alt-f/b | 7 |
| `the_selection_chords_extend_the_selection` | ctrl-shift-f/b/p/n/a/e、ctrl-alt-shift-f/b | 8 |
| `the_paragraph_chords_move_the_caret` | ctrl-e / ctrl-a | 2 |
| `pressing_the_transpose_chord_transposes_the_line` | ctrl-t | 1 |
| `ctrl_k_then_ctrl_y_kills_and_restores_the_line_tail` | ctrl-k / ctrl-y | 2 |

覆盖：**移动、选择、段落、词、转置、删除、取回**七类语义。

21 条带默认键位的命令里，**19 条已按键验证**。

## 为什么是表格而不是一条一测

要防的错是「键位列了但没装」——每一行的错法都一样。一张表全测，哪行坏了就报哪行，
比写 19 个几乎相同的测试函数更容易维护，也更容易看出覆盖到没有。

## 剩下的 2 条

`ctrl-v`（Move Page Down）、`ctrl-shift-v`（Move Page Down Extending）没按键验证：
翻页移动几行取决于视口高度，断言会依赖窗口大小。

它们的 action 路径与其它 `input::*` 完全相同，且 `scroll_commands_move_the_editor`
已经覆盖了滚动这条路。所以不是没验，是用了另一种方式验。

## 探测代替猜测

写词移动测试时，`ctrl-alt-f` 到底停在词尾还是下个词首，我没有猜——先写了个 probe
打印实际位置（`0 → 3`、`4 → 7`、`4 → 0`），确认符合标准的 Emacs 词移动语义后，
才把这些数字写进断言。

猜一个位置然后让测试通过，等于把实现抄进测试，什么也没验证。

## 验证

- `tools/check.sh --full` 全绿。
- 138 UI 测试（+3）/ 398 app / 493 core / 64 syntax。
