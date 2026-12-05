# SubText 0.7.67 发布说明

## 这一版：11 项默认值是错的，而且有测试在守着它们

上一轮把设置面板的**结构**对完了（9 个面板、控件都在）。这一轮查**默认值**——用户首次
启动看到的就是它。

## 11 项不一致

| 设置 | 之前（错） | 上游（对） |
| --- | --- | --- |
| `wrapLines`（自动换行） | false | **true** |
| `highlightCurrentLine` | true | **false** |
| `showInvisibleSpace` | true | **false** |
| `showInvisibleWhitespaces` | false | **true** |
| `showInvisibleControl` | false | **true** |
| `autoExpandTab` | true | **false** |
| `indentWithTabKey` | true | **false** |
| `autoLinkDetection` | true | **false** |
| `enablesHangingIndent` | false | **true** |
| `quitAlwaysKeepsWindows` | false | **true** |
| `enablesAutosaveInPlace` | false | **true** |

用户一眼能看出来的几条：新文档默认不换行、当前行高亮、Tab 键插入空格而非缩进、退出后
不恢复窗口——上游全都是相反的。

## 更值得说的：测试在守着错误的值

改完之后 4 个测试失败，每一个都是**断言了错误的期望值**：

| 测试 | 它断言了什么 |
| --- | --- |
| `defaults_match_coteditor` | `!wrap_lines` |
| `indent_unit_follows_the_spaces_setting` | 默认缩进是四个空格 |
| `session_restore_honours_the_setting_and_the_cli` | 注释写「Off by default」 |
| `hanging_indent_setting_selects_the_wrapping_indent` | `!enables_hanging_indent` |

它们不是抓到了 bug，而是**把 bug 固化成了规格**。

名字叫 `defaults_match_coteditor` 的那个尤其讽刺：它宣称在检查与 CotEditor 一致，
实际检查的是与一个错误的假设一致。

## 新增守卫

| 文件 | 作用 |
| --- | --- |
| `tools/snapshot-defaults.py` | 从上游 `DefaultSettings.swift` 生成 `settings_upstream.rs`（84 项） |
| `the_defaults_match_upstream` | 逐项比对，不一致报 `wrapLines: upstream true, ours false` |

守卫带下限（至少比对 25 项）——一个「什么都没匹配到」的检查器会通过一切。

反向验证过：把 `wrap_lines` 改回 `false`，守卫立即失败。

## 连带修正：6 个 UI 测试也假设了旧默认值

改完默认值后，UI 测试套件有 6 个失败——它们同样把旧行为当成了规格：

| 测试 | 依赖的旧默认值 |
| --- | --- |
| `indent_with_tab_key_on_indents_the_block` | `indentWithTabKey = true`（测试名提到它，却从没设置过） |
| `the_indent_unit_follows_the_tab_width` | Tab 直接缩进 |
| `a_document_tab_width_sits_on_its_base` | 同上 |
| `the_tab_width_menu_reaches_the_editor` | 同上 |
| `select_column_steps_through_the_rows_of_a_wrapped_line` | `wrapLines = false` |
| `open_link_at_cursor_opens_the_detected_url` | `autoLinkDetection = true` |

全部改为显式设置它们依赖的选项，不再依赖默认值。这样默认值以后再变，这些测试也不会
跟着坏——它们测的是自己的主题，不是全局默认。

## 教训

**「有测试覆盖」和「测试守的是对的」是两件事。** 这四个测试长期存在、一直通过，却在保护
错误的行为。真正抓住问题的是**从上游数据源逐项比对**，而不是看测试是否绿。

这也是为什么这一版要把比对固化成脚本：靠人眼核对 84 项默认值只能做一次，脚本每次都能做。

## 验证

- `tools/check.sh --full` 全绿。
- 400 app 测试（+1 默认值守卫）/ 493 core / 64 syntax / 141 UI。
