# SubText 0.7.54 发布说明

## 修复：7 条文本命令的快捷键按下去没有反应

功能矩阵里「50 条文本命令全部实现」这句话是错的。准确说法是：**50 条命令都实现了，
但其中 7 条的快捷键路径是断的。**

| 命令 | 快捷键 |
| --- | --- |
| Transpose | ⌃T |
| Scroll Line Up / Down | — |
| Scroll Page Up / Down | — |
| Scroll to Beginning / End of Document | — |

## 断在哪里

三个部分都在：

1. `text_commands.rs` 绑了快捷键
2. `dispatch.rs` 有实现
3. `actions.rs` 有 action 类型

**缺的是第四部分**：`bridge.rs` 里的 `on_action` 注册。没有它，快捷键绑在一个没人监听
的 action 上——按 ⌃T 什么也不发生。

这不是「少写了一个 match 分支」，是两半都写好了、中间那根线没接。

菜单路径是通的（菜单走 `dispatch`），所以从菜单点「Transpose」是有效的。断的只是快捷键。

## 守卫

`every_custom_text_action_is_registered`：把 `text_commands` 里映射到
`crate::actions::text::*` 的每个变体，拿去 `bridge.rs` 找对应的 `on_action` 注册。

反向验证过——删掉 `Transpose` 那条注册：

```
these text actions are bound but never registered, so their chords do nothing:
["Transpose → actions::text::Transpose"]
```

它还断言至少扫到 7 个。**一个永远扫到零个的检查器会「通过」所有情况**，所以扫描本身
也要有下界。

## 怎么发现的

不是读代码发现的，是问了一个问题：**50 条命令都真的能执行吗？**

之前几轮一直在核对「表里的命令名和上游是否一致」——那个有测试守着，一直是对的。
却没核对过「这些命令是否接上了线」。名字对、顺序对、默认键位对，全对，然后按下去
没反应。

## 验证

- `tools/check.sh --full` 全绿。
- 398 app 测试（+1 守卫）/ 493 core / 64 syntax / 130 UI。
