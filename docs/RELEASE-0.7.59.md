# SubText 0.7.59 发布说明

## 这一版：29 条命令之前一条测试都没有

50 条文本命令里，21 条有默认键位，29 条没有。

有默认键位的那 21 条，我在 0.7.57–0.7.58 用真实按键验到了 19 条。但**没有默认键位的
29 条**，只能用 Shortcuts 面板自己指定——这条路**一条测试都没有**。

## 它走的是另一段代码

`text_bindings_with_overrides` 有两个分支：

```rust
// 显式赋值（用户自定义）—— 之前零测试
for binding in TEXT_BINDINGS {
    let Some(keystroke) = overrides.get(binding.command) else { continue };
    KeyBinding::load(keystroke, ...)
}
// 默认键位 —— 0.7.57–0.7.58 覆盖
for binding in TEXT_BINDINGS {
    let defaults = binding.effective_defaults();
    ...
}
```

默认键位分支测了，不代表自定义分支对。如果显式赋值分支坏了，用户在面板里设了快捷键，
按下去什么也不发生，而所有默认键位的测试全绿。

## 新测试

`a_custom_text_shortcut_binds_and_runs`：

1. 给「Move Word Left」（无默认键位）设 `ctrl-alt-l`
2. `rebuild_menus()`——和 Shortcuts 面板做的事一样
3. 模拟按键，光标从 4 移到 0

反向验证：不设 override 时停在 4，测试失败。它真的在测 override 分支。

## 50 条命令两个方向都覆盖了

| 方向 | 覆盖 |
| --- | --- |
| 有默认键位的 21 条 | 19 条真实按键；剩 2 条翻页依赖视口 |
| 无默认键位的 29 条 | 自定义键位路径，一条代表 + 反向验证 |

## 验证

- `tools/check.sh --full` 全绿。
- 139 UI 测试（+1）/ 398 app / 493 core / 64 syntax。
