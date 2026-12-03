# SubText 0.7.26 发布说明

## 新增

- **File ▸ Share** 现在可用。它读系统的共享服务列表（macOS 的
  `NSSharingService`），按「能不能接收这段文本」过滤，再把真正可用的服务列出来；
  执行时用服务标识符调 `performWithItems:`。本机实测列出 8 项：Mail、Messages、
  Notes、Freeform、Journal、Reminders、Shortcuts，以及一个第三方扩展。
- 上游用的是 `NSSharingServicePicker`——一个锚在视图上的 AppKit 弹出层，GPUI
  没有可用的锚点。但弹出层只是「菜单」：服务本身不需要窗口，命令行进程也能调用。
  所以这里改成「状态栏列出服务名 + 按名执行」，共享出去的内容与上游一致。
- Windows 与 Linux 没有系统共享服务，菜单项保留并在状态栏说明原因。

## 说明

- 服务标识符通过 KVC（`valueForKey:@"name"`）读取：`NSSharingService` 的公开头文件
  里没有 `name` 访问器，但对象实际应答，`sharingServiceNamed:` 要的也正是这个字符串。
- 分享的是文档的文本内容；共享目标收到的是文本，与上游选中文本后共享一致。

## 验证

- `tools/check.sh --full` 全绿。
- 新增 2 条 app 单测，其中一条在本机实测枚举到真实系统服务并确认「不存在的服务名」
  返回错误而不是 panic。
- 新增 1 条 UI 回归测试：命令通过真实菜单动作执行，且不改动文档内容。
