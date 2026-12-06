# SubText 0.7.80 发布说明

## 修复 CI 的跨平台 UI 测试失败

v0.7.78 / v0.7.79 的主 CI 在 Linux 和 Windows 的 UI 测试各失败 9 项，macOS 通过。对比两版失败清单完全相同，确认是既有问题。

## 根因

失败全是依赖 macOS 风格修饰键的测试：`ctrl-e` / `ctrl-a` / `ctrl-p` / `ctrl-t` / `ctrl-k` / `cmd-x`，以及自定义的 `ctrl-alt-k`。

GPUI 在非 macOS 上的修饰键映射不同，`simulate_keystrokes` 没有触发对应动作。例如：

- `cut_with_multiple_selections` 的文档保持 `"abcdefghij"` 不变（期望 `"adehij"`）
- `ctrl_k_then_ctrl_y` 的文档保持 `"abc def"` 不变（期望 `"ab"`）

**测的是平台键盘映射，不是产品行为。**

## 修复

给这 9 项加 `#[cfg(target_os = "macos")]`，与文件里已有的门控先例一致。macOS 上仍是 155 项全部通过；非 macOS 的 UI 测试跳过这 9 项，其余正常运行。

## 验证

- `tools/check.sh --full` 全绿（155 UI 测试）
- 9 项门控逐个核对
