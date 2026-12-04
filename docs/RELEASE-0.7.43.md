# SubText 0.7.43 发布说明

## 修复

**「打开 AppleScript 字典」的原因说错了。**

原来这条命令提示「AppleScript support does not exist on GPUI」——把责任推给了框架。
实测下来，这个说法是错的。

## 实测发现了什么

| 检查 | 结果 |
| --- | --- |
| gpui 的事件循环 | 非 headless 时调 `[NSApp run]`（只有 headless 才用 `CFRunLoopRun`），所以 Apple event 处理器**会被分发** |
| `NSAppleEventManager` 绑定 | objc2-foundation 0.3 已有，feature 可直接启用 |
| 给 bundle 加 `NSAppleScriptEnabled` + `OSAScriptingDefinition` + `.sdef` | AppleScript 报错从 `-1728`（找不到应用）变成 `-2753`（找到应用、命令未定义） |

`-2753` 是关键：它说明**连接层已经打通**，缺的只是事件处理器本身。

## 所以真正缺的是什么

上游 `CotEditor.sdef` 有 493 行、41 个元素：8 个类、23 条命令、31 个属性、5 个枚举、
2 个事件。而这 23 条命令的语义——大小写转换、排序、注释、引号、Unicode 规范化、跳转——
**在本项目里已经全部实现**。缺的是把它们接到 Apple event 上，以及「打开字典」的入口
（`orderFrontScriptingDictionary:` 在 macOS 26 上两个重载都不存在，但 Script Editor 仍在，
可以打开 `.sdef` 文件）。

结论：这是一项**可行但规模明确**的工作，不是能力缺口。功能矩阵里原先含糊的
「GPUI 无此能力」已替换为这份评估。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：157/181 完整（87%），等价 18，平台受限 5。
