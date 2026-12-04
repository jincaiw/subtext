# SubText 0.7.42 发布说明

## 新增

**50 条文本命令与上游的一致性，从「审计过一次」变成「一直被测着」。**

之前几个版本里，「50 条文本编辑命令与上游零差异」是我用临时脚本比对得出的结论——
结论对，但它是**一次性**的。上游一旦变动，或者表格被谁改错一个键位，没有任何东西会
发现。

这一版把它变成守卫：

- `crates/subtext-app/src/text_commands_upstream.rs` 存上游
  `TextKeyBindingCommand` 的快照：50 条的命令名、Swift case 名、默认键位。
  由 `tools/snapshot-text-commands.py` 从 `TextKeyBindingCommand.swift` 生成。
  （`.refs/` 不在版本控制里，所以快照必须进仓库，否则新克隆无法复现这个测试。）

- `the_table_matches_upstream` 逐条比对 `TEXT_BINDINGS` 与快照。任何一处漂移——
  命令名被改写、键位被转录错、条目被增删——都会失败，并报出是哪条命令、两边各是什么。

## 写这条守卫时它抓到的东西

生成器第一版按字母排序修饰键，产出 `alt-ctrl-f`；而本项目 `keymap.rs` 里的约定是
`ctrl-alt-f`。GPUI 解析的是名字不是顺序，所以**功能上没有差异**——但快照与表格
拼写不一致，会让守卫报出一个并不存在的差异。生成器改为按 `ctrl → alt → shift → cmd`
排序。

这件事本身说明守卫的价值：我原本以为生成器是「只读上游」的中立代码，实际上它有
自己的约定，而那个约定必须和表格一致。

## 验证

- 反向验证过：把 Transpose 的 `ctrl-t` 改成 `ctrl-u`，测试报
  `transpose (Transpose): the default chords differ from upstream`，
  `left: ["ctrl-u"] right: ["ctrl-t"]`。恢复后通过。
- 生成器确定性：重跑不产生 diff。
- `tools/check.sh --full` 全绿。

## 当前状态

功能矩阵 181 项：✅ 157（87%）、🔁 18、⚠️ **5**、⏳ 0。

剩余 5 项全部是 AppleScript / Script 菜单相关，且都追到了确切原因（见 0.7.40 与
0.7.41 的发布说明）：`MenuItem` 无修饰键与 tooltip 字段且 `gpui-pre` 是 registry 依赖
无法 fork、`orderFrontScriptingDictionary:` 在 macOS 26 已移除、事件脚本需要 Apple
event 通道与带 `CotEditorHandlers` 的 bundle。
