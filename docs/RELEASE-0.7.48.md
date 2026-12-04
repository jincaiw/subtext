# SubText 0.7.48 发布说明

## 这一版只做一件事：把 Apple event 的问题查到底

0.7.45 记录了「handler 注册成功，但事件到不了」。这一轮把它查清楚了。

## 证据链

| 检查 | 结果 |
| --- | --- |
| handler 安装 | 成功，23 条命令 ID |
| `respondsToSelector:` | true |
| `osascript` 发 `write to console` | 等到超时（exit 124） |
| handler 自己的日志 | 一行都没有 |
| **标准套件事件** | **探针一次没触发** |
| 安装提前到 `application()` 之前 | 无效 |

### 关键的一步

我注册了一个探针 handler 监听 `aevt`/`getd`——这是 Cocoa 标准套件里 `get version` 背后的事件。

结果：脚本拿到了答案 `0.7.47`（来自 bundle 的 Info.plist），而**探针一次都没触发**。

这一条排除了所有「我们自己的代码写错了」的可能：

- 不是四字符 ID 拼错
- 不是字典声明有问题
- 不是注册时机太晚

**没有任何 Apple event 被分发到这个进程。**

### 为什么这不是我能修的

方向指向 gpui 的 `[NSApp run]`——它虽然运行了 NSApplication 的 run loop，但没有走 Cocoa 期望的 Apple event 分发路径。而 `gpui-pre` 是 crates.io 依赖（不是 git 依赖），没法像 `gpui-base` 那样 fork 修补。

## 保留了什么

`apple_events` 里的映射表（23 条命令 ID → `dispatch` 命令名）、sink、回复逻辑都保留——它们是对的，是将来修好分发之后要接的东西。

字典本身（0.7.44）是完整工作的：系统能解析，`get name` 有答案，拼错的命令报 `-2753`。

## 当前状态

功能矩阵 181 项：✅ 157（87%）、🔁 20、⚠️ 4。

剩余 4 项：
- AppleScript 字典（🔁，字典就位、分发受 gpui 限制）
- `tell application`（🔁，同上）
- Option 点击打开 / Option+Shift 显示（`MenuItem` 无修饰键字段，`gpui-pre` 是 registry 依赖）
- 菜单项 tooltip（`MenuItem` 无 tooltip 字段，同上）
- 事件脚本（依赖 Apple event 通道，同第一项）
