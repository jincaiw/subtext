# SubText 0.7.70 发布说明

## 这一版：语法菜单缺的两块

对账上游 `validateUserInterfaceItem` 的 `changeSyntax` 分支时发现两个缺口。

## 1. 选中的隐藏语法不该消失

上游隐藏条件：

```swift
item.isHidden = !isSelected && item.tag != recentItem && hidden.contains(name)
```

**当前使用的语法即使被用户隐藏，也要保留可见**——否则看不到文档在用哪个语法，也没法切走。

SubText 之前无条件过滤，漏了 `!isSelected`。已修。

## 2. 「Recently Used」分组完全没有

上游在 None 之后放一个 *Recently Used* 分组（最多 6 项、最新在前），切换语法时由
`SyntaxManager.noteRecentSetting` 记录，排除 None。SubText 一条都没有。

| 层 | 改动 |
| --- | --- |
| 设置 | `Settings::recent_syntaxes`（默认空，与上游一致） |
| 记录 | `set_syntax` 去重后置顶、截到 6 项、排除 "None"、`refresh_menus` |
| 菜单 | None 与完整列表之间渲染 *Recently Used*（禁用项作分组标题） |
| 重建 | 进 `MenuSignature`，切换后菜单真的刷新 |

`MenuItem` 没有 AppKit 的 sectionHeader 变体，所以用禁用项作分组标题——视觉上一样是不可点击的标签。

## 三条测试，全部反向验证过

| 测试 | 覆盖 |
| --- | --- |
| `switching_syntax_records_it_as_recent` | 记录顺序、去重、排除 None |
| `the_syntax_menu_shows_recently_used_syntaxes` | 菜单结构与顺序 |
| `the_syntax_in_use_stays_visible_even_when_hidden` | 选中例外 |

反向验证：去掉记录逻辑，第一条报 `left: [] right: ["Ruby", "Markdown"]`；撤销隐藏例外，
第三条报菜单里没有 Ruby。

## 验证

- `tools/check.sh --full` 全绿。
- 401 app 测试 / 493 core / 64 syntax / 142 UI（+1）。
- 矩阵：159 完整 / 23 等价 / 6 平台受限，共 188 行。
