# SubText 0.7.47 发布说明

## 修复：Linux / Windows 构建连挂两次的真正原因

v0.7.45 和 v0.7.46 的 Windows / Linux 构建都失败了。第一次我以为是依赖没做平台门控，
改完仍然失败。这次拿到了 CI 日志：

```
error[E0433]: cannot find `apple_events` in the crate root
error[E0433]: cannot find module or crate `apple_events` in this scope
```

原因不是依赖，是**模块门控不对称**：

| 位置 | 门控 |
| --- | --- |
| `apple_events` 的声明 | `#[cfg(any(target_os = "macos", test))]` |
| `lib.rs` 的 `apple_events::install()` 调用 | **无** |
| `workspace.rs` 的 `set_sink` 调用 | **无** |

非 macOS 上模块不存在，两处调用直接编译失败。

## 改法

给两处引用都补 `#[cfg(target_os = "macos")]`：`install()` 的调用，以及
`install_scripting_sink()` 方法**和**它在构造函数里的调用点。

## 为什么 v0.7.46 的修复不够

v0.7.46 把 `objc2-core-services` 挪进了 app crate 的 macOS target 表，`cargo tree`
确认它在 Linux 目标下已不在依赖树里（`nothing to print`）。依赖层是对的。

但代码层没跟上：依赖排除了，代码还在引用一个不存在的模块。**两层门控要同时对齐**。

## 一个守卫的盲区

`tools/check-cfg-guards.py` 查的是「门控函数被未门控代码调用」。这里的情况相反：
**整个模块**被门控，而引用它的代码没门控。脚本看不见这一种，所以连挂两次都没拦住。

已把这条写进 `AGENTS.md`：加平台专属模块时，声明和每一处引用都要对齐；
`cargo tree` 确认依赖已排除，不等于代码能编译。
