# SubText 0.7.49 发布说明

## 这一版撤回上一版的结论

0.7.48 说：「没有任何 Apple event 被分发到这个进程，是 gpui 的 `[NSApp run]` 没走 Cocoa 的
分发路径。」

**这个结论是错的。** 真实原因是 macOS 的 TCC 自动化权限。

## 怎么发现的

这次重跑同样的探针，所有调用都返回：

```
-10004  errAEEventNotPermitted
```

而 0.7.48 看到的是超时（exit 124）。

同一个探针两次给出不同结果——这本身就是线索。**124 正是一个没人应答的权限对话框的样子**，
不是分发失败。

## 对照实验定案

```
osascript -e 'tell application "TextEdit" to quit'
→ -10004 errAEEventNotPermitted
```

TextEdit 是签名的系统应用。它从同一个 shell 也被拒，所以拒绝来自**这个 shell 的自动化权限**，
和 SubText 的事件分发没有关系。

## 为什么这里授不了权

开发版是 **ad-hoc 签名**：

```
Signature=adhoc
TeamIdentifier=not set
```

macOS 按稳定的代码标识记录自动化授权，ad-hoc bundle 拿不到这个授权。`tccutil reset` 在沙箱里
也不可用。**正式签名的构建可以。**

## 顺带撤回一条方法

0.7.48 用 `get version` 做「标准套件探针」，理由是「`get version` 必然发事件」。这个前提也站
不住：`osascript` 可以从 bundle 的 Info.plist 本地读到版本号，请求可能根本没发出。

已写进模块文档，避免下次再拿它当证据。

## 现在的诚实状态

| 项 | 状态 |
| --- | --- |
| 字典随 bundle 发布、系统解析 | ✅ 已实测 |
| handler 安装、selector 正确 | ✅ 已实测 |
| 事件投递 | **未能实测**，卡在签名 |

卡在签名，不是卡在代码。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：157/181 完整，等价 20，平台受限 4。
