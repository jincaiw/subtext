# SubText 0.7.50 发布说明

## 新增：事件脚本的订阅能被读出来

上游 CotEditor 的事件脚本是 `.scptd` bundle，在 `Info.plist` 的 `CotEditorHandlers`
数组里声明它响应哪些事件：

```xml
<key>CotEditorHandlers</key>
<array>
  <string>document opened</string>
  <string>document saved</string>
</array>
```

这一版会解析这个数组（`script_events`），打开文档与保存文档之后派发对应事件。

7 条测试覆盖：两个事件往返、未知名字跳过、无 key、空数组、磁盘上的 bundle、普通
脚本文件订阅为零。

「未知名字跳过」是有意为之：脚本可能为新版 CotEditor 写的，它声明了本版本不认识的
事件，跳过比整体拒绝更合理。

## 未完成：脚本还不会运行

派发时如实报告：

> 事件脚本 Hook 没有运行：此版本无法发送它等待的事件

静默什么都不做会让人以为脚本坏了。

### 为什么不能运行

上游用 `NSUserAppleScriptTask.execute(withAppleEvent:)` 把 Apple event 发给脚本
bundle。处理器名是 `on document opened`——这不是普通 AppleScript 语法，**只能由事件
触发**。

实测确认 `osascript` 只调 `on run`：

```
osascript h.scpt -e 'return documentOpened("mydoc")'
→ 无输出，处理器没被调用
```

### 下一步

`NSUserScriptTask`。objc2 有绑定（`NSUserAppleScriptTask` 含
`executeWithAppleEvent:completionHandler:`），feature 可启用，`block2` 已在依赖图里。
这是明确的技术路径，不是「做不到」。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：157/181 完整，等价 20，平台受限 4。
