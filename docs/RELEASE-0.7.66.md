# SubText 0.7.66 发布说明

## 这一版：菜单栏逐项对账

## 方法

把上游 `menu.json` 的 258 条记录还原成完整路径，去掉分隔符和子菜单容器，再与 SubText 的
`COMMANDS` 逐条比对。

| 项 | 数量 |
| --- | --- |
| 上游记录 | 258 |
| 子菜单路径 | 27 |
| 上游命令（去分隔符） | 178 |
| SubText 命令 | 170 |
| 上游有、SubText 无 | 10 |
| SubText 有、上游无 | 2 |

## 10 条「缺失」中 9 条其实已实现

第一次比对报出 10 条缺失，逐条核查后：

| 上游项 | 实际情况 |
| --- | --- |
| Line Endings / Syntax / Text Encoding / Theme / Unicode Normalizations | 运行时填充的子菜单容器 |
| Font Type | 容器，有 Standard / Monospaced 两项 |
| Writing Direction > Direction / Orientation | 已实现（gpui-base fork 补了 `BaseWritingDirection`） |
| Services | `os_submenu` 交系统填 |

**它们不是命令，是容器**——SubText 的 `COMMANDS` 只列静态命令，容器由 `menus.rs` 运行时构建，
有 `every_runtime_submenu_is_replaced` 守卫。

## 1 条真缺口

`Edit > Insert from iPhone or iPad`：macOS 连续互通（Continuity Camera / Sketch）由系统往
Edit 菜单注入，应用侧没有 API 可调，上游 storyboard 里也只是 `action: null` 占位。

SubText 按「不删菜单项」的边界规则保留为禁用项，已写进矩阵（⚠️）。

## 2 条 SubText 独有

| 项 | 原因 |
| --- | --- |
| `Edit > Select > Column Editor…` | 上游没有这个功能，按 Notepad++ 的 *Column Editor* 做的 |
| `SubText > Check for Updates…` | 上游用 Sparkle 自动插入，SubText 手写进菜单 |

## 方法教训

**「路径不同」不等于「命令缺失」。** 子菜单容器在上游数据里既是被引用的 `path`，又是记录本身
——只按记录数比对会把它算成缺失项。排除「完整路径出现在别的记录 path 里」的那些，才得到
真正的命令集合。

这和上一轮的教训是同一个形状：比对方法本身要先验证，否则报出来的缺口大部分是误判。

## 验证

- `tools/check.sh --full` 全绿。
- 矩阵：158 完整 / 23 等价 / 6 平台受限，共 187 行。
