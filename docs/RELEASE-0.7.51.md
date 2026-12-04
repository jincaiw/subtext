# SubText 0.7.51 发布说明

## 新增：事件脚本真正能跑了

0.7.50 只做到「读出订阅」，这一版把执行补上。

打开与保存文档后，经 `NSUserAppleScriptTask` 把事件发给每个订阅的 `.scptd` bundle：

| 事件 | Apple event |
| --- | --- |
| `document opened` | `cEd1` / `edod` |
| `document saved` | `cEd1` / `edsd` |

文档路径作为事件的直接对象。与上游 `ScriptManager.dispatch(event:)` 是同一机制。

## 为什么这条路径不需要权限

上一版卡在 TCC 自动化授权。这一条**不经过那里**：发件人和收件人是同一个进程自己的
task，不是跨应用自动化。所以「脚本向编辑器要数据」需要授权，「编辑器把自己的事件
发给脚本」不需要。

## 一个刚好对上的位置

`NSUserAppleScriptTask` 只接受 `~/Library/Application Scripts/<bundle-id>/` 下的 bundle。

SubText 的脚本目录从一开始就是 `~/Library/Application Scripts/com.subtext.SubText/`。
上游 CHANGELOG 记着这次搬迁的缘由：

> Move scripts folder location from `~/Library/Application Support/CotEditor/ScriptMenu/`
> to `~/Library/Application Scripts/com.coteditor.CotEditor/` due to the Sandbox requirement.

这个位置本来是为别的理由选的，恰好也是这条 API 要求的。

## 未能实测

当前沙箱不允许写 `Application Scripts`：

```
mkdir: ~/Library/Application Scripts/com.subtext.SubText: Operation not permitted
```

把测试 bundle 放在别处再试，`NSUserAppleScriptTask` 拒绝：

```
The file "H2.scptd" couldn't be opened because you don't have permission to view it.
```

所以运行时验证做不了。**代码路径、依赖与上游一致，编译与 clippy 干净，但「脚本确实被
执行了」这一步没有实测证据。** 这一点如实写进功能矩阵，不写成已验证。

## 顺带修正：矩阵数字

汇总写着 157/20/4（共 181 行），逐行数是 158/22/4（共 184 行）。已按逐行统计改正。

这类数字没人核对就会一直错下去。这次是数出来的，不是抄的。
