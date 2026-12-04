# SubText 0.7.41 发布说明

## 修复

- **「布局方向 ▸ 水平」不再道歉。** 上游的 `makeLayoutOrientationHorizontal` 只是清一个
  标志位，而 SubText 始终是横向排版——命令本来就已满足。之前它和「垂直」共用一个
  `notice`，把「已是水平」说成「做不到」。现在水平如实确认，只有垂直保留说明。

  这顺带暴露了一个语义混淆：`notice`（做不到）和 `set_status`（做到了）原本是同一个
  通道。`set_status` 改为 `pub(crate)`，两者在源码里可区分——`menu_contract` 的契约
  测试正是靠读 dispatcher 里的 `notice` 调用找「只会道歉的命令」，确认不能长得像道歉。

## 核实：另三项平台受限的实测证据

- **Option 点击打开 / Option+Shift 显示**：`gpui_pre::platform::app_menu::MenuItem::Action`
  只有 `name` / `action` / `os_action` / `checked` / `disabled` 五个字段，**没有修饰键
  状态**；且 `gpui-pre` 是 crates.io 依赖（不是 git），无法像 gpui-base 那样在 fork 里补。
  `Open Scripts Folder` 是已有的替代路径。

- **菜单项 tooltip**：同一个 `MenuItem::Action` 没有 tooltip 字段。

- **事件脚本**：上游派发 Apple event（`AEEventID(code: "edod")` / `"edsd"`），脚本还必须
  是带 `CotEditorHandlers` 的 app bundle，与 AppleScript 字典同一缺口。普通脚本经
  `osascript` 运行不受影响。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：157/181 完整（87%），等价 18，平台受限 **6**。
