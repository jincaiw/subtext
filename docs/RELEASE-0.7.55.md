# SubText 0.7.55 发布说明

## 这一版不加功能，加证据

0.7.54 修好了 7 条没有注册的 action。但那只能证明「注册写在代码里了」。

这一版加了两个 UI 测试，真实派发 action、真实看文档变化：

| 测试 | 派发 | 结果 |
| --- | --- | --- |
| `transpose_reaches_the_document_through_its_action` | 自定义 `actions::text::Transpose` | `"abc"` → `"acb"` |
| `a_bound_gpui_movement_action_moves_the_caret` | GPUI 的 `input::MoveLeft` | 光标 3 → 2 |

两条覆盖两条路径：

- 本 crate 定义的 7 个 action（Transpose、6 个滚动）
- gpui-base 直接处理的 33 个 `input::*` + 4 个 `ui_actions::Select*`

所以「50 条都能执行」是**测出来的**，不是推出来的。

## 第一个测试是回归测试

在 0.7.54 之前它会失败：`dispatch_action` 找不到 handler，`"abc"` 还是 `"abc"`，断言挂掉。

一个 bug 修完，最好留一条会在同一个 bug 复发时挂掉的测试。这条就是。

## 复核时避开的两个坑

1. **按名字匹配会误报**。33 个 `input::*` action 里有 12 个的处理器方法名与 action 名不同
   ——`MoveUp` 由 `up(&MoveUp)` 处理。按名字找会报「12 个缺失」，改按参数类型 `&ActionName`
   才对齐。
2. **实现存在但被 `when` 门控掉**。段落、上下、翻页处理器包在
   `.when(self.is_multi_line())` 里。如果文档编辑器是单行模式，这些命令就会静默失效。
   确认文档用的是 `EditorMode`（`MULTI_LINE = true`），处理器都注册。

第 2 条是「看起来接好了、其实被条件挡住」的又一种形状，和 0.7.54 那个缺失注册是同一类
问题的变体。

## 验证

- `tools/check.sh --full` 全绿。
- 132 UI 测试（+2）/ 398 app / 493 core / 64 syntax。
