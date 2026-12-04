# SubText 0.7.56 发布说明

## 这一版：发现旧测试是盲的

0.7.54 修了 7 条文本命令的 action 注册。上一版（0.7.55）加了两个端到端测试。

这一版发现：**一个早就存在的滚动测试，从结构上就抓不到那个 bug。**

## 证据

`text_scroll_commands_move_view_without_moving_caret` 一直这样调用：

```rust
workspace.dispatch("ScrollLineUp", window, cx)   // 直接调 dispatch
```

它跳过了 `bridge.rs` 的 `on_action` 注册层——而 0.7.54 的 bug 正在那一层。

反向验证：删掉 `ScrollLineDown` 的注册后跑两个测试：

| 测试 | 调用方式 | 结果 |
| --- | --- | --- |
| 旧：`text_scroll_commands_move_view_without_moving_caret` | `workspace.dispatch(...)` | **通过** |
| 新：`scroll_commands_move_the_editor` | `cx.dispatch_action(...)` | **失败**（`-0 → -0`） |

旧测试对那个 bug 是盲的。这不是它写得差——它测的是 dispatch 的逻辑，
而 bug 在 dispatch 之上。

## 新增的测试

`scroll_commands_move_the_editor`：200 行文档，派发 `ScrollLineDown` 断言 offset 变负、
`ScrollToEndOfDocument` 不回升、`ScrollToBeginningOfDocument` 回零。

6 条滚动命令走 `scroll_editor`，是 Transpose 测试碰不到的路径。

## 两条测试都要有

- `workspace.dispatch(name)` 测 dispatch 里的逻辑
- `cx.dispatch_action(Action)` 测「按键 → action → 注册 → dispatch」这条完整接线

一层不能替代另一层。已写进 AGENTS 测试约定。

## 顺带复核

| 项 | 结果 |
| --- | --- |
| 167 个菜单动作 → dispatch 分支 | 全有（含 `\|` 多名字形式） |
| 菜单链路守卫 | 已有三条测试，无缺口 |
| 185 个 action 是否都用到 | 全用到，无死代码 |

**菜单没有这类缺口，因为它有守卫**（`every_menu_action_is_bound_to_a_name` 等）。
缺口只在**快捷键**这条不走菜单的路径上——所以补的守卫也落在那一层。

## 验证

- `tools/check.sh --full` 全绿。
- 133 UI 测试（+1）/ 398 app / 493 core / 64 syntax。
