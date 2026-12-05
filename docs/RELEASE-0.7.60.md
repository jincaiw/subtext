# SubText 0.7.60 发布说明

## 这一版：一次自我更正

我一开始以为 `TEXT_SHORTCUTS`（Shortcuts 面板的行）与 `TEXT_BINDINGS`（真正执行的绑定）
之间没有守卫，少一行会静默消失。

**错了。** 已经有 `the_text_table_matches_the_text_bindings` 覆盖完整性：

- 每一行都有一个对应的绑定
- 每一个绑定都有一行

我 grep 时用了 `TEXT_SHORTCUTS.len` 这种模式，没找到它，就下了「没有守卫」的结论。

## 保留的

把新测试改成它实际多做的事：`the_shortcuts_table_keeps_the_binding_order`——只查**顺序**
一致。完整性不重复测。

顺序值一点：面板按 `TEXT_SHORTCUTS` 的顺序读，上游按 `TEXT_BINDINGS` 的顺序声明命令，
两者错位会让面板的排列偏离上游。这是原测试不查的一项。

## 顺带扫描其它功能区

把「写了但没接上」的检查推广出去：

| 检查 | 结果 |
| --- | --- |
| 177 个注册动作是否有 dispatch 分支 | 全有 |
| dispatch 有分支但从不注册 | 0（除 WriteToConsole） |
| 3 个无测试的设置按钮是否有处理器 | 都有 |

`WriteToConsole` 是唯一没有菜单绑定的 dispatch 分支——AppleScript sink 调用它，有意例外。

## 教训

「我认为没有守卫」和「没有守卫」是两回事。这次 grep 模式没匹配到已有的测试，就当成
缺失。**在宣布一个东西不存在之前，先确认自己找的方法能找得到它**——否则会写一条重复的
测试，还配一段假的说明。

## 验证

- `tools/check.sh --full` 全绿。
- 399 app 测试（+1，顺序守卫）/ 493 core / 64 syntax / 139 UI。
