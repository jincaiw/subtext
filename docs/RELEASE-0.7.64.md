# SubText 0.7.64 发布说明

## 修复：一个在说假话的命令

`Open AppleScript Dictionary` 一直回答：

> This build ships no AppleScript dictionary; the scripting commands exist but have no Apple event entry yet

**但字典从 0.7.44 起就随 bundle 发布了**，系统能解析它（`get name` 有答案、拼错的命令报
`-2753`）。功能矩阵说「已就位」，命令说「没有」——两处自相矛盾了好几轮，我没发现。

## 改法

上游（`AppDelegate.openAppleScriptDictionary`）用 Script Editor 打开应用 bundle，让 Script
Editor 显示它的 sdef。

这里直接打开 `resources/SubText.sdef`。理由：用 `current_exe` 推 bundle 路径在未打包运行时
不可靠（`cargo run` 时 exe 在 target 里），而用户要看的就是那个 sdef 文件本身。

字典找不到时（比如未打包运行）仍然说明情况，文案改成「找不到脚本字典」——不再是「本版本
不随附」。

## 契约

`NOTICE_ONLY` 从 3 项降到 2 项：

| 命令 | 状态 |
| --- | --- |
| `ToggleGrammarChecking` | 仍是限制（无语法面板） |
| `MakeLayoutOrientationVertical` | 仍是限制（无垂直排版） |
| ~~`OpenAppleScriptDictionary`~~ | **已实现** |

解析器的下限也相应从 3 改成 2。

## 一次没做成的测试

想加 UI 测试断言状态栏不再出现旧文案。做不成：

1. 测试环境的状态栏被「已打开 <文档>」占着
2. resources 未 install 时走另一个分支，旧文案根本不出现

**反向验证时测试仍然通过**——说明它测不到目标分支。与其留一个反向验证过不了的测试，不如
不加。这一项由编译 + 菜单契约测试覆盖。

## 验证

- `tools/check.sh --full` 全绿。
- 399 app / 493 core / 64 syntax / 141 UI。
