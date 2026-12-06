# SubText 0.7.74 发布说明

## 编辑区对账第四轮：空格缩进里的退格

## 上游怎么做

`NSTextView+MultiCursor.swift` 的 `multipleDelete` 在退格时先问
`String.rangeForSoftTabDeletion(in:tabWidth:)`：

> 光标前若全是空格（至少两个），一次退格删掉一个软 Tab —— 在 Tab 停靠点上删 `tabWidth` 个，
> 否则删回到上一个停靠点。

规格在 `StringIndentingTests.deleteSoftTab`，9 个精确用例。

## SubText 之前的行为

`backspace` 一律走 `previous_boundary`，缩进里只能一格一格删。

实测 `"     foo"`、Tab 宽 2、光标在 4：

| | 结果 |
| --- | --- |
| 修复前 | `"    foo"`（只删了一个空格） |
| 上游 / 修复后 | `"   foo"`（删到上一个停靠点） |

## 修复

fork `jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `060dbc0`：
`delete_selections` 的退格闭包先查 `soft_tab_deletion`，命中就用它给的区间。

## 一个被测试抓出来的判断错误

第一版判据写成了 `indent_with_tab` —— 那是「按 Tab 缩进选区」开关，**与缩进类型无关**。
它会让「硬 Tab 文档里也把空格删成整段」。

改成看**编辑器是否处于软 Tab 模式**（`M::CODE_EDITOR && !tab.hard_tabs`）才对。

测试把缩进模式和「按 Tab 缩进选区」设成相反的值，以检查退格使用的是正确的设置。

## 验证

- `backspace_removes_a_whole_soft_tab`：软 Tab 文档两个光标 + 硬 Tab 文档两个光标，
  走真实按键路径，断言后者仍逐字符删。
- 反向验证：pin 改回 `017529e`，测试失败（`left: "    foo"` `right: "   foo"`）。
- `tools/check.sh --full` 全绿。
- 矩阵：161 完整 / 23 等价 / 6 平台受限，共 190 行。
