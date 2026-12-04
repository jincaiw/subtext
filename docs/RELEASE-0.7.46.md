# SubText 0.7.46 发布说明

## 修复：v0.7.45 的 Linux / Windows 构建失败

v0.7.45 把 Apple event 处理器接上时，把 `objc2-core-services` 放进了根 `Cargo.toml`
的**公共依赖表**。结果每个平台都会把它拉进依赖图——而 Core Services 没有非 Apple
实现，Linux 和 Windows 上没有任何东西可链接。

CI 结果：macOS 成功，Windows 与 Linux 失败，发布被跳过。

## 改法

1. `objc2-core-services` 从公共表移到 `[workspace.dependencies]`。
2. app crate 的 `[target.'cfg(target_os = "macos")'.dependencies]` 引用它。
3. `objc2-core-services` **feature**（`setEventHandler:andSelector:...` 被它门控）
   也加在同一个 target 段，而不是公共表。

## 验证

```bash
cargo tree -p subtext-app --target x86_64-unknown-linux-gnu -i objc2-core-services
# warning: nothing to print.
```

`nothing to print` 就是结论：该 crate 在 Linux 目标下已不在依赖树中。

## 一个结构限制

根 `Cargo.toml` 是 virtual manifest，**不能**有 `[target.*]` 段——我先试了这条，
Cargo 直接拒绝解析。所以平台门控只能落在 app crate 里，workspace 段只负责声明版本。

## 本轮其余内容

Apple event 的接线本身（注册、分发、回复、sink）与 0.7.45 相同，见那一版的发布说明。
事件分发仍未打通，功能矩阵里如实记录。
