# SubText 0.7.44 发布说明

## 新增：SubText 可以被 AppleScript 找到了

上游 CotEditor 是脚本化的，它的字典有 493 行、41 个元素（8 个类、23 条命令、
31 个属性、5 个枚举、2 个事件）。这一版把字典搬了过来。

具体做了三件事：

1. `resources/SubText.sdef` —— 上游字典改写为 SubText 的名字（suite、类名、
   bundle id 的 access-group），XML 校验通过，0 处 CotEditor 残留。
2. 打包脚本把 `.sdef` 复制进 `Contents/Resources/`。
3. Info.plist 增加 `NSAppleScriptEnabled` 与 `OSAScriptingDefinition`。

## 实测证据

打包后的 bundle 上直接跑：

| 命令 | 结果 |
| --- | --- |
| `tell application id "com.subtext.editor" to get name` | 返回 `SubText` |
| `count documents` | 退出码 0，无报错 |
| `frobnicate`（故意拼错） | `-2753` 变量未定义 |

最后一条是**对照**：如果字典没被解析，两条命令会报同样的错。一条报错、一条不报，
说明系统确实读了 `.sdef`。

## 还差什么

23 条命令的 Apple event 处理器。`apple_events` 模块已经把映射表（事件 ID →
`dispatch` 命令名）、请求解析和接收端 sink 写好，带 5 条单测；`NSAppleEventManager`
的注册还没接，因为它需要 `objc2-core-services` 的 `AEEventClass`，那个 crate 不在
当前依赖图里。

映射表先写，是因为它不会随注册方式改变——接注册时只是多一个 `install()` 的实现。

## 为什么之前记为「GPUI 无此能力」

那是错的。0.7.43 已经更正并记录了实测过程：gpui 非 headless 时调 `[NSApp run]`，
Apple event 分发链是通的；缺的是字典和处理器，不是框架能力。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：157/181 完整，等价 19，平台受限 5 → 4。
