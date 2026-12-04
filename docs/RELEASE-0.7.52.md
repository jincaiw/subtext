# SubText 0.7.52 发布说明

## 修复：同一个错误第三次挂掉 CI

v0.7.51 的 Linux/Windows 构建失败了。原因和 v0.7.45、v0.7.46 一模一样：

`dispatch_script_event` 引用了 `crate::apple_events`，那个模块只在 macOS（和 test）下
存在。函数和它的两个调用点都没加 `#[cfg(target_os = "macos")]`。

| 版本 | 失败原因 |
| --- | --- |
| 0.7.45 | `apple_events::install()` 调用没门控 |
| 0.7.46 | 同上（修了依赖，没修代码） |
| 0.7.51 | `apple_events::dispatch_event()` 调用没门控 |

## 守卫加强

同一个错误挂三次，说明靠记忆不可靠。`tools/check-cfg-guards.py` 现在查**模块**门控：

1. **同一文件内**：`mod platform` 这类子模块被门控，文件里别处引用却没门控。
2. **跨文件**：crate 根（`lib.rs`）里声明的模块被门控，别的文件引用却没门控。

第 2 条正是三次失败的确切形状。之前脚本只查**函数**门控，所以完全看不见。

### 反向验证

去掉 `workspace.rs` 里的 `#[cfg]` 后，脚本报：

```
crates/subtext-app/src/workspace.rs:7332: refers to `apple_events::`,
declared under `#[cfg(any(target_os = "macos", test))]` in crates/subtext-app/src/lib.rs
```

一个检查器没被反向验证过，就只是「它现在不报错」而已。

### 写检查时踩的两个坑

都记进脚本注释了：

1. `mod platform` 在好几个文件里各有一份（`apple_events.rs`、`spelling.rs`…），按名字
   跨文件匹配会把不相干的两处报成一处。所以文件内检查和跨文件检查分开做。
2. 多行函数签名的收尾行 `) -> T {` 在列 0，但不是「新 item 开始」。第一版把它当成 item
   头，于是每个多行签名的函数都被误判为「没门控」。

## 验证

- `tools/check.sh --full` 全绿。
- 新增的模块门控检查通过，且反向验证能抓到问题。
