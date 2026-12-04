# SubText 0.7.45 发布说明

## 做了什么

把 AppleScript 的事件处理器接上：依赖、注册、分发、回复四段。

| 部分 | 状态 |
| --- | --- |
| 字典（`.sdef` + Info.plist） | 0.7.44 已就位，系统能解析 |
| `NSAppleEventManager` 注册 | 23 条命令各注册一次，成功 |
| handler 类实现 `handleEvent:withReplyEvent:` | `respondsToSelector:` 返回 true |
| 事件分发到 handler | **未打通** |

## 关键细节

- **依赖**：`AEEventClass` 在 `objc2-core-services` 里，而 `setEventHandler:andSelector:forEventClass:andEventID:` 被 `objc2-core-services` feature 门控。两个都要加。
- **每条命令注册一次**：manager 按 class **和** ID 索引，只注册 class 什么也答不上。
- **必须回复**：不写 reply 事件，脚本会一直等（`osascript` exit 124）。用 null descriptor 回「做完了，没有值」。
- **sink 经 `AsyncApp`**：脚本请求在主线程之外到达，`dispatch` 需要 `Window`，所以用 `AsyncApp::update` + `window.update` 取当前窗口。

## 未打通的部分，以及证据

`osascript` 发 `write to console "test"`，然后等到超时（exit 124）。handler 里那句无条件日志**一行都没有出现**。

对照实验排除了其他可能：

| 检查 | 结果 |
| --- | --- |
| handler 注册 | 成功，23 条 |
| `respondsToSelector:` | true |
| 字典里的命令 | 不报错 |
| 字典里没有的命令 | 立即 `-2753` |

所以字典对、注册对、selector 对，缺的是**分发**。方向指向 gpui 的 `[NSApp run]` 与 Cocoa 期望的应用启动完成之间还有差异。

功能矩阵里这一项记为「字典已就位、事件分发未打通」，不写成完成。

## 一个实测陷阱

`/tmp/v742`、`v743`、`v744` 三个解包目录与 `dist/SubText.app` 的 bundle id 相同（`com.subtext.editor`）。LaunchServices 可能把 AppleScript 事件路由到旧 bundle，导致「事件发给了不存在的进程」这种假象。测试前先删旧解包目录并 `lsregister -f` 重新注册。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：157/181 完整，等价 20，平台受限 4。
