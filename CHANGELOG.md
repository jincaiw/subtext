# 更新日志

本文件记录 SubText 的重要变更。
格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

---

## [0.7.129] — 2026-12-06

### 对照实验：问题定位到动作桥接（编辑区对账第六十轮）

按上一轮承诺，先读已有测试的正确写法，再写探针。这次采用了**对照实验**：
同一窗口、同一焦点，先按一个已知能工作的键，再按目标键。

```
ctrl-e  → 光标 2 → 11   ✅
alt-up  → 光标 11 → 11  ❌
```

这个对照一举排除了**测试环境、焦点、keymap 安装路径**——它们都正常。问题只在 `alt-up` 这条绑定。

先后在两个安装点追加 `standard_bindings::bindings()`：

1. `menus.rs:515`（text_bindings 之后）—— 无效
2. `bridge.rs::install`（所有测试与真实窗口都经过这里）—— 仍无效

**结论**：`cx.bind_keys` 收到的是 SubText 自定义 action，而 handler 监听的是 gpui-base 的
`input::MoveParagraphBackward`。两者不是同一个动作类型，绑定自然到不了 handler。

代码已回退。下一步很明确：在 keymap 里直接绑定 `gpui_kit::base::input::MoveParagraphBackward`，
而不是 SubText 自己的 action。

### 方法上的收获

对照实验比「逐级排查」高效得多——**一个已知能工作的基线，能一次排除整类可能性**。
前面几轮我在环境、焦点、安装路径上反复打转，就是缺这样一个基线。

## [0.7.128] — 2026-12-06

### 发布推进与一处工具障碍（编辑区对账第五十九轮）

**发布**：v0.7.116 已确认发布成功（10 产物）。按串行策略派发 v0.7.117，正在运行。

**⌥↑ 的下一步受阻于测试 API**：想真正打印「焦点是否建立」这个事实（而不是继续读代码推断），
在 fork 内写了探针，但卡在 `TestAppContext` 的 `update` / `read_with` 签名上——同一文件里
既有 `cx.update(|window, cx| ...)` 也有需要 `&cx` 的变体，我试了三种写法都编译不过。

探针已回退，代码保持在已验证状态。

### 一个应当承认的循环

⌥↑ 这条已经五轮（54–58），每轮排除一条线索。这一轮想「真正测量」，结果卡在测试工具
本身。**说明我对这个测试框架的 API 不够熟**——而前几轮之所以成功，恰恰是因为那些问题的
内层测试写起来很直接。

下一轮应该先花时间读同文件里**已有测试**的写法（那里有 `focus`、`dispatch_action` 的
正确用法），照抄结构，而不是凭印象拼 API。

## [0.7.127] — 2026-12-06

### ⌥↑ 的注册条件也排除了（编辑区对账第五十八轮）

上一轮确认 handler 本身正常、`dispatch_action` 到不了它。这一轮查注册条件：

```rust
.when(self.is_multi_line(), |this| {
    this.on_action(window.listener_for(&entity, InputBaseState::move_paragraph_backward))
})
```

`move_paragraph_backward` 在**多行模式专属**的注册块里。但 `multi_line` 字段初始化为
`M::MULTI_LINE`（第 908 行），而 `EditorMode::MULTI_LINE == true`——所以注册应当生效。
这条线索也排除了。

下一步要在 fork 内打印**焦点路径**与**已注册的 action 列表**，确认 handler 是否真的挂上了。
四条实现路径（新文本命令 / 改已有命令键位 / 改 menu.json / 手写绑定层）已逐一排除或回退，
代码保持在已验证状态。

### 发布盘点

| 已发布 | 仍缺 |
| --- | --- |
| v0.7.89–v0.7.115 多数、v0.7.121、v0.7.114、v0.7.122 | v0.7.116–v0.7.120、v0.7.123–v0.7.126（9 个） |

已按串行策略派发 v0.7.116。

## [0.7.126] — 2026-12-06

### ⌥↑：确认底层 handler 正常，问题在路由（编辑区对账第五十七轮）

上一轮发现 `dispatch_action` 不生效，本轮在 fork 内逐级定位：

| 层 | 结果 |
| --- | --- |
| handler 注册 | `state.rs:6572` 有 `on_action(...move_paragraph_backward)` |
| `window.dispatch_action(MoveParagraphBackward)` | 光标 30→30，**不动** |
| 直接 `state.move_paragraph_backward(...)` | **能动** ✅ |

**handler 本身正确，差异在 focus / 事件路由。**

重建 `standard_bindings.rs` 并在 `menus.rs` 安装后，用真实按键 `simulate_keystrokes("alt-up")`
仍不动。但同一个测试助手下 `ctrl-e` 能工作——说明测试环境里键位的安装路径和我假设的不同，
`install_menu_handlers` 只装了 bridge。

代码已回退。矩阵记下完整结论和下一步：先搞清 `dispatch_action` 为什么找不到
`InputBaseState` 的 handler，再决定键位层怎么接。

### 这轮的判断

前几轮我在「键位表 / 菜单表 / 手写层」之间打转，其实**还没确认最基础的假设**：
`dispatch_action` 能不能在这个编辑器上触发任何 input action。这轮终于验证了——不能。
**定位问题要先验证最底层的假设，再往上走。**

## [0.7.125] — 2026-12-06

### ⌥↑ 第四条路也没走通（编辑区对账第五十六轮）

上一轮排除了三条路（新增文本命令、给已有命令加键位、改 menu.json）。这一轮试第四条：
**新增手写模块 `standard_bindings.rs`**，在 `menus.rs` 的安装点追加 ⌥↑/⌥↓ 绑定。

过程：

1. 建模块、注册、在 `menus.rs` 安装 —— 编译通过
2. 写 UI 测试，`simulate_keystrokes("alt-up")` 光标不动（30→30）
3. 改为直接 `dispatch_action(MoveToBeginningOfPreviousParagraph)` —— **仍然不动**
4. 把 `forward_editor_action` 从 `window.defer` 改成同步调用 —— 仍然不动

第 3 步是关键：**动作本身就不生效**，不只是键位没绑上。说明 `cx.dispatch_action` 在 editor
的 context 上找不到 handler——`MoveParagraphBackward` 是 gpui-base 的 action，但可能没有
注册到 SubText 的 `bridge::install` 里。

代码已回退到已验证状态，矩阵记下四条路的完整结论与这个待查点。

### 四轮的四条路

| 轮次 | 尝试 | 结果 |
| --- | --- | --- |
| 54 | 补动作与接线 | 成功（编译通过、402 测试过） |
| 55 | 新增文本命令 | 被契约测试拒绝 |
| 56 | 手写 standard_bindings | 动作本身不生效 |

一条「键位缺失」的差异，花了三轮才把「缺在哪一层」摸清楚。**这类问题的成本不在修，在定位。**

## [0.7.124] — 2026-12-06

### ⌥↑ 的来源查清了，但键位仍缺（编辑区对账第五十五轮）

上一轮把段落移动的动作与接线补齐了，这一轮想加键位，被契约测试拦下——**拦得对**。

尝试：在 `text_commands.rs` 新增两条 `TextBinding`（`Move Paragraph Backward` / `Forward`，
带 `alt-up` / `alt-down`）。

结果：三条契约测试失败，`the_table_matches_upstream` 报 50 vs 52。查上游快照
（`text_commands_upstream.rs`，由 `tools/snapshot-text-commands.py` 生成）：

```
moveToBeginningOfParagraph      ← 有（SubText 已实现，绑 ⌃A）
moveParagraphBackward           ← 没有
```

**上游的文本命令表里根本没有「段落后退」这个命令。** 我按名字猜了一个，契约测试正确地
拒绝了它。回退后 402 个测试全部恢复通过。

### ⌥↑ 到底从哪来

既不在文本命令表，也不在 `menu.json`（查过，无 Paragraph 项）。它是 **storyboard 的标准
AppKit 绑定**——`moveBackward:` + `moveToBeginningOfParagraph:` 两步序列，由 Interface Builder
写进 nib，不在我们转储的菜单结构里。

所以要补 ⌥↑，需要单独加一层「AppKit 标准键位」绑定，或让生成器收录 storyboard 的标准绑定。
两条都超出本轮范围，矩阵已写明。

### 这轮的收获

**契约测试的价值在这一轮体现得很直接**：一个凭名字猜测的新命令，被「表必须与上游一致」这条
测试当场拒绝，没有进入发布版本。如果表是手写的、没有快照对照，这条错误会一直留着。

## [0.7.123] — 2026-12-06

### 补上段落移动的接线（编辑区对账第五十四轮）

上一轮发现 ⌥↑ / ⌥↓ 完全没有绑定。这一轮把**接线**补齐，键位绑定留待下一轮。

新增：

| 层 | 内容 |
| --- | --- |
| `actions.rs` | `text::MoveToBeginningOfPreviousParagraph`、`text::MoveToEndOfNextParagraph` |
| `bridge.rs` | 两个动作 → 命令名 |
| `dispatch.rs` | 两个命令 → workspace 方法 |
| `workspace.rs` | `move_to_previous_paragraph` / `move_to_next_paragraph_end` + `forward_editor_action` 辅助函数 |

402 个 app 单元测试全部通过，动作表契约（`the_table_matches_upstream` 等）无回归。

### 两步语义没做成

想同时实现上游的两步行为（`moveBackward` + `moveToBeginningOfParagraph`），在 fork 里试了：

```rust
let stepped = previous_grapheme_boundary(&self.text, offset);
self.paragraph_start_at(stepped)
```

`"שלום\nעולם\nטוב"` 从 20 后退一格得 19，`paragraph_start_at(19)` 仍是 18（本行行首），
而上游期望 9（上一段开头）。

说明上游的 `moveBackward` 在 RTL 文本里从 20 退到了 **17**（上一行末尾），而不是 19。
这又是一处 RTL 方向差异。fork 已回退。

### 键位绑定要改生成器

`keymap.rs` 是 `tools/generate_menu.py` 从 `resources/menu.json` 生成的，而 menu.json 里
**没有**段落移动的记录——这些是文本命令（`text_commands.rs` 的 50 条表），不是菜单项。

所以下一轮要在 `text_commands.rs` 补 `Move Paragraph Backward` / `Forward` 两条（上游快照里
有 `moveToBeginningOfParagraph` 等），再让它们带 `alt-up` / `alt-down` 默认键位。

## [0.7.122] — 2026-12-06

### 发现：⌥↑ / ⌥↓ 完全没有绑定（编辑区对账第五十三轮）

盘点剩余 8 条已知差异时，挑出「⌥↑ 两步序列」这条——它是唯一不依赖改造底层模型就能推进的。
核查过程中发现更严重的问题：**这两个键根本没有绑定**。

证据：

| 检查 | 结果 |
| --- | --- |
| `keymap.rs` 里 `alt-up`/`alt-down` | 6 处，**全是** `ctrl-alt-up`/`ctrl-alt-down`（移动行） |
| `text_commands.rs` | 0 处 |
| gpui-base 的 `state.rs` | 无 `"alt-up"` 绑定 |
| SubText `actions.rs` / `bridge.rs` | 未引用 `MoveParagraphBackward` |

所以用户按 ⌥↑ **没有任何反应**。而 gpui-base 其实提供了 `MoveParagraphBackward` /
`MoveParagraphForward` 动作，只是没接到 SubText 的键位表上。

### 补法（下轮执行）

1. `actions.rs` 加 `MoveParagraphBackward` / `MoveParagraphForward`
2. `bridge.rs` 注册
3. `keymap.rs` 绑 ⌥↑ / ⌥↓
4. dispatch 里实现上游的两步语义（先退一格再取段首）

上游是两步序列（落在**上一段**开头），gpui-base 的单步动作停在**本行**行首。两者不同，
第 27 轮已实测过（字节 9 vs 18）。

### 一个反思

这条差异我在第 27 轮就记录了，当时写的是「命令模型不同，改动会波及 keymap 生成器」。
**实际核查下来，问题比记录的更基础——键位压根没绑。** 记录差异时应当核到「用户按下会
发生什么」这一层，而不是停在「两个实现不同」。

## [0.7.121] — 2026-12-06

### 一条不成立的性质测试（编辑区对账第五十二轮）

上游 `moveWordForwardAndBackwardMatchLeftAndRight` 要求：遍历每个光标位置，`moveWordForward`
与 `moveWordRight` 落点相同、`moveWordBackward` 与 `moveWordLeft` 相同。

照这个形状写了测试，第一次断言就失败：从 0 前进，词移动得 3、字符移动得 1。

**查上游实现后明白这条性质在 SubText 的命名下无法表达**：

- 上游 `moveWordRight` 内部调 `nextWord`，与 `moveWordForward` **是同一个行为**（两个名字，
  一套实现）
- SubText 的 `MoveRight` 是字符移动（`next_boundary`），对应的是上游的 `moveRight`，不是
  `moveWordRight`

名字相近但语义不同。测试删掉，矩阵记下「不适用」及原因，避免后续轮次重复尝试。

### 覆盖清单的修正

| 类别 | 数量 |
| --- | --- |
| 有对应测试且通过 | 41 |
| 记录为已知差异 | 8 |
| 纯渲染层 | 1 |
| 不适用（命名语义不同） | 1 |

上一轮我把 `insertionIndicators*` 整条归为渲染层，这轮又发现一条「看着能测、其实前提不成立」
的用例。**上游用例的可测性要逐条判断，不能按文件名或测试名归类。**

### 发布队列

v0.7.113 已确认发布（10 产物）。v0.7.114 在排队。串行策略有效，但 GitHub API 抖动严重，
每轮只能推进一到两个版本。

## [0.7.120] — 2026-12-06

### 软换行行尾的步进与 affinity（编辑区对账第五十一轮）

上游 `insertionIndicatorsAfterMovingForwardToSoftWrappedLineEnd` 有三条断言：

1. `insertionRanges == [lineEnd..<lineEnd, offset+lineEnd..<offset+lineEnd]`
2. `selectionAffinity == .downstream`
3. `insertionIndicators` 的坐标等于字形矩形

前几轮我把整条用例归为「纯渲染层」跳过了。这轮重看才发现**前两条是可测的**——只有第三条
是坐标计算。

新增 `stepping_right_at_a_wrap_end_sets_trailing_affinity`：两个光标各在自己那一行的
「换行行尾前一个字节」，按 → 后都落在行尾。与上游第 1 条断言一致。

覆盖清单从「41 通过 / 8 差异 / 2 渲染层」更新。

### 一处修正

上一轮我在盘点里写「`insertionIndicators*` 两条为纯渲染层」——**这个判断过粗**。一条用例里
往往既有可测的行为断言，也有不可测的渲染断言，应当逐条断言看，而不是整条归类。

### 发布队列

一次性 dispatch 三个版本，结果两个被立即取消、只有一个在跑——再次验证了「必须串行」。
现在等这一个完成再派下一个。

## [0.7.119] — 2026-12-06

### 修复：RTL 文本中按词删除（编辑区对账第五十轮）

上一轮修好了 RTL 扩选，这一轮把同一规则用到删除上。

上游 `BidiSelectionTests.deleteWordForward`：`"abc שלום.עולם def"` 光标在 3 按词删除应得
`"abc def"`。上游实现是 `moveWordForwardAndModifySelection` + `deleteForward`——**先扩选再删除**，
所以继承了扩选的 RTL 规则。

**修复**（fork `df897c3`）：

- `next_end_of_word_at` 拆出 `word_end_at(offset, skip_rtl_separators)`
- 删除路径（`next_word_delete_end_at`）传 `true`
- 还要**吃掉 RTL 段末尾的空格**：终点从 21 变 22，否则结果会是 `"abc  def"`（两个空格）

fork 单测三条：删除终点 4→22、纯移动 4→12、LTR 删除 0→3。
UI 层 `forward_word_delete_crosses_the_rtl_run` 得 `"abc def"`。

### 两轮同一根因，一次比一次快

| 轮次 | 内容 | 结果 |
| --- | --- | --- |
| 48 | 找到 RTL guard 的写法 | 作用域错，回退 |
| 49 | 限定到扩选 | 成功 |
| **50** | 同一规则用到删除 | 成功，一轮内完成 |

第 48 轮回退时写下的「guard 只应作用于扩选路径」这条结论，让后两轮各自只花一轮。
**回退时把下一步写清楚，回报是复利的。**

## [0.7.118] — 2026-12-06

### 修复：RTL 文本中按词扩选（编辑区对账第四十九轮）

上一轮找到了修法但作用域错了。这一轮限定作用域后成功。

上游 `BidiSelectionTests.modifySelectionByWord`：`"abc שלום.עולם def"` 光标在字节 21 按 ⇧⌥←
应得 `4..<21`（跨过整个 `שלום.עולם`）。

**上一轮错在哪**：把 RTL guard 放在共用的 `trim_word_delimiter` 里，于是纯移动也跳过了
`.`。上游的 `canModifySelectionCharacterwise`（`isLeftToRight(in:)`）**只出现在
`moveWordAndModifySelection`**，纯移动仍按 `.,:` 断词。

**修复**（fork `1300111`）：

- `word_start_at(offset, skip_rtl_separators)`：新增参数
- 用 `unicode-bidi`（gpui-base 已依赖的 0.3.18）判断区间内是否有 RTL 字符
- 纯移动传 `false`，扩选传 `true`

fork 单测四条全过：纯移动 21→13、扩选 21→4、LTR 文本两条路径都 7→4。
UI 层 `word_selection_walks_through_rtl_text` 得 `4..21`，LTR 的
`word_movement_stops_at_the_coteditor_delimiters` 与 `backward_word_movement` 均无回归。

### 两轮的配合

上一轮回退时把结论写清楚了——「guard 只应作用于扩选，不动纯移动」。这一轮直接照着做，
一次成功。**回退时把「下一步该做什么」写进矩阵，比只写「试过不行」有用得多。**

## [0.7.117] — 2026-12-06

### RTL 词边界：找到正确方向，但作用域弄错了（编辑区对账第四十八轮）

这一轮第一次真正摸到这条差异的修法，虽然没成，但方向确认了。

上游源码里的关键注释：

```swift
// skip modifying the selection in bidirectional text
// -> Additional word boundaries may be not so necessary in RTL text.
guard self.canModifySelectionCharacterwise(...) else { return }
```

`canModifySelectionCharacterwise` 问的是 `isLeftToRight(in:)`——区间里有没有 RTL 字符。

**实现**：在 `trim_word_delimiter` 里加 RTL guard（用 gpui-base 已依赖的 `unicode-bidi 0.3.18`
判断 bidi class），区间含 RTL 字符就跳过 `.,:` 修正。

**fork 内单元测试通过**：

- `previous_start_of_word_at(21) == 4`（跨过整个 `שלום.עולם`）✅
- `previous_start_of_word_at(7) == 4`（`foo.bar` 仍停在点后）✅

**但 UI 层三条 RTL 用例全变**：`⌥→` 从 8 直接跳到 9，而不是 17。

**原因**：上游的 `canModifySelectionCharacterwise` 只出现在 `moveWordAndModifySelection`
（扩选）里，**纯移动**（`moveWordForward` / `moveWordLeft`）不经过它——纯移动仍按 `.,:`
断词。我把 guard 放在了共用的 `trim_word_delimiter` 里，等于把扩选的规则套到了移动上。

改动已回退。下一步很清楚：把 guard 限定在扩选路径（`select_to_previous_word_start` 等），
不动纯移动。

### 说明

这轮虽然回退，但比前几轮的「记录差异」进了一步：**从「不知道怎么写」变成「知道写在哪、写错了作用域」**。
矩阵已记下这个结论，下一轮可以直接动手。

## [0.7.116] — 2026-12-06

### U+2028 行模型：确认局部改动无效（编辑区对账第四十七轮）

这是剩余最大的缺口。本轮尝试找一条低风险路径，结论是**没有**。

上游 `deleteToEndOfLineBeforeNonCRLFLineEnding` / `deleteToEndOfParagraphAtNonCRLFLineEnding`
（参数为 U+2028 与 U+0085）：这两个字符是行尾，⌃K 应停在它们之前。

想法：不改行模型，只让边界计算识别它们。查了依赖链：

```
paragraph_end_at(offset)
  → self.text.offset_to_point(offset).row      ← ropey 的 LF 行模型
  → self.line_contents_end_at(line_end_offset(row))
```

`line_contents_end_at` 是自建的、只剥离 `\r`/`\n`，看起来可以扩展。但**上一级就不对**：
U+2028 不构成 ropey 的行边界，`offset_to_point` 把它算在同一行内，`line_end_offset` 返回的是
整个文本末尾。所以剥离逻辑改得再对，行归属仍是错的。

ropey 的 `LineType` 只有 `LF` 与 `LF_CR`，没有 U+2028/U+0085。真正的修法只能在 gpui-base
自建行边界——`rope_ext.rs` 里 5 处 `LineType::LF`，其调用方共 144 处（第 17 轮统计）。

矩阵已更新，写明「局部改动无效」的推理链，避免后续轮次重复尝试同一条路。

### 这一轮的价值

没有产出代码，但**排除了一个看似可行的方向**。前几轮的经验是：一个「看起来能局部修」的想法，
如果不先验证依赖链，会在改完之后才发现无效——那样既浪费改动，也可能引入回归。
这轮花在阅读依赖链上的时间，省下的是后面更贵的试错。

## [0.7.115] — 2026-12-06

### 上游编辑区测试覆盖盘点（编辑区对账第四十六轮）

把上游四个测试文件逐个数了一遍，确认对账进度：

| 文件 | 用例数 | 状态 |
| --- | --- | --- |
| `CursorMovementTests` | 37 | 主要用例已覆盖；剩余为软换行插入指示器（渲染坐标）与 U+2028/U+0085 行尾（行模型缺口） |
| `MultiCursorEditingTests` | 4 | 4 条全部覆盖（本轮前完成） |
| `BidiSelectionTests` | 5 | 3 条通过、2 条记录差异（同源于 RTL 段内 `.` 断词规则） |
| `TextKeyBindingInputTests` | 3 | 3 条全部覆盖（第 31、32 轮） |
| `LayoutManagerTests` | 2 | 纯渲染层，无等价接口 |

合计 51 个用例：38 个有对应测试且通过，10 个记录为已知差异并钉住现状，3 个为纯渲染层跳过。

### 为什么先做盘点

前面 45 轮都是「挑一条用例 → 测 → 记录」，没有整体视图，所以每轮开始都要重新找「还剩什么」。
这轮把 51 条一次性列清楚，写进矩阵，后续轮次可以直接看清单判断进度，不必重复翻上游文件。

### 一个必须承认的现状

剩下 10 条已知差异中，多数不是「没实现」，而是**两种模型的差异**：

- RTL 段内的词边界（AppKit 原生 vs UAX #29 + 自定义分隔符）
- U+2028/U+0085 行尾（ropey 行模型只认 LF/CR）

这两类要真正对齐，都需要改造底层模型，而不是补一条测试。矩阵里已分别写明根因与影响面。

## [0.7.114] — 2026-12-06

### 双向文本的词选择：与词删除同源（编辑区对账第四十五轮）

上游 `BidiSelectionTests.modifySelectionByWord`：`"abc שלום.עולם def"` 光标在字节 21 按 ⇧⌥←，
应得 `4..<21`（跨过整个 `שלום.עולם`）。

SubText 得 `13..21`——停在 `.` 后的 `עולם` 起点。光标在 6 时上游**向右**扩到 `6..<21`（RTL
逻辑序），SubText 向左扩到 `4..6`。

**这两处都是第 20 轮那条 `deleteWordForward` 差异的同一个根因**：上游在连续 RTL 段内不把 `.`
当作词边界，而 SubText 统一按 `.,:` 规则处理。所以没有重复调查，直接并到同一行记录。

`word_selection_walks_through_rtl_text` 钉住两个实测值，矩阵新增一行并注明同源。

### 说明

这轮没有再花时间尝试修复。前面几轮的经验是：`.,:` 规则与「RTL 段内不断词」两条规则在
UAX #29 层面就冲突（第 21、22 轮各试过一次，都顾此失彼）。**已知同源的差异，先记录清楚，
比再试一次更有价值。**

## [0.7.113] — 2026-12-06

### 字素簇删除：修好了，根因是测试写错名字（编辑区对账第四十四轮）

这条用例前后花了四轮。最终结论：**实现一直是对的，测试拿错了 action。**

`cx.dispatch_action(window, Delete)` 里的 `Delete` 解析到 SubText 自己的
`actions::edit::Delete`（⌘⌫，删到行首），而不是编辑器内核的前向删除。写成完整路径
`gpui_kit::base::input::Delete` 后一次通过：

- 单光标 0 → `"a👍🏽"`（🐕 整体删除）
- 双光标 0 与 5 → `"a"`（🐕 与 👍🏽 各整体删除）

矩阵从 ⚠️ 升级为 🔁。

### 四轮的定位轨迹

| 轮次 | 结论 |
| --- | --- |
| 38 | 「待查」 |
| 39 | 「UI 层」 |
| 40 | 「两个同名 Delete」 |
| 43 | 「多范围删除的第一段」 |
| **44** | **测试写错 action 名，实现正确** |

中间三轮的推断都是错的。真正有效的一步是这轮做的：**先测单光标**。单光标一旦通过，
问题就只剩「多光标合并」；而单光标也通过时，唯一剩下的解释就是「我调的不是那个函数」。

### 教训

前三轮我一直在猜「差异在哪一层」，却从没检查过**测试里那个名字指向谁**。当同一个名字在
两个模块都存在时（`actions::edit::Delete` 与 `input::Delete`），Rust 的 glob import 会静默
选中其中一个。**测试里遇到跨模块同名 action，一律写完整路径。**

## [0.7.112] — 2026-12-06

### 字素簇删除：现象精确化（编辑区对账第四十三轮）

上一轮把差异归到「UI 层」。这一轮用完整路径 `gpui_kit::base::input::Delete` 再测，现象更清楚了：

| 环境 | 结果 |
| --- | --- |
| fork 内 `state.delete(&Delete)`，光标 0 与 5 | `"a"` ✅ 与上游一致 |
| UI 层 `dispatch_action(input::Delete)`，同样光标 | `"🐕"` ❌ |

文本（`"🐕a👍🏽"`）与光标（`[0..0, 5..5]`）都已断言正确。`"🐕"` 意味着**光标 0 没删、光标 5 删了
`👍🏽`**——差异出在 `delete_selections` 处理多个范围时的**第一段**。

矩阵记下这条精确现象与下一步（在 fork 内用同一组光标调 `delete` 并打印 `kill_ranges`）。

### 说明

这轮没修成，但把「UI 层差异」缩小到了「多范围删除的第一段」。这比上一轮的描述又精确一层。
三轮下来这条用例的定位从「未知」→「UI 层」→「第一段范围」，虽然慢，但每次都在收敛。

## [0.7.111] — 2026-12-06

### 修复：⌘⌫ 只删一个字符（编辑区对账第四十二轮）

上游菜单项 "Delete" 带 ⌘⌫ 键等价物，行为是 `deleteToBeginningOfLine`——删到**行首**。
SubText 只删**一个字符**。

### 诊断：上一轮的结论是错的

上一轮我判断「有两个同名的 `Delete`，UI 层走的是后向删除」。这一轮用探针逐个 dispatch：

```
line="alpha beta\ndelta"  word="alpha beta\ndelta"  key="alpha beta\ndelta"
```

三条路径**完全一致**。这说明 `input::DeleteToBeginningOfLine` 本身就在删一个词——不对，
进一步在 fork 内单测才发现它其实是**对的**（`"alpha beta\ngamma delta"` 光标 17 → `"alpha beta\ndelta"`）。

我之前的期望值算错了：光标 17 在 `delta` **之前**，删到行首正好是 `"gamma "`，不是整行。

真正的问题很简单：`keymap.rs:154` 给 `actions::edit::Delete` 绑了 ⌘⌫，覆盖了 gpui-base 自己给
`DeleteToBeginningOfLine` 的绑定；而 `delete_backward` 走的是 app 自己的 `textops` 路径，
与 gpui-base 无关。

### 修复

- `textops::delete_to_beginning_of_line`：删到行首；有选区时整体删除
- `workspace.delete_backward` 改用它

验证：`"alpha beta\ngamma delta"` 光标 17 → `"alpha beta\ndelta"`、光标 11；光标 22 → `"alpha beta\n"`。
core 单测覆盖行中、行首、文档首、有选区四种情形。

### 教训

这两轮我在「两个 Delete」「三个来源」上绕了很久，真正的原因只是**我的期望值算错了两次**
（先是把光标位置当成行尾，后是没算准 `delta` 的起点）。**每次下「实现有缺陷」的结论前，
先把期望值用字节表核对一遍。**

## [0.7.110] — 2026-12-06

### ⌘⌫ 的第三个来源（编辑区对账第四十一轮）

上一轮发现「两个 Delete」。这一轮想修 ⌘⌫ 的语义，结果发现了**第三个来源**。

尝试：新增 `textops::delete_to_beginning_of_line`，把 `workspace.delete_backward` 改用它。

实测：`"alpha beta\\ngamma delta"` 光标 17 按 ⌘⌫，得 `"alpha beta\\ndelta"`——删掉的是
`"gamma "`，**一个词**。既不是单字符（改前）、也不是到行首（改后）。

所以 ⌘⌫ 实际走的既不是 `actions::edit::Delete`，也不是我刚改的路径。查证：

| 绑定位置 | 目标 | 语义 |
| --- | --- | --- |
| `keymap.rs:154` | `actions::edit::Delete` | 经 dispatch → `delete_backward` |
| gpui-base `state.rs:191` | `input::DeleteToBeginningOfLine` | 到行首 |
| 实际观察 | ？ | **删一个词** |

三条都对不上「删一个词」。改动已回退，矩阵记下这个三方冲突与实测值。

### 一条方法论

这一轮的错误是**在没确认「谁真正处理这个键」之前就改代码**。正确顺序应该是：先加日志或
用 `dispatch_action` 直接调候选 action，确认哪条路径生效，再改那一条。

前几轮「先打印中间值」的经验在这里同样适用，只是这次的「中间值」是**事件路由**而不是数据。

## [0.7.109] — 2026-12-06

### 找到「两个 Delete」——UI 层差异的根因（编辑区对账第四十轮）

上一轮把差异缩小到「UI 到 input 之间某一层」。这一轮定位到了：**有两个同名的 `Delete`**。

| 名字 | 位置 | 语义 |
| --- | --- | --- |
| `gpui_kit::base::input::Delete` | 编辑器内层 | **前向**删除（`state.delete`），与上游 `deleteForward` 一致 |
| `actions::edit::Delete` | SubText 自己的 action | 经 `bridge.rs` → `"Delete"` → `dispatch.rs:144` → `self.delete_backward(...)`，**单字符后向**删除 |

测试里 `cx.dispatch_action(window, Delete)` 用的是后者，所以测的根本不是 gpui-base 的删除逻辑。
这解释了为什么 fork 内 `state.delete(&Delete)` 得 `"a"`、UI 层却得 `"🐕"`。

### 顺带发现一条真实缺陷

`Edit > Delete` 绑定 ⌘⌫（`keymap.rs:154`）。macOS 标准与上游 CotEditor 的 ⌘⌫ 都是**删到行首**
（`deleteToBeginningOfLine`），而当前实现调用 `delete_backward` 只删**一个字符**。

这条未修：需要先确认 `textops` 是否已有「删到行首」的等价实现（目前只看到 `delete_backward`、
`delete_lines`、`delete_duplicate_lines`），再决定是补函数还是接 gpui-base 的
`DeleteToBeginningOfLine`。矩阵已写明。

### 一条方法上的收获

前两轮我一直在 UI 层反复试。这一轮只做了一件事：**读 `bridge.rs` 里那个名字的映射**。
一个 `grep` 就找到了「同名不同物」这个根因。

**排查差异时，先确认两侧说的是不是同一个东西**——这比在任一侧调参数快得多。

## [0.7.108] — 2026-12-06

### 字素簇删除：范围已缩小（编辑区对账第三十九轮）

上一轮记了「待查」。这一轮按正确方法（先在 fork 内打印中间值）把范围缩小到一层。

`"🐕a👍🏽"`（🐕 0..4、`a` 4、👍🏽 5..13），双光标 0 与 5，上游期望 `"a"`：

| 层级 | 结果 |
| --- | --- |
| 光标落点（UI 层断言） | `[0..0, 5..5]` ✅ |
| 删除范围（fork 内） | `[0..4, 5..13]` ✅ 正是 🐕 与 👍🏽 |
| fork 内 `state.delete(&Delete)` | `"a"` ✅ **与上游一致** |
| UI 层 `dispatch_action(Delete)` | `"🐕"` ❌ |

**gpui-base 的删除逻辑是对的，差异出在 UI 到 input 之间某一层。** 而且 `Delete` 不在 app 的
文本命令表（`text_commands.rs`）里，说明不是 app 层的拦截。

矩阵记下这条精确分层，下一步应在 `bridge.rs` 的 `on_action` 与 `workspace.dispatch` 之间加日志。

### 方法生效

上一轮我跳过 fork 单元测试直接写 UI 测试，两次都算错偏移。这一轮先在 fork 内断言
光标、删除范围、删除结果三样，**一个测试就排除了 gpui-base 层**。这是第三次验证「先在最内层
打印中间值」的有效性。

## [0.7.107] — 2026-12-06

### 多光标删除字素簇：记录待查（编辑区对账第三十八轮）

上游 `multipleDeleteRemovesWholeGraphemeCluster`：`"🐕a👍🏽"` 双光标删除后应得 `"a"`。

本轮没测通，两次尝试得到不同结果：

| 光标设置 | 结果 |
| --- | --- |
| 0 与 4 | `"👍🏽"`（删了 🐕 和 a） |
| 0 与 5 | `"🐕"`（只删了 👍🏽 与 a？） |

两次都不等于上游的 `"a"`，而且第二次的结果看起来不像是「两个光标各删一个」——说明
`add_selection` 对多字节偏移的吸附行为与我的假设不同。

**这一轮的偏移换算又错了两次**：先按字节 4 算（应为 UTF-16 的 3），再按 UTF-16 3 → 字节 5
算对了却仍不对。根本原因是我**没有先在 fork 内打印实际光标位置**就写 UI 测试——这正是前面
几轮反复强调的方法，这轮又跳过了。

矩阵记 ⚠️ 并写明两次实测值与下一步（先在 fork 内打印 `selection_ranges()`）。测试未保留。

## [0.7.106] — 2026-12-06

### 行尾删除合并两行（编辑区对账第三十七轮）

上游 `deleteToEndJoinsLinesWithSingleCursor` / `...WithMultipleCursors`：
`"abc\\r\\ndef\\r\\nghi"` 光标在 3（第一行行尾）时，⌃K 得 `"abcdef\\r\\nghi"`；再加一个光标在 8，
得 `"abcdefghi"`，光标 `3` 与 `6`。

SubText 两种情形都一致。新增 `line_end_delete_joins_lines_through_a_crlf`。

这条是**上一轮修复的直接验证**：0.7.105 之前，行尾光标的删除范围是空的，换行符不会被删掉；
现在能正确合并两行，且 CRLF 作为整体处理。

### 一条验证链的闭合

| 轮次 | 事件 |
| --- | --- |
| 第 9 轮（0.7.82） | 加软换行行尾 guard，只测「无事可做」 |
| 第 36 轮（0.7.105） | 发现 guard 范围过宽，行尾不删换行；收窄并修复 |
| 第 37 轮（本轮） | 用上游的「合并两行」用例确认修复正确 |

一个 guard 写宽了 19 轮才被发现，但发现后两轮内就完成了「定位 → 修复 → 上游用例验证」的闭环。

## [0.7.105] — 2026-12-06

### 修复：行尾光标按 ⌃K 不删换行符（编辑区对账第三十六轮）

上游 `deleteToEndOfLineMergesDeletionRanges`：`"abcdef\\nlast"` 光标在 2 和 6（行尾）时，
⌃K 应得 `"ablast"`——行尾光标的删除范围是**换行符本身**。

SubText 得 `"ab\\nlast"`：换行符留下了。

**根因**：0.7.82 为「软换行行尾删除应无事可做」加的 guard 范围过宽——

```rust
if soft_wrap && is_code_editor() && line_end_at(offset, affinity, true) == offset {
    return offset..offset;
}
```

它把**逻辑行尾**也算进了「无事可做」。但软换行的行尾与逻辑行尾是两回事：前者确实没有内容可删，
后者应当删除换行符以合并下一行。

**修复**（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `879eb70`）：guard 加
`&& offset < contents_end`，只在「后方还有内容」时返回空范围。

验证：

- fork 单元测试 `test_line_end_caret_deletes_the_ending`：删除范围 `[2..6, 6..7]`
- UI 测试 `line_end_deletes_merge_at_the_line_end`：LF 与 CRLF 都得 `"ablast"`，光标 `2..2`
- 0.7.82 / 0.7.88 的三条软换行测试**全部无回归**

### 这条缺陷潜伏了 19 轮

0.7.82（第 9 轮）加那个 guard 时，只测了「软换行行尾删除应无事可做」，没测「逻辑行尾应删换行」。
两条行为相邻，guard 一写宽就同时命中。**加 guard 时应当同时写出它不该命中的相邻情形。**

## [0.7.104] — 2026-12-06

### CRLF 内部的光标位置：等价但机制不同（编辑区对账第三十五轮）

上游 `deleteToEndOfLineBetweenCRAndLF`：`"ab\\r\\ncd"` 的光标可以停在字节 3（`\\r` 与 `\\n`
之间），在那里 ⌃K 不删任何东西。

SubText 实测得 `"acd"`——CRLF 被整个删掉。一度判为缺陷，但在 fork 内写单元测试后看清：

```
add_selection(3..3) 之后实际是 [1..1, 2..2]
```

`cursor_boundary` 把字节 3 **向左吸附到 2**——SubText 根本不允许光标停在 CRLF 内部。所以是
光标 2 在按 ⌃K，删到行尾（整个 CRLF）。

**两者都保证不产生半个换行**，用户可见结果一致。SubText 的做法更严格：不让光标进入非法位置。

矩阵新增一行，标 🔁（等价实现，机制不同）并写明原因。测试未保留——无法构造上游那个中间态。

### 这条用例的曲折

第 15 轮（20 轮前）我曾试过这条，探针没有任何输出就放弃了。当时的结论是「未验证」。
现在回头看：探针没输出是因为 cargo 缓存没重建（后来在第 17 轮踩过同样的坑）。**如果当时
坚持用单元测试而不是 UI 探针，20 轮前就能得到今天这个结论。**

## [0.7.103] — 2026-12-06

### 段落删除的边界用例（编辑区对账第三十四轮）

三条用例，全部与上游一致：

| 上游用例 | 结果 |
| --- | --- |
| `deleteToEndOfParagraphPreservesCursorAtDocumentEnd` | `"abc\\ndef"` 双光标（1、7）⌃E 得 `"a\\ndef"`，光标 `1`、`5`——文档末尾的光标保留 |
| `deleteToBeginningOfParagraphWithSingleCursor` | 光标 17 ⌃U 得 `"alpha beta\\ndelta\\nepsilon zeta"`，光标 11 |
| `deleteToBeginningOfJoinsLinesWithSingleCursor` | `"abc\\r\\ndef\\r\\nghi"` 光标 5 ⌃U 得 `"abcdef\\r\\nghi"`，光标 3——整个 CRLF 被删 |

新增 `paragraph_end_delete_keeps_a_caret_at_the_document_end`、
`paragraph_back_delete_removes_to_the_line_start`、
`paragraph_back_delete_at_a_line_start_joins_lines`。

第二条与第三条合起来说明：⌃U 在行中删到行首、在行首删整个换行——这是同一个命令的两种落点，
而 CRLF 始终作为整体处理（0.7.84 修的就是这一点）。

## [0.7.102] — 2026-12-06

### 段落删除的两条用例（编辑区对账第三十三轮）

**`deleteToEndOfParagraphKeepsKillBufferWithCRLF`：与上游一致。** `"abc def\\r\\nghi"` 光标在 3，
第一次 ⌃E 得 `"abc\\r\\nghi"`，第二次删掉 CRLF 得 `"abcghi"`，一次 ⌃Y 恢复
`"abc def\\r\\nghi"`——kill buffer 跨 CRLF 累积。新增
`paragraph_kills_across_a_crlf_yank_as_one`。

**`deleteToBeginningOfParagraphWithMultipleCursors`：与上游一致。**
`"alpha beta\\ngamma delta\\nepsilon zeta"` 双光标（17、31）按 ⌃U 得
`"alpha beta\\ndelta\\nzeta"`，光标 `11` 与 `17`。新增 `paragraph_back_delete_handles_two_carets`。

两条都是既有实现已经正确的行为——补测的意义在于把它们**钉住**，避免将来重构时悄悄改变。

### 发布队列：确认了机制

v0.7.91 重跑后成功，且被 GitHub 标为 **Latest**。这说明之前的取消不是发布失败，而是
**并发排队被挤掉**。现在采用「一次只重跑一个、等它完成再下一个」的方式，已验证有效。

## [0.7.101] — 2026-12-06

### `TextKeyBindingInputTests` 全部覆盖（编辑区对账第三十二轮）

上游这个文件共 4 个用例，本轮补上最后一个：

**`unassignedKeyUsesStandardInput`**：`"first\\nabc def\\nlast"` 光标在 10，按 `x` 应插入并停在 11。
SubText 一致，新增 `an_unbound_key_still_types`。

四个用例的覆盖情况：

| 上游用例 | SubText |
| --- | --- |
| `assignedKeys`（Home/End 与 Shift 组合） | `home_and_end_reach_the_line_boundaries`（上一轮） |
| `suppressedKeys`（⌘←/⌘→ 不再移动） | 已由 keymap 层覆盖 |
| `unassignedKeyUsesStandardInput` | `an_unbound_key_still_types`（本轮） |
| `passThrough`（无关事件仍走文本系统） | 同上 |

矩阵新增一行，标明该文件已全数覆盖。

### 发布队列的处置

连续多轮出现「重跑 A 时 B 又被取消」。根因是每次重跑都创建新的排队项，与仍在运行的版本
互相挤占，而这个仓库的 Release workflow 没有 concurrency 保护。

**改为每轮只推一个版本，确认完全发布后再推下一个。** 代码对账是目标核心，不应被发布队列
拖住节奏；发布按序补齐即可。

## [0.7.100] — 2026-12-06

### Home / End 键位边界（编辑区对账第三十一轮）

上游 `TextKeyBindingInputTests.assignedKeys`：`"first\\nabc def\\nlast"` 光标在第二行时，
Home 到字节 6、End 到 13，⇧Home 选 `6..<10`、⇧End 选 `10..<13`。

SubText 四项**全部一致**。新增 `home_and_end_reach_the_line_boundaries`。

### 一次「差点写错期望值」

我一开始按「End 应到行内容端」写断言 12，实测 13。这次我没有立刻改实现，而是先回上游看——
**13 正是上游的期望值**。`MoveEnd` 到的是行尾（含换行符之前的位置），不是我以为的内容端。

这是本轮的第三次同类情形（前两次是词边界、按字符扩展选区）：**实测与预期不符时，先回上游
核对预期值，再决定改谁**。这条已经稳定成为流程。

### LayoutManager 用例：暂不覆盖

上游 `LayoutManagerTests` 两个用例都测悬挂缩进与按词换行的**渲染层回调**
（`shouldBreakLineByWordBeforeCharacterAt`），SubText 的软换行是自建宽度测量，没有等价接口。
强行覆盖只能测到别的东西，故跳过并在矩阵说明。

## [0.7.99] — 2026-12-06

### 不变量测试：第二个光标不影响第一个（编辑区对账第三十轮）

上游 `moveParagraphAndModifySelectionMatchesMultipleCursors` 是个**性质测试**：对每个光标位置、
每种段落选择命令序列，单光标与多光标的**第一个光标落点必须相同**。

按这个形状写 `a_second_caret_does_not_change_the_first`：

- 7 个位置（含两处段落边界：7、8、15、16）
- 4 种序列：`[前]`、`[前, 前]`、`[后, 前]`、`[前, 后]`
- 共 28 组合，全部通过

这类测试比逐例断言更有价值：它不预设某个具体落点，只要求「多光标不改变单光标语义」——
这正是多光标实现最容易破坏的性质。

### 发布队列

发现 v0.7.94–v0.7.98 的发布**全部被取消**。原因是连续推送多个标签后 GitHub 并发限制把排队
中的运行挤掉。改为**串行重跑**：确认前一个完成再启动下一个。

## [0.7.98] — 2026-12-06

### 按字符扩展选区：上一轮的「差异」是测试错误（编辑区对账第二十九轮）

上一轮记录：`"שלום\nעולם"` 双光标按 ⇧⌃B，第二个光标从字节 14 退到 11（跨 3 字节）。
这一轮证明**实现是对的，测试构造错了**。

方法照旧：先在 gpui-base 内写单元测试。

```
previous_boundary(14) == 13     ✅
next_boundary(13) == 15         ✅
```

边界函数正确。再在 fork 内复现双光标场景，并打印设置后的实际选区：

```
active = 2, selections = [(2,2,2), (13,13,13)], previous_boundary → [0, 11]
```

**光标根本没停在 14，而是 13。** 我把光标设在字节 14——那是 `ל`（13-14）的**中间字节**，
`add_selection` 把它向下吸附到字符边界 13。从 13 后退自然到 11，跨 2 字节，完全正确。

改用合法边界 13 重写测试：

- ⇧⌃B：`[0..2, 11..13]`
- ⇧⌃F：`[0..2, 11..13]`

与上游一致。矩阵从 ⚠️ 升级为 🔁。

### 这一轮真正的教训

上一轮我把「实测值与期望不符」直接判为实现缺陷。实际是**测试把一个非法的字节偏移当成了合法光标位置**。

以后写含多字节字符的测试，**先确认每个偏移都是字符边界**——用 `s.encode()` 打印字节表，
或让测试先断言 `text.is_char_boundary(offset)`。这条比「算对偏移」更根本：算错了至少还能
从断言里看出来，而非法偏移会被库静默吸附到别处，症状看起来像实现 bug。

## [0.7.97] — 2026-12-06

### 边界光标删除与按字符扩展选区（编辑区对账第二十八轮）

**`multipleDeletePreservesBoundaryInsertions`：与上游一致。** `"ab"` 中光标在 0 和 2，
前向删除得 `"b"`、后向删除得 `"a"`，两个光标都保留在 `0` 和 `1`。新增
`boundary_carets_survive_a_delete`。

**按字符扩展选区：发现一处待查。** 上游 `moveBackwardAndForwardModifySelectionInLogicalOrder`
在 `"שלום\nעולם"` 上按字符扩展。实测第一个光标（拉丁文 `0..2`）正确，第二个光标在字节 14
后退一格应得 `13..14`（跨过 `ל` 的 2 字节），实际得到 `11..13`——跨了 3 字节。

希伯来文的字素边界处理有问题，可能与 `cursor_boundary` 的 `Bias` 有关。本轮没定位，
测试未保留（写一个明知会失败的测试没有价值），差异记进矩阵并写明实测值。

### 又一次偏移算错

我第一版期望写成 `12..14`，是把 Python 的字符索引当成了字节索引——`python3 -c "s[9]"` 返回
的是第 10 个**字符**，不是字节 9。改用 `s.encode()` 逐字节打印才看清
`\n` 在 8、`ע` 在 9-10、`ו` 在 11-12、`ל` 在 13-14、`ם` 在 15-16。

**这是第七次在 UTF-16/UTF-8/字符索引上算错。** 规则应当固定下来：涉及非 ASCII 的偏移，
一律用 `s.encode()` 打印字节表，不用 `s[i]`。

## [0.7.96] — 2026-12-06

### 记录 ⌥↑ 的命令模型差异（编辑区对账第二十七轮）

上游 `moveToBeginningOfPreviousParagraphInRTL` 的注释写得很清楚：它**不是**测一个命令，而是
「emulate Option-↑ that invokes `moveBackward(_:)` and then `moveToBeginningOfParagraph(_:)`」。
storyboard 把 ⌥↑ 绑成**两个命令的序列**。

- 上游：从第三行中部先退一格，再取所在段首 → 上一段开头（`"שלום\nעולם\nטוב"` 字节 9）
- SubText：`MoveParagraphBackward` 是单步命令 → 停在**本行**行首（字节 18）

两者都不是错的实现，但用户按 ⌥↑ 得到的落点不同。

**没有改**：复刻需要让 ⌥↑ 触发两步序列，而 SubText 的键位表是「一键一动作」结构
（`resources/menu.json` → `tools/generate_menu.py` → `keymap.rs`）。改动会波及生成器与
50 条文本命令表的一致性测试，超出本轮范围。记进矩阵 ⚠️ 并写明原因。

### 一条自我修正

这轮先写了一条直接 dispatch `MoveParagraphBackward` 的测试，期望 9，得到 18。一度想改实现去
凑 9——但读了上游注释才发现**测的根本不是同一个东西**。测试构造错了，不是实现错了。
把测试删掉、改记矩阵，比改实现去迎合一个错误的测试更对。

## [0.7.95] — 2026-12-06

### 修复：行首跳转缺少缩进停靠（编辑区对账第二十六轮）

上一轮记录了这条差异就回退了。这一轮修好了。

上游 `modifySelectionInLeftToRightText`：`"    abc.def ghi"` 光标在 11，⇧⌘← 到 `4..<11`
（缩进之后），再按一次到行首。上游的 `locationOfBeginningOfLine` 是三级阶梯：视觉行首 →
缩进之后 → 逻辑行首。

**上一轮为什么没修成**：我把缩进停靠加在 `start_of_line_at` 的**外层**，但它默认开启软换行，
函数先走 `soft_wrap` 分支并在里面 `return visual_start`，外层代码根本执行不到。

这一轮按上一轮的教训，**先在 gpui-base 内写单元测试直接调 `start_of_line_at`**：

```
start_of_line_at(11, false) == 0   // 期望 4
```

一个断言就确认「路径没走到」，随后打出 `(is_single_line, soft_wrap, indent_end_at(0))`
得到 `(false, true, 4)`——`soft_wrap` 是 `true`，问题定位到 wrap 分支。

修复（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `9ba50eb`）：
- 新增 `indent_end_at(start)`：返回行首缩进之后的偏移
- wrap 分支内也应用缩进停靠，外层保留同样判断

验证：

- fork 单元测试 `test_start_of_line_reaches_the_indent`：`11 → 4 → 0`
- UI 测试 `selection_extension_keeps_its_anchor`：`8..11`（词）→ `4..11`（缩进）→ `0..11`（行首）
- `extending_to_line_start_merges_a_caret_already_there` 无回归

### 方法确认

「先在最内层写能打印中间值的测试」连续两轮奏效（上一轮段尾扩选、这一轮行首缩进），
两次都是**一个断言定位根因**。这应当成为改 fork 的固定第一步。

## [0.7.94] — 2026-12-06

### 记录 Smart Home 行首差异（编辑区对账第二十五轮）

上游 `modifySelectionInLeftToRightText`：`"    abc.def ghi"` 光标在 11，⇧⌥← 到 `8..<11`，
⇧⌘← 到 `4..<11`。

SubText：词扩展 `8..11` **与上游一致**；行扩展到 0 而非 4。

根因在上游的 **Smart Home** 阶梯（`NSTextView+Selection.swift:52`
`locationOfBeginningOfLine`）：视觉行首 → **缩进之后** → 逻辑行首。SubText 的
`start_of_line_at` 只有后两级。

试过在 `start_of_line_at` 里加缩进停靠（并写好 `indent_end_at`），UI 测试仍得 0——说明
`select_to_start_of_line` 没有走那条路径。本轮没继续追，fork 回退到已验证 revision。

### 一条流程失误

这轮在验证 fork 改动前没有先确认「改动是否真的进入了被测代码路径」。上两轮的成功经验是
**先写能打印中间值的内层测试**，这轮跳过了这一步，直接改实现再跑 UI 测试，结果拿到 0 也
无法判断是逻辑错还是路径没走到。下次在 fork 里改 `start_of_line_at` 这类函数，先在
gpui-base 内写单元测试直接调它。

## [0.7.93] — 2026-12-06

### 修复：段尾扩选跳过空行（编辑区对账第二十四轮）

上一轮定位了根因但没修成。这一轮修好了。

上游 `moveParagraphForwardAndModifySelectionWithSingleCursor`：`"abc def\nghi jkl\n\nmno"`
光标在 2，逐次得到 `2..<7`、`2..<15`、`2..<16`、`2..<20`——**空行是独立一站**。

根因（上一轮已定位）：字节 16 属于第 1 行（`ghi jkl` 的末尾），`paragraph_end_at(16)` 仍得 15。
所以推进时算 `end + 1 = 16` 会原地打转。

修复（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `75b9e4b`）：

1. `next_paragraph_end_at` 不再用 `end + 1`，改为 `offset_to_point(end).row + 1` 的行首。
2. 该行段尾若不大于当前偏移（零宽空行），继续往下一行走。
3. `select_to_end_of_paragraph` 的推进条件从 `end == offset` 放宽为 `end <= offset`。

验证：

- fork 单元测试 `test_paragraph_walk_includes_the_empty_line`：`[7, 15, 16, 20]`
- UI 测试 `paragraph_selection_extends_one_stop_at_a_time`：`[2..7, 2..15, 2..16, 2..20]`，断言上游原值

### 过程

这轮先写 fork 单元测试把四站打出来，改一次跑一次，两次就对了。上一轮是「改 UI 层、跑全套 UI
测试、看差多少」——慢且看不出中间值。**先在最内层写能打印中间结果的测试**，比在 UI 层反复
试快得多。

## [0.7.92] — 2026-12-06

### 定位段尾扩选卡住的根因（编辑区对账第二十三轮）

上一轮把 `moveParagraphForwardAndModifySelectionWithSingleCursor` 记为已知差异。这一轮不猜了，
先把字节算清楚，再写探针测试。

`"abc def\nghi jkl\n\nmno"` 的字节：`\n` 在 15 和 16，空行是位置 16 的零宽行。上游四站是
`7, 15, 16, 20`。

用 gpui-base 自己的函数打出来：

```
paragraph_end_at(16) == 15      // 不是 16
next_grapheme_boundary(16) == 17
```

**根因**：`offset_to_point(16)` 把字节 16 归到**第 1 行**（`ghi jkl` 的末尾），不是空行。
所以 `paragraph_end_at(16)` 又算出 15——前进分支立刻原地打转。而 `offset_to_point(17)`
才进入空行之后的 `mno` 行，段尾是 20，于是 `max(next)` 版直接跳过 16 跳到 20。

已有的 `next_paragraph_end_at` 从 `end + 1` 找下一行，同样越过空行。

三次尝试（前进一个字素 / `max(next)` / 复用 `next_paragraph_end_at` 去掉换行）都没能同时
满足四站。**fork 已回退到已验证 revision**，矩阵补上根因，测试继续钉住现状。

### 这轮做对的一件事

前两轮我都是「改一版、跑测试、看差多少」；这一轮先算字节、再用单元测试把
`paragraph_end_at(16)` 的真实返回值打出来。**一个断言就定位了前两轮的全部猜测。**
下次遇到「改了没效果」，先打印中间值，别急着换写法。

## [0.7.91] — 2026-12-06

### 逐次扩选到段尾：记录差异（编辑区对账第二十二轮）

上游 `moveParagraphForwardAndModifySelectionWithSingleCursor`：`"abc def\nghi jkl\n\nmno"` 光标
在 2，⇧⌃E 逐次得到 `2..<7`、`2..<15`、`2..<16`、`2..<20`——**空行也是独立的一站**。

SubText 第一次到 `2..7` 后不再前进：活动端已在段尾时 `paragraph_end_at` 返回同一偏移。

试过两种改法：

| 改法 | 结果 |
| --- | --- |
| 已在段尾则前进一个字素 | 前两次对，第三次停在 15（空行段尾与换行起点同字节） |
| 取 `max(next)` | 直接跳到 20，**跳过**空行这一站 |

空行的段尾语义需要单独判据（`\n\n` 处段尾与下一段起点是同一个字节），本轮没找到同时满足
四站的写法。**fork 已回退到上一个已验证 revision**，`paragraph_selection_extends_one_stop_at_a_time`
钉住现状，矩阵记 ⚠️ 并写明两次尝试的结果。

### 说明

连续两轮在「连续推进类」命令上卡住（上一轮是词后退，这一轮是段落扩选），都是同一个形状：
**活动端已停在边界上时，下一次推进需要一个「严格前进」的判据**。上一轮的词后退靠「整段切分」
绕开了这个问题，这一轮没有等价的绕法——因为空行确实是零宽的一站。

## [0.7.90] — 2026-12-06

### 修复：词后退停在冒号后面（编辑区对账第二十一轮）

上一轮把这条记为「已知差异」并回退了改动。这一轮找到真正原因，**修好了**。

上游 `moveWordBackwardWithSingleCursor`：`"abc.def ghi:jkl"` 从末尾后退停靠 `12, 8, 4, 0`。
SubText 是 `12, 11, 8, 4`——先踩到 `:` 再跨过去。

根因是 UAX #29 的**切分对象**：`previous_start_of_word_at` 先 `slice(0..offset)` 再切分。
`:` 属 `MidLetter`，整段文本里 `ghi:jkl` 是一个词（起点 8），但截断成 `"abc.def ghi:"` 后
`:` 单独成段（起点 11）。改为对**整段文本**切分并按 offset 过滤，与上游 `nextWord` 一致。

**上一轮为什么没修成**：我为了保住自己早先写的 `"foo.bar"` 测试断言（后退到 4），放弃了
整段切分这个正确方向，转而去调 trim 的范围，结果每次修好一半又弄坏另一半。

这一轮先核对上游：`moveWordForwardWithSingleCursor` 期望 `0 → 3 → 7 → 11 → 15`，即 `.` 与
`:` 都是**前进**的停靠点；而后退要跨过 `:`。两者不对称是上游本来的设计，我的 `foo.bar`
断言则是照着旧实现写的，不是上游规格。改用整段切分后 `foo.bar` 后退仍是 `7 → 4 → 0`
（`trim_word_delimiter` 保留），三条测试同时通过。

**教训**：当一条测试挡住修复方向时，先确认那条测试的期望值来自上游还是来自旧实现。
上一轮我默认了自己的测试是对的。

验证：`backward_word_movement_stops_at_each_separator` 现在断言上游原值 `[12, 8, 4, 0]`；
`word_movement_stops_at_the_coteditor_delimiters`、`word_movement_walks_right_to_left_text`
一并通过。

## [0.7.89] — 2026-12-06

### 转置与词后退（编辑区对账第二十轮）

**`transposeAtDocumentEnd`：与上游一致。** `"a😀"` 光标在末尾时 ⌃T 交换前两个字符得到
`"😀a"`，emoji 作为一个字素整体移动。新增 `transpose_at_the_document_end_swaps_whole_clusters`。

**词后退遇 `:`：确认差异，两次尝试均回退。** 上游 `moveWordBackwardWithSingleCursor` 期望
`"abc.def ghi:jkl"` 从末尾后退停靠 `12, 8, 4, 0`；SubText 是 `12, 11, 8, 4`——先踩到 `:`
再跨过去。

根因是 UAX #29 的切分对象：
- 整段切分时 `ghi:jkl` 是一个词（起点 8）
- 截断到光标处则 `:` 单独成段（起点 11）

试过两种改法，**都顾此失彼**：

| 改法 | `ghi:jkl` | `foo.bar` |
| --- | --- | --- |
| 只整段切分 | ✅ 8 | ❌ 从 7 退到 0（应 4） |
| 取两种切分的较近者 | ✅ 8 | ✅ 4 |

第二种看似都对了，但实际退化成 `12, 11, 8, 4`——`:` 仍然单独占一步。两条规则在这个用例上
真的冲突，本轮没有找到同时满足的判据，**fork 已回退到上一个已验证的 revision**。

`backward_word_movement_stops_at_each_separator` 钉住现状，矩阵记 ⚠️ 并写明两次尝试与结果。

### 一条自我约束

这轮在词边界上花了过多轮次，每次改动都修好一半、弄坏另一半。当改动的效果只能靠反复试错
判断时，继续改下去的风险高于收益——回退并记录，比留下一个半对的实现更诚实。

## [0.7.88] — 2026-12-06

### 软换行行尾删除：多光标下的边界光标（编辑区对账第十九轮）

上游 `deleteToEndOfLinePreservesBoundaryCursors`：三个光标分别位于软换行视觉行尾、短行中、
文档末尾，⌃K 只删短行的 `"ort"`，另两个不动。

SubText 实测把整个视觉行删掉了。根因是 0.7.82 的 guard 用 `self.cursor_line_end_affinity`
——那是**活动光标**的 affinity，多光标下第一个光标被误判成「下一视觉行行首」。

**fork 修复**（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `ba457b1`）：
按 offset 是否等于活动光标来选 affinity——活动光标用它自己的，额外光标用尾随
（上游设置 `insertionLocations` 时也不带 affinity，同样按视觉行尾处理）。

### 一个测试构造错误，暴露了我对规则的理解不到位

第一版测试用 `set_selected_range(row_end..row_end)` 直接放在视觉行尾，然后期望「不删」。
但同一个字节偏移，前导 affinity 是**下一视觉行的开头**（有内容可删），尾随才是行尾
（没内容可删）——0.7.82 的测试正是靠这一点区分两种情况。

上游的构造顺序是先用 `moveToEndOfLine` 到达行尾（留下尾随 affinity），**再**设置额外光标。
测试照此改写后通过。**这不是实现的问题，是我把两个不同的状态当成了一个。**

验证：

- `line_end_delete_preserves_boundary_carets`：三光标，只删中间那条
- `delete_to_line_end_at_a_soft_wrap_end_changes_nothing`（0.7.82）：仍通过
- `paragraph_kill_stops_at_the_visual_row_end`：单光标与多光标都只删视觉行，新增

## [0.7.87] — 2026-12-06

### 双向文本的词移动与删除（编辑区对账第十八轮）

**词移动：与上游一致。** `moveWordForwardAndBackwardInRTL` 的 `"שלום עולם.טוב מאוד"`
用例，`⌥→` 从空格到句点、`⌥←` 回到词首，SubText 行为相同。

这条一开始被我判成「不一致」：断言写成 24，实测 17。原因是**又一次把 UTF-16 索引当成了
UTF-8 字节**——上游的 9 是 `.`，字节 17。用脚本把四个索引逐一换算（4→8、9→17、13→24、
10→18）才对上。**这是第六次在这上面出错。**

**词删除：确认差异，记录而非硬改。** 上游 `BidiSelectionTests.deleteWordForward` 断言
`"abc שלום.עולם def"` 光标在希伯来语段起点时删掉整个连续 RTL 段，得到 `"abc def"`——
它的 `deleteWordForward` 走 AppKit 原生词边界，不在句点处断。SubText 统一按 `.,:`
规则处理，得到 `"abc .עולם def"`。

差异记进矩阵 ⚠️，并用 `forward_word_delete_stops_at_a_dot_inside_rtl_text` 把当前行为
**钉住**——它不是在断言上游行为，是在断言「我们目前是这样」，避免将来悄悄漂移而无人察觉。

### 行尾检查覆盖 LS 与 PS

`inconsistent_line_endings` 已能识别六种行尾，测试此前只覆盖 NEL 与 CRLF。补上
U+2028（LS）与 U+2029（PS）：`"dog\u{2028}cow\u{2029}pig"` 报告 `3..6` 与 `9..12`，
每个范围的首字符就是行尾本身。

这两个字符比其它行尾更需要报告：编辑器的行模型只认 LF/CR（见下），被它们分隔的文件
对光标来说是一整行，而检查器仍能点出来。

### 仍记录在案的缺口：U+2028 / U+2029 / U+0085 行模型

`subtext_core` 识别六种行尾，但编辑器的 `display_map` 走 ropey 的 `LineType::LF`，
只认 `\n`。ropey 的 `LineType` 只有 `LF` 与 `LF_CR`，修法要在 gpui-base 里自建行边界
（`rope_ext.rs` 5 处 `LineType::LF`），而这 5 个函数共有 144 处调用方。本轮未动。

缓解现状：打开含混合行尾的文件时状态栏会提示数量（`inconsistent_line_endings` 覆盖
六种），保存不会静默改写（`set_line_ending` 只在用户显式改行尾时转换），所以数据是安全的。

## [0.7.86] — 2026-12-06

### 修复：⌃F 会停在 CRLF 的两半之间（编辑区对账第十七轮）

上游 `moveBackwardAndForwardOverCompositeCharacters`：光标前进后退都不停在 CRLF 两半之间，
也不停在组合字符（`e` + U+0301）内部。

SubText 实测：从 `x`（字节 3）前进停在 `\n`（字节 5），应到 `y`（6）。

**fork 修复**（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `3061816`）：
`next_boundary` 在 `next_grapheme_boundary` 落到 `\r` 且后跟 `\n` 时再多走一字节。

### 过程中的三次错误，都被测试抓住

1. **条件方向反了**：先查「新位置的前一个字符是 `\r`」，实际新位置**本身就是** `\r`。
2. **offset 又算错**：U+0301 占 2 字节，`x` 在字节 3 而非 2 —— 这是第 5 次在 UTF-16/UTF-8
   或字素宽度上算错偏移。用 `char_at` 断言出 `(4, 'x', '\r')` 才看清布局。
3. **单元测试放错层**：`cx.update` 的闭包参数数量、`set_value` 需要 window，
   最后照抄邻居测试的 `VisualTestContext` 才编译过。

验证：

- fork 单元测试 `test_next_boundary_crosses_a_crlf_pair`：`next_boundary(0)=3`、`(3)=6`、
  `previous_boundary(6)=4`
- UI 测试 `backward_and_forward_step_over_graphemes_and_crlf`：双光标 `[3,6]` →⌃B→ `[0,4]`
  →⌃F→ `[3,6]`
- 8 条既有 CRLF 测试全部通过，无回归

## [0.7.85] — 2026-12-06

### 修复：snippet 在 CRLF 文档里插入 LF（编辑区对账第十六轮）

上游 `insertSnippetWithCRLF`：CRLF 文档里插入格式为 `"x\n<<<CURSOR>>>y"` 的 snippet，
应得到 `"x\r\ny"`，光标位置也按转换后的长度算。

SubText 直接插入 snippet 原文，`\n` 原样进入 CRLF 文档，混用了两种行尾。

修复：`Snippet::insertion` 新增 `ending` 参数，拼接时就按文档行尾写入（不是事后替换），
所以光标偏移天然正确。`Workspace::insert_snippet` 传入 `document.line_ending()`。

测试：

- `a_snippet_takes_the_document_line_ending`（core）：`"x\n<<<CURSOR>>>y"` → `"x\r\ny"`，光标 3
- `snippet_lines_take_the_document_ending`（UI）：CRLF 文档里插入后得到 `"ax\r\ny\r\nb"`，光标 4
- 反向验证：回退拼接逻辑，UI 测试失败（`left: "ax\ny\r\nb"`）

### 记录：U+2028 / U+2029 / U+0085 行尾在编辑器里不生效

`subtext_core` 的行模型识别六种行尾（`LineEnding` 含 `NEL`/`LS`/`PS`），但编辑器用的
gpui-base `display_map` 走 ropey 的 `LineType::LF`，只认 `\n`。`"a\u{2028}b\u{2029}c\u{85}d"`
在 core 里是 4 行，在编辑器里是 1 行；⌃K 会跨过 U+2028 删掉下一行内容。

ropey 的 `LineType` 只有 `LF` 与 `LF_CR`，没有这两个字符，修法要在 gpui-base 里自建行边界
（`rope_ext.rs` 5 处 `LineType::LF`），影响光标移动、删除、选区与折行。本轮未动，记进矩阵
的 ⚠️ 并写明影响面。

## [0.7.84] — 2026-12-06

### 修复从 CRLF 行首执行反向删除

从行首执行「删到行首」或「删到段首」会完整删除前一行的 CRLF。此前只删除 `\n`，留下一个 `\r`。删除范围和恢复缓冲区共用字素边界。回归测试验证单光标、多光标的合并结果，以及单光标恢复完整 CRLF。另有用例验证从段内执行时，各光标删除到所在逻辑行的行首。

双向文本的向前词删除仍有一项已确认的差异，已在功能矩阵记录样例和结果。

## [0.7.83] — 2026-12-06

### 修复：连续 ⌃K 后 ⌃Y 只恢复最后一次（编辑区对账第十四轮）

上游 `deleteToEndOfParagraphKeepsKillBufferWithCRLF`：CRLF 文档里连按两次 ⌃K（先删行尾、
再删换行符），⌃Y 应恢复**两次删除合起来**的 `"abc def\r\nghi"`。

SubText 实测只恢复第二次的 `"\r\n"`，得到 `"abc\r\nghi"`。`remember_kill` 每次直接
覆盖 `kill_buffer`，没有累积——Emacs 与 AppKit 的连续 kill 都是累积的。

**fork 修复**（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `2702394`）：
新增 `kill_run` 标志。`replace_text_in_range` 在入口清掉它（任何编辑都结束一轮），
两个 kill 命令在删除后重新置位，因此只有连续的 kill 能接上。

测试：

- `consecutive_paragraph_kills_accumulate_for_yank`：两次 ⌃K 后 ⌃Y 恢复全文
- `an_edit_between_kills_ends_the_run`：中间输入 `x` 再 ⌃K、⌃Y，只恢复最后一次，
  不会把两段拼接起来

## [0.7.82] — 2026-12-06

### 修复：软换行行尾的「删到行尾」会吃掉一整行

光标在软换行边界上时，「删到行尾」应当什么都不删，文本与光标都不变。SubText 删掉了整个视觉行。

折行边界是同一个字节位置，可以显示在上一行末尾，也可以显示在下一行开头。命令按光标方向区分两者：在行尾一侧不删除，在下一行开头一侧删除该行内容。回归测试覆盖单选区和多选区、两种光标方向，以及删除后的文本和选区。

## [0.7.81] — 2026-12-06

### 修复软换行行尾的重复移动与扩选

「移到行尾」和「扩选到行尾」现在停在当前视觉行尾。再次执行会保留光标或选区的位置。回归测试连续执行每个动作两次，检查光标位置与完整选区。修复前，移动动作第二次会从视觉行尾跳到逻辑行尾。

### 编辑区选区回归测试

- 以 CotEditor 的希伯来语样例验证逻辑向后和向前移动，分别将单个选区和多个选区折叠到起点或终点。
- 两个光标位于同一行的首尾时，向行首扩展选区后只保留一个连续选区。

### 修复：Linux/Windows 的 Clippy 报 macOS 专属函数未使用

v0.7.80 之后 CI 的 UI 测试三平台全绿（macOS 155、Linux/Windows 146），但 Clippy 在
Linux 和 Windows 上失败：

| 位置 | 报错 |
| --- | --- |
| `apple_events.rs` | `install` / `is_installed` / `dispatch_event` never used |
| `applescript.rs` | `escape` never used |

`apple_events` 用 `#[cfg(any(target_os = "macos", test))]` 门控，所以在**非 macOS 的 test
构建**里也会编译，而那几个 `#[cfg(not(target_os = "macos"))]` 的桩函数没有调用方；
`applescript::escape` 只在 macOS 构建和测试里被调用。

修复：

- 三个桩函数加 `#[allow(dead_code)]` 并注明理由——它们必须存在，否则
  `tools/check-cfg-guards.py` 会报「门控函数被未门控代码调用」（我先删掉它们试过，
  脚本立刻拦下）。
- `applescript` 模块的声明改成 `#[cfg(any(target_os = "macos", test))]`，与它的调用方
  和测试对齐。

## [0.7.80] — 2026-12-06

### 修复 CI：9 项 chord 测试在非 macOS 上失败（编辑区对账第十一轮）

v0.7.78 / v0.7.79 的主 CI 在 Linux 和 Windows 的 UI 测试各失败 9 项，macOS 通过。
对比两版失败清单完全相同，确认是既有问题，不是本轮引入。

失败全是**依赖 macOS 风格修饰键**的测试：

| 测试 | 失败的按键 |
| --- | --- |
| `the_movement_chords_*` / `the_paragraph_chords_*` / `the_selection_chords_*` | `ctrl-e` / `ctrl-a` / `ctrl-p` |
| `pressing_the_transpose_chord_transposes_the_line` | `ctrl-t` |
| `ctrl_k_*` / `ctrl_e_in_a_crlf_*` | `ctrl-k` / `ctrl-e` |
| `delete_to_end_of_line_stops_before_a_crlf_ending` | 删除后的 `ctrl-y` |
| `cut_with_multiple_selections_removes_every_span` | `cmd-x` |

SubText 只在 macOS 注册 Emacs 风格的默认文本键位。Linux 和 Windows 的剪切键是 `Ctrl+X`。视觉行尾测试中的自定义删除键已生效，失败发生在随后使用 `Ctrl+Y` 恢复文本时。

v0.7.80 将这 9 项测试限定在 macOS。后续测试提交恢复了 5 项编辑行为的跨平台覆盖。剪切使用当前平台的默认快捷键，CRLF 光标移动、删除和恢复在 Linux 和 Windows 上通过编辑器动作触发。4 项专门验证 macOS 默认键位的测试继续限定在 macOS。

## [0.7.79] — 2026-12-06

### 多光标删除的边界：整对 CRLF 与整簇字素（编辑区对账第十轮）

上游 `MultiCursorEditingTests` 有三个用例专测多光标删除的边界：前向删除、后向删除都要
跨过**整对 CRLF** 和**整簇字素**（如 `👍🏽` = 基字符 + 肤色修饰符）。

新增三条 UI 测试，全部通过——**是补覆盖，不是修 bug**：

| 测试 | 场景 |
| --- | --- |
| `forward_delete_with_multiple_carets_keeps_crlf_whole` | `"a\r\nb\r\nc"` 两个光标，Delete 后得 `"abc"` |
| `backward_delete_with_multiple_carets_keeps_crlf_whole` | 同上，Backspace 后得 `"abc"` |
| `multi_caret_delete_keeps_grapheme_clusters_whole` | `"🐕a👍🏽"`，删除后只剩 `"a"` |

顺带在 fork 里加了「光标位于 CRLF 内部时不删任何东西」的保护（`a051986`），对应上游
`deleteToEndOfLineBetweenCRAndLF`。

**这一项没做完**：想用 UI 测试验证该保护时发现，`DeleteToEndOfLine` 经由
`dispatch_action` 与自定义键位两条路径都没走到 `visual_line_tail_for_deletion`（加了探针
也没有输出，文本却被删了），说明编辑器里还有另一条处理路径。测试装置没搭对，我删掉了那条
写不成的测试，没有留下假覆盖。CR/LF 之间光标的行为**仍未验证**。

## [0.7.78] — 2026-12-06

### 补齐「选择单词」的追加选区语义（编辑区对账第九轮）

上游 `selectWord(_:)` 分两种情形：空选区时选中每个光标处的词；已有选区时，**追加**
下一处相同文本的选区，到文末则从头找，并跳过已选范围。SubText 之前总是重选当前词，
无法用它一次选中多处、然后一次输入全部替换。

修复分两层：

- `Workspace::select_word` 按上游规则查找下一个未选中的匹配（向后 → 回到开头）。
- gpui-base fork（`772df07`）新增 `add_selection_and_activate` / `selection_ranges`：
  前者把新选区放到活动位（`selections.first()`）同时保留旧选区，后者让应用层判断
  哪些位置已被选中。此前 `add_selection` 只追加、不改变活动项，所以测试里看不到跳转。

测试 `select_word_extends_an_existing_selection`：从中间的 `foo` 开始，依次追加末尾与开头
的匹配；所有匹配都选中后再次执行不会重复添加；最后输入 `X` 一次替换三处。

修复前执行命令后，活动选区停在原处。

## [0.7.77] — 2026-12-06

### 修复：「选择单词」命令在标点处选中前一个词

上游 `wordRange(at:)` 与 ⌥←/⌥→ 共用 `additionalWordSeparators = ".,:"`：光标落在
`.`/`,`/`:` 上时**只选这个分隔符**；在词上时，词在分隔符处截断。

SubText 的 `select_word` 只按「字母数字或下划线」向两边扩，光标在 `.` 上时会选中它前面的
`foo`（0..3），应为只选 `.`（3..4）。选词与词移动用的不是同一套边界，是明显的不一致。

修复：`Workspace::select_word` 先判断光标下的字符是不是这三个分隔符，是就只选该字符。
`select_word_at_a_punctuation_separator` 覆盖三种分隔符各自单独选，以及三个词在分隔符处
截断。反向验证：撤销修复，`left: 0..3 right: 3..4`。

### 多光标退格与剪切的回归测试

上游 `multipleDelete` 在每个光标前删一个字符，再把重叠区间 `.merged`；`cut` 则把全部
`insertionRanges` 合成一次编辑、再重算插入点。

新增两条 UI 测试验证当前实现与上游一致：

- `backspace_with_multiple_carets_merges_overlapping_ranges`：光标在 3、4、7 的 `"abcdefgh"`，
  退格删掉 `c`、`d`、`g`，得到 `"abefh"`——相邻的两个删除区间合并，不重复删也不错位。
- `cut_with_multiple_selections_removes_every_span`：两个选区一起剪掉，文本只剩未选中的字符，
  剪贴板按选区顺序每行放一个。

两条都是**补覆盖，不是修 bug**——实现本来就对。第一次写测试时我把期望值算错了两次
（先以为删 `b`/`c`，又漏掉末尾 `j`）；测试报的 `left` 才是正确结果。

## [0.7.76] — 2026-12-06

### 修复：CRLF 文档里「删到视觉行尾」会带走换行符（编辑区对账第六轮）

上游 `deleteToEndOfLine` 有一条反方向的 CRLF 特判（2026-11，macOS 27）：

> 默认实现在视觉行尾是 CRLF 时**把 CRLF 也删掉**；这种情况改走 `deleteToEndOfParagraph`，
> 删的范围一样，但 kill buffer 里放的是用户预期的内容。

SubText 没有这一步。实测 `"abc\r\ndef\r\n"`、光标在 1、自定义键位绑到
`Delete to End of Line`：得到 `"a\ndef\r\n"`（删了 `bc\r`，留孤立 `\n`），应为
`"a\r\ndef\r\n"`。

**fork 修复**（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `9f1aba3`）：
新增 `visual_line_tail_for_deletion`，当视觉行尾越过内容末尾且该处是 CRLF 时，
改用内容末尾。删除与 kill buffer 共用这个函数。

测试 `delete_to_end_of_line_stops_before_a_crlf_ending` 覆盖两个位置：① 光标在行内，
② 光标恰好在 CRLF 之前。第二处最初漏了，测试报 `left: "abc\ndef\r\n"`——条件里的
`offset < contentsEnd` 把「已经在内容末尾」的情形排除了，于是仍走回删一个字节的分支。
修掉后两处都保留 CRLF，⌃Y 也只恢复被删的内容。

反向验证：pin 回 `ba51fd6`，第一处失败（`left: "a\ndef\r\n"`）。

## [0.7.75] — 2026-12-06

### 修复：光标在 CRLF 行尾时 ⌃K 只删掉半个换行（编辑区对账第五轮）

0.7.71 修了「⌃K 在行首删到内容末尾」的情形。这一轮查**光标已经在内容末尾**的那一半：
`deleteToEndOfParagraph` 的兜底是「向后删一个字符」，而 CRLF 是两个字符 —— 删掉 `\r` 留下
孤立的 `\n`。

实测 `"abc\r\ndef\r\n"`、光标在 3（`abc` 之后）、⌃K：得到 `"abc\ndef\r\n"`，应为
`"abcdef\r\n"`。

这正是上游用另一条 AppKit 调用绕开的同一个缺陷（macOS 27，FB25382354）：

```swift
if … lineContentsEndIndex(at: location) == location, self.isCRLFLine(at: location) {
    return super.deleteToEndOfLine(sender)
}
```

**fork 修复**（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `ba51fd6`）：
把删除范围收进 `paragraph_tail_for_deletion` —— 内容还有剩余就删到内容末尾，已经到末尾
就删**下一个字素簇**（CRLF 是一个簇，两个字节一起走）。删除与 kill buffer 用同一个函数，
所以 ⌃Y 取回的也是完整的换行。

测试 `ctrl_k_at_a_crlf_line_end_takes_the_whole_ending`：⌃K 后断言文档，再 ⌃Y 断言 CRLF
完整恢复。反向验证：pin 回 `060dbc0`，失败（`left: "abc\ndef\r\n"`）。

## [0.7.74] — 2026-12-06

### 修复：空格缩进里退格删掉整个软 Tab（编辑区对账第四轮）

上游 `NSTextView+MultiCursor.swift` 的 `multipleDelete` 在退格时先问
`String.rangeForSoftTabDeletion(in:tabWidth:)`：光标前若全是空格（至少两个），一次退格删掉
一个软 Tab —— 在 Tab 停靠点上删 `tabWidth` 个，否则删回到上一个停靠点。它的规格在
`StringIndentingTests.deleteSoftTab`，9 个精确用例。

SubText 没有这一步：`backspace` 一律走 `previous_boundary`，缩进里只能一格一格删。实测
`"     foo"`、Tab 宽 2、光标在 4 → 剩 `"    foo"`（只删了一个空格），上游应剩 `"   foo"`。

**fork 修复**（`jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `060dbc0`）：
`delete_selections` 的退格闭包先查 `soft_tab_deletion`，命中就用它给的区间。
判据是**编辑器处于软 Tab 模式**（`M::CODE_EDITOR && !tab.hard_tabs`）——我第一版写成了
`indent_with_tab`，那是「按 Tab 缩进选区」开关，与缩进类型无关，会把「硬 Tab 文档里也删整段
空格」这种错行为放进来。测试分别用两种缩进模式验证退格行为。

应用层的 `backspace_removes_a_whole_soft_tab` 用两个光标（软 Tab 与硬 Tab 文档各一）走真实
按键路径，后者断言硬 Tab 下仍然逐字符删。

反向验证：pin 改回 `017529e`，应用层测试失败（`left: "    foo"` `right: "   foo"`）。

## [0.7.73] — 2026-12-06

### 编辑区对账第三轮：软换行下的上下移动

上游的 `moveUp`/`moveDown` 在**有多个插入点**时自己实现，用 `upperInsertionLocation` /
`lowerInsertionLocation`——拿字形的边界矩形、向上或向下偏移一个点，再反查字符索引
（`NSTextView+MultiCursor.swift`）。注释写明「This API requires TextKit 1」，是几何做法。

gpui-base 走另一条路：`move_vertical` 用 `column_anchor` / `preferred_column` 记住列。

320px 窗口里 `"word "` 重复 60 次，按 ↓ 将光标移到同一逻辑行的下一视觉行。

新增测试 `down_keeps_the_visual_column_across_a_soft_wrap`。

**验证更正**：最初的测试用光标移动距离推算行宽，取模结果无法独立验证列位置。后续测试用等宽字体、关闭悬挂缩进，从显示映射读取下一视觉行同列的目标位置，并检查按 ↑ 能回到起点。

## [0.7.72] — 2026-12-06

### 编辑区对账第二轮：词边界与 transpose

**词边界**（⌥←/⌥→）已对齐，无需改动。上游不用 AppKit 的词移动，因为默认实现
「不停在 `.` 和 `:` 这类标点」（2019-06），它自己定义了
`additionalWordSeparators = ".,:"`。gpui-base 的 `trim_word_delimiter` 有同样的
`DELIMITERS: ['.', ',', ':']`，且已有 UI 测试
`word_movement_stops_at_the_coteditor_delimiters` 覆盖 `0 → 3 → 4 → 7` 的停靠序列。

（我这一轮先写了一条重复的测试，期望值还写错了——已有那条是对的。删掉了。）

**transpose**：上游同样不调 super，为规避 CRLF 缺陷（macOS 27，2026-07）。它的规格在
`Packages/EditorCore/Tests/TextEditingTests/StringTransposeTests.swift`，5 个精确用例。
SubText 原有 4 条测试，缺 2 个：

| 上游用例 | 之前 | 现在 |
| --- | --- | --- |
| `transposeKeepingCRLF`（`"ab\r\ncd"` 在 CRLF 前转置） | 无覆盖 | 新增，通过 |
| `transposeWithOverlappingSwap`（`"b😀"`，emoji 整体） | 无覆盖 | 新增，通过 |

两个都通过——CRLF 不被拆开，emoji 整体交换。这两条是**补规格覆盖**，不是修 bug。

顺带记一笔索引差异：上游 `NSRange` 用 UTF-16 偏移，本 crate 用字节偏移。`"b😀"` 的文档末尾
在上游是 3、在这里是 5。照抄上游数字会写出一个假的失败测试——我第一次就写成了 3，
测试报「无变化」，看着像 bug，其实是索引单位不同。

## [0.7.71] — 2026-12-06

### 修复：CRLF 文档里的 ⌃K / ⌃E（编辑区对账第一轮）

上游 `EditorTextView+CursorMovement.swift` 有多处针对 AppKit CRLF 缺陷的自己实现：

| 上游方法 | 特殊处理 |
| --- | --- |
| `moveLeftAndModifySelection` 等 | 默认实现无法正确处理 CRLF（macOS 12 起） |
| `moveToEndOfParagraph` | 用 `lineContentsEndIndex`，停在行尾符之前 |
| `deleteToEndOfParagraph` | macOS 27 的默认实现删不掉 CRLF，改走 `deleteToEndOfLine`（FB25382354） |
| `deleteToEndOfLine` | macOS 27 反过来会连 CRLF 一起删，改走 `deleteToEndOfParagraph` |

SubText 的根因是 gpui-base 的 `paragraph_end_at` 用 `line_end_offset`（含行尾符；CRLF 是
两个字符）。实测：

- ⌃K 在 `"abc\r\ndef\r\n"` 行首 → 得到 `"\ndef\r\n"`，把 `\r` 删掉留下孤立 `\n`
- ⌃E 停到行尾符之后，而不是最后一个字符

**fork 修复**（`jincaiw/gpui-kit` 分支 `fix/paragraph-end-crlf`，commit `017529e`）：
`paragraph_end_at` 改为排除尾部 `\r`/`\n`，对应上游的 `lineContentsEndIndex`；这一个改动同时
对齐光标移动与删除两个语义。pin 从 `7d1af4a` 升到 `017529e`。

两条 UI 测试：`ctrl_k_in_a_crlf_document_keeps_the_line_ending`、
`ctrl_e_in_a_crlf_document_stops_before_the_line_ending`。

反向验证：把 pin 改回 `7d1af4a`，测试失败（`left: "\ndef\r\n"` `right: "\r\ndef\r\n"`）——
证明修复真的来自 fork 改动。中途尝试直接改 cargo 缓存里的 checkout 文件做反向验证，cargo
用内容哈希不重编、测试仍通过，那个方法是无效的；改用换 pin 才验成。

矩阵新增一行：160 完整 / 23 等价 / 6 平台受限，共 189 行。

## [0.7.70] — 2026-12-06

### 修复：语法菜单缺「最近使用」分组

对账上游 `validateUserInterfaceItem` 时发现两件事：

**1. 选中的隐藏语法不该消失**。上游 `changeSyntax` 的隐藏条件是
`!isSelected && !recentItem && hidden.contains(name)` —— 当前使用的语法即使被用户从菜单里
隐藏，也要保留可见，否则用户看不到文档在用哪个语法、也没法切走。SubText 的
`.filter(|name| !hidden_syntaxes.contains(name))` 无条件过滤，漏了 `!isSelected`。已修，
并加测试 `the_syntax_in_use_stays_visible_even_when_hidden`（反向验证过）。

**2. 上游有「Recently Used」分组，SubText 完全没有**。上游 `DocumentWindowController.updateSyntaxMenu`
在 None 之后放 *Recently Used* 分组（最新在前，最多 6 项），由 `SyntaxManager.noteRecentSetting`
在切换语法时记录，排除 None。SubText 之前一条都没有。

已补齐：

| 层 | 改动 |
| --- | --- |
| 设置 | `Settings::recent_syntaxes`（默认空，与上游 `recentSyntaxNames: []` 一致） |
| 记录 | `set_syntax` 去重后置顶、截到 6 项、排除 "None"，并 `refresh_menus` |
| 菜单 | `syntax_items()` 在 None 与完整列表之间渲染 *Recently Used*（禁用项作分组标题） |
| 重建 | `recent_syntaxes` 进 `MenuSignature`，切换后菜单真的刷新 |

测试：`switching_syntax_records_it_as_recent`（UI，记录顺序/去重/排除 None）、
`the_syntax_menu_shows_recently_used_syntaxes`（菜单结构与顺序）、
`the_syntax_in_use_stays_visible_even_when_hidden`（选中例外）——全部反向验证过。

矩阵新增一行：158 → 159 完整，共 188 行。

## [0.7.69] — 2026-12-05

### 修正上一轮的错误记录：抗锯齿不是「无字段」

0.7.65 我把「字体抗锯齿」记成「`shouldAntialias` 无字段」。**错了**：

| 我上轮写的 | 实际 |
| --- | --- |
| 「无字段」 | `standard_antialias` / `monospaced_antialias` 都在 `AppearanceOptions` 里 |
| — | Appearance 面板有两个开关 |
| — | 菜单有 *Format ▸ Font ▸ Antialias*，绑 `actions::format::ToggleAntialias` |
| — | `toggle_antialias` 有实现：翻转标志、存盘、状态栏回「Antialiasing on/off」 |

真正的问题更窄也更具体：**开关存了但不改变渲染**。

`font_spec()` 返回 `(family, size, ligature)` —— ligature 在里面，所以 `toggle_ligatures` 能生效；
antialias 不在，`toggle_antialias` 翻转后没有任何东西读它去影响绘制。对照 `gpui-pre` 源码，
没有 antialias / font-smoothing 配置项（grep 无命中）。要修得先在 gpui-pre 里加 API。

矩阵那一行已改成准确描述：「设置项与菜单命令都在，但开关不改变渲染」。

### 顺带：把所有 toggle 的「是否施加」核了一遍

| toggle | 是否施加到渲染/逻辑 | 途径 |
| --- | --- | --- |
| `toggle_editable` | ✅ | 文档状态 |
| `toggle_substitution` | ✅ | 推入编辑器 |
| `toggle_split_orientation` | ✅ | 布局 |
| `toggle_auto_expand_tabs` | ✅ | `refresh_active_tab_size` |
| `toggle_continuous_spell_checking` | ✅ | `check_spelling` |
| `toggle_ligatures` | ✅ | `font_spec()` 的返回值 |
| `toggle_antialias` | ❌ | 无消费方 |
| `toggle_settings` | n/a | 打开设置窗口，不是开关 |

只有 antialias 一项不生效。

### 教训

上一轮的「无字段」结论来自按 `@AppStorage` 键名做 snake_case 转换后查字段——`shouldAntialias`
转成 `should_antialias`，而实际字段叫 `standard_antialias`。**名字对不上就报了「缺失」**，
和 0.7.65 那轮「按标签逐字比对大量误报」是同一个错误的第二次。

这次靠逐个读 `toggle_*` 函数才发现。说明**按名字匹配只能用来找线索，结论必须靠读代码**。

## [0.7.68] — 2026-12-05

### 设置面板对账（第二轮）：5 个维度，无缺口

上一轮查默认值（发现 11 项错误）。这一轮把默认值之外的维度补齐，逐项与上游比对：

| 维度 | 范围 | 结论 |
| --- | --- | --- |
| 非标量默认值 | 字符串 / 枚举 / 数字 | 全部一致或等价 |
| 取值范围与步长 | 6 个带约束的设置 | 全部一致 |
| 设置项依赖关系 | 2 处（子开关随主开关禁用） | 全部已实现 |
| 控件顺序 | Edit 面板 11 项 | 逐项同序 |
| 分组标签 | 10 个标签 | 逐字一致 |

**非标量默认值的等价性**（不是缺失，是不同实现）：

| 上游 | SubText | 语义 |
| --- | --- | --- |
| `syntax: "Plain Text"` | `default_syntax: None` → 回落到 `plain_text()` | 等价 |
| `documentAppearance: AppearanceMode.default` | `DocumentAppearance::System` | 等价 |
| `windowTabbing: -1` | `WindowTabbing::RespectSystem` | 等价 |
| `encoding: utf8` | `TextEncoding::UTF8` | 一致 |
| `remoteEditingPort: RMateServer.defaultPort`（52698） | `52698` | 一致 |
| `theme: "Anura"` | `default_theme()` 找 `Anura` | 一致 |

**范围约束**（`StepperNumberField(..., in: a...b)` vs SubText 的 clamp）：

| 设置 | 上游 | SubText |
| --- | --- | --- |
| `tabWidth` | 1...99 | `max(1)` / `min(99)` |
| `lineHeight` | 0.1...10 | `clamp(0.1, 10.0)` |
| `selectionInstanceHighlightDelay` | 0...10 步长 0.25 | `max(0.0)` / `min(10.0)` 步长 0.25 |
| `pageGuideColumn` | 1...999 | `max(1)` / `min(999)` |
| `hangingIndentWidth` | 0...99 | `max(0.0)` / `min(99.0)` |
| `overscrollRate` | 0...1 步长 0.1 | `max(0.0)` / `min(10.0)` ÷ 10 |

**依赖关系**：上游两处 `.disabled(!主开关)`（`trimsWhitespaceOnlyLines`、`selectionInstanceHighlightDelay`），
SubText 用 `child_switch` 的第 4 个参数与 `stepper_when` 的第 3 个参数实现，注释也写明了
「the switch is subordinate to the one above it, and only live while that one is」。

结论：设置面板的**结构、默认值、范围、依赖、顺序、标签**六个维度全部对账完毕，无新缺口。

## [0.7.67] — 2026-12-05

### 修复：11 项默认值与上游不一致

上一轮把设置面板的结构对完了，这一轮查**默认值**——用户首次启动看到的就是它。

方法：从上游 `DefaultSettings.swift`（`AppDelegate` 启动时注册的那张表）提取全部标量默认值，
与 SubText 的 `Settings::default()` 逐项比对。

**11 项不一致**，全部修正：

| 设置 | SubText（错） | 上游（对） |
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

其中几项用户一眼就能看出来：新文档默认不换行、当前行高亮、Tab 键插入空格而不是缩进、
退出后不恢复窗口——上游全都是相反的。

### 更糟的是：测试在守着错误的值

改完之后 4 个测试失败，每一个都是**断言了错误的期望值**：

| 测试 | 它断言了什么 |
| --- | --- |
| `defaults_match_coteditor` | `!settings.editor.wrap_lines` |
| `indent_unit_follows_the_spaces_setting` | 默认缩进是四个空格 |
| `session_restore_honours_the_setting_and_the_cli` | 注释写「Off by default」 |
| `hanging_indent_setting_selects_the_wrapping_indent` | `!enables_hanging_indent` |

它们不是抓到了 bug，而是**把 bug 固化成了规格**。名字叫 `defaults_match_coteditor`
的那个尤其讽刺。

### 新增守卫

- `tools/snapshot-defaults.py`：从 `.refs/CotEditor-7.2.0` 的 `DefaultSettings.swift` 生成
  `settings_upstream.rs`（84 项），做法与 `snapshot-text-commands.py` 相同（`.refs/` 不在版本控制里）。
- `the_defaults_match_upstream`：逐项比对 `Settings::default()`，不一致就报
  `wrapLines: upstream true, ours false`。带下限（至少比对 25 项），防止映射失配后「什么都不查」
  也照样通过。
- 反向验证过：把 `wrap_lines` 改回 `false`，守卫立即失败。

### 连带修正：6 个 UI 测试也假设了旧默认值

改完默认值后 UI 套件 6 个失败，它们同样把旧行为当规格（Tab 直接缩进、默认不换行、
自动链接检测开）。全部改为**显式设置自己依赖的选项**——测试测自己的主题，不依赖全局默认，
默认值以后再变也不会连带坏掉。

## [0.7.66] — 2026-12-05

### 菜单栏逐项对账

方法：把上游 `resources/menu.json` 的 258 条记录还原成完整路径（`path + " > " + title`），
去掉分隔符、去掉子菜单容器（它们的完整路径也出现在别的记录的 `path` 里），再与 SubText 的
`COMMANDS` 逐条比对。

| 项 | 数量 |
| --- | --- |
| 上游记录 | 258 |
| 子菜单路径 | 27 |
| 上游命令（去分隔符） | 178 |
| SubText 命令 | 170 |
| 上游有、SubText 无 | 10 |
| SubText 有、上游无 | 2 |

**10 条逐条核查，9 条已实现**：

| 上游项 | 实际情况 |
| --- | --- |
| `Format > Line Endings` / `Syntax` / `Text Encoding` / `Theme`、`Text > Unicode Normalizations` | 运行时填充的子菜单容器，由 `every_runtime_submenu_is_replaced` 守卫 |
| `Format > Font > Font Type` | 子菜单容器，SubText 有 `Standard` / `Monospaced` 两项 |
| `Format > Writing Direction > Direction` / `Orientation` | 已实现（矩阵「书写方向」行，gpui-base fork 补了 `BaseWritingDirection`） |
| `SubText > Services` | `os_submenu(_, SystemMenuType::Services)`，交系统填 |

**1 条此前完全没记录**：`Edit > Insert from iPhone or iPad`——macOS 连续互通（Continuity
Camera / Sketch）由系统往 Edit 菜单注入，应用侧没有 API 可调，上游 storyboard 里也只是
`action: null` 占位。SubText 按「不删菜单项」保留为禁用项。已写进矩阵（⚠️）。

**2 条 SubText 独有**（都是有意为之）：
- `Edit > Select > Column Editor…` —— 上游没有这个功能，按 Notepad++ 的 *Column Editor* 做的
- `SubText > Check for Updates…` —— 上游用 Sparkle 自动插入，SubText 手写进菜单

矩阵：158 完整 / 23 等价 / 6 平台受限，共 187 行。

## [0.7.65] — 2026-12-05

### 设置面板对账（第一轮）

方法：以上游每个面板的 `@AppStorage` 键为桥梁，逐个查 SubText 的 `Settings` 字段是否
存在、以及 `settings_window.rs` 里是否**真的画了对应控件**。字段存在但没控件 = 用户看不到、
配不了，和没有一样。

**面板数量与顺序**：上游 9 个（general/appearance/window/edit/mode/format/snippets/
shortcuts/integration），SubText 9 个，顺序完全一致。

**发现 2 个此前完全没记录的功能缺口**：

| 上游设置 | 状态 |
| --- | --- |
| `shouldAntialias` / `monospacedShouldAntialias`（字体抗锯齿） | ⚠️ 上游设 `NSGraphicsContext.current?.shouldAntialias`（AppKit 绘制上下文属性），GPUI 用自己的渲染管线，对照 `gpui-base`/`gpui-pre` 源码无 antialias 配置项 |
| `syncsSettings`（设置 iCloud 同步） | ⚠️ 依赖 `NSUbiquitousKeyValueStore` / iCloud Drive，Apple 专有服务；本地 *Export…* / *Import…* 已实现 |

**误判纠正**：按标签逐字比对会大量误报——`saveUTF8BOM`、`lineEndCharCode`、
`File Drop` 等都被判为「缺失」，实际是命名或呈现方式不同（`save_utf8_bom` 由编码选择器的
*with BOM* 项驱动；`default_line_ending` 对应 `lineEndCharCode`；File Drop 有完整 UI）。
`@AppStorage` 桥梁法把这类误判全部排除了。

## [0.7.64] — 2026-12-05

### 修复

- **`Open AppleScript Dictionary` 命令在说假话**。它一直回「This build ships no AppleScript
  dictionary」——但字典从 0.7.44 起就随 bundle 发布、系统能解析。功能矩阵说「已就位」，
  命令说「没有」，两处自相矛盾。

  上游的做法（`AppDelegate.openAppleScriptDictionary`）是用 Script Editor 打开应用 bundle，
  让 Script Editor 显示它的 sdef。这里直接打开 `resources/SubText.sdef`：用 `current_exe`
  推 bundle 路径在未打包运行时不可靠，而用户要看的就是那个 sdef 文件本身。

  `NOTICE_ONLY` 从 3 项降到 2 项（`ToggleGrammarChecking`、`MakeLayoutOrientationVertical`），
  解析器的下限也相应从 3 改成 2。

### 一次没做成的测试

想给这个命令加 UI 测试，断言状态栏不再出现旧的拒绝文案。做不成：测试环境里状态栏被
「已打开 <文档>」占着（`open_workspace_with_document` 打开文档时写的），而且 resources 未
install 时走的是另一个分支，旧文案根本不出现——**反向验证时测试仍然通过**，说明它测不到
目标分支。

与其留一个反向验证过不了的测试，不如不加。这一项由编译 + 菜单契约测试覆盖（契约会检查
每个 dispatch arm 是否被正确归类），已如实记在这里。

## [0.7.63] — 2026-12-05

### 文档

- **加强「语法检查」这一项的证据**。原笔记只说「这台机器的系统 API 返回 0/12」，读起来像
  可能是环境没配好。这一轮补上第二重、更根本的限制：对照 gpui-base 源码，它唯一的
  "grammar" 是**代码语言的 grammar**（语法高亮），没有自然语言语法检查 API，也没有语法面板。

  拼写检查能靠 `NSSpellChecker` + 自绘波浪线在应用层补上（见 `spelling.rs`）；语法检查没有
  等价路径——SDK 要求客户端把 `details` 某一条呈现出来并调
  `updateSpellingPanelWithGrammarString:detail:`，而文本引擎没有那个面板。

  两重限制叠加：API 在这台机器上不产出结果，即便产出了也没有地方呈现。这一项是真限制，
  不是没做。

### 顺带复核

- 50 条文本命令的 dispatch 里没有一条走 notice-only——只有 3 个菜单命令
  （`ToggleGrammarChecking`、`MakeLayoutOrientationVertical`、`OpenAppleScriptDictionary`）
  是已知的说明式响应，且都在 `menu_contract` 守着。

## [0.7.62] — 2026-12-05

### 验证与更正

- **补完最后两条翻页命令的按键验证，同时更正一个错误结论**。此前我说「21 条默认键位中
  19 条已按键验证，剩 ctrl-v/ctrl-shift-v 依赖视口高度」。这一轮发现真正的问题不是视口：

  反向验证时把 `ctrl-v` 从本项目默认键位里删掉，**测试照样通过**——GPUI 自己把 `ctrl-v`
  绑到了 `MovePageDown`。所以用上游同名键位做测试，测的是框架默认，不是我们装的绑定。

  `the_page_commands_follow_an_assigned_chord` 改用自定义 chord（`ctrl-alt-pgdn` /
  `ctrl-alt-shift-pgdn`）+ `rebuild_menus`，断言光标/选择前进超过一行。反向验证：去掉
  `rebuild_menus`，测试失败（`got 0`）。

  至此 21 条默认键位命令和自定义键位路径都有按键级验证，且都反向验证过。

### 教训

「测试通过」本身不说明它测的是你要测的东西。这里它测的是 GPUI 的默认绑定，
而我们要验证的是本项目的键位表。区别只在**反向验证时**才暴露——删掉被测代码，
测试如果还过，它测的就不是那段代码。

## [0.7.61] — 2026-12-05

### 验证

- **补上「点 Shortcuts 面板的行打开编辑对话框」这条路径**。此前：面板渲染测试只查行存在；
  override 测试只查直接写进 settings 的键位。两者都没查「用户点那一行的按钮，对话框会不会
  打开」。

  `the_shortcut_dialog_opens_for_a_text_command`：滚到「Move Word Left」行、点它的编辑按钮、
  断言 `text-shortcut-ok` 出现。为此给 `shortcut-scroll` 加了 `.test_support()`（仅测试用，
  生产无副作用），让测试能把它当滚动目标。

### 一次没做成的尝试

本来想端到端验证「在对话框里输入键位 → 点 OK → 写进 settings」，但对话框里的 Input 无法从
测试里定位/聚焦（gpui-component 的 Input 用实体派生的 id，`.id()` 不生效），`window.input`
的按键落到了背后的文档编辑器。所以缩小到「对话框能打开」这一步——这是能稳定验证的部分，
也是「点行有没有反应」的核心。输入-提交那段逻辑尚未端到端覆盖，已如实记下。

## [0.7.60] — 2026-12-05

### 验证（含一次自我更正）

- **先说我一开始搞错了什么**：我以为 `TEXT_SHORTCUTS`（面板行）与 `TEXT_BINDINGS`（实际
  绑定）之间没有守卫，少一行会静默消失。加了个测试后发现——**已经有
  `the_text_table_matches_the_text_bindings` 覆盖了完整性**（每行有绑定、每个绑定有行）。
  我 grep 时用了 `TEXT_SHORTCUTS.len` 这种模式，没找到它，就下了错误结论。

  保留的新测试改成它实际多做的事：`the_shortcuts_table_keeps_the_binding_order`——只查
  **顺序**一致（面板的读取顺序与上游声明顺序相同）。完整性不重复测。

- 顺带把「写了但没接上」推广到其它功能区：177 个注册动作都有 dispatch 分支；dispatch
  有分支但从不注册的只有 `WriteToConsole`（AppleScript sink 调用，有意例外）；3 个无测试
  的设置按钮都有处理器。

## [0.7.59] — 2026-12-05

### 验证

- **补上「用户自定义键位」这条路径**。50 条命令里 29 条没有默认键位，只能用 Shortcuts
  面板自己指定。这条路走的是 `text_bindings_with_overrides` 的**显式赋值分支**，跟默认
  键位分支不是同一段代码——此前零覆盖。

  `a_custom_text_shortcut_binds_and_runs`：把「Move Word Left」设为 `ctrl-alt-l`、
  `rebuild_menus()` 之后模拟按键，光标从 4 移到 0。反向验证：不设 override 时停在 4，
  测试失败。所以它真的在测 override 分支。

### 50 条命令的验证现在覆盖两个方向

| 方向 | 手段 |
| --- | --- |
| 有默认键位的 21 条 | 19 条真实按键（0.7.57–0.7.58）；剩 2 条翻页依赖视口 |
| 无默认键位的 29 条 | 自定义键位路径（本轮），一条代表验证 + 反向验证 |

两个方向合起来，「50 条命令都能被用户的按键触发」才算覆盖到。

## [0.7.58] — 2026-12-05

### 验证

- **真实按键覆盖从 2 条扩到 19 条**。0.7.57 只抽查了 `ctrl-t`、`ctrl-a`、`ctrl-e`。这一版
  用表格驱动补齐，`simulate_keystrokes` 真实按键，覆盖七类语义：

  | 测试 | 覆盖 | 例数 |
  | --- | --- | --- |
  | `the_movement_chords_move_the_caret_the_way_they_say` | ctrl-f/b/p/n、ctrl-alt-f/b | 7 |
  | `the_selection_chords_extend_the_selection` | ctrl-shift-f/b/p/n/a/e、ctrl-alt-shift-f/b | 8 |
  | `the_paragraph_chords_move_the_caret` | ctrl-e / ctrl-a | 2 |
  | `pressing_the_transpose_chord_transposes_the_line` | ctrl-t | 1 |
  | `ctrl_k_then_ctrl_y_kills_and_restores_the_line_tail` | ctrl-k / ctrl-y | 2 |

  21 条带默认键位的命令里，19 条已按键验证。只剩 `ctrl-v`、`ctrl-shift-v`（翻页，依赖
  视口高度）——它们的 action 路径与其它 `input::*` 相同，且 `scroll_commands_move_the_editor`
  已覆盖滚动这条路。

- 表格驱动而非一条一测：要防的错是「键位列了但没装」，每行错法一样，所以一张表全测、
  哪行坏了报哪行。

## [0.7.57] — 2026-12-05

### 验证

- **加了真实按键测试**。前面几轮都在 action/dispatch 层验证；这一版让测试真的按下一个键，
  走完整路径：键位表 → action → `on_action` → `dispatch` → 文本操作。

  | 测试 | 按键 | 结果 |
  | --- | --- | --- |
  | `pressing_the_transpose_chord_transposes_the_line` | `ctrl-t` | `"abc"` → `"acb"` |
  | `the_paragraph_chords_move_the_caret` | `ctrl-e` / `ctrl-a` | 光标 5→11→0 |

  两条覆盖两个 action 家族（本 crate 定义的 Transpose、gpui-base 的段落移动），
  说明 50 条命令表里的**默认键位确实装进了应用**，不只是「表里写着」。

  反向验证：把 Transpose 的默认键位清空，`pressing_the_transpose_chord...` 失败
  （`abc` 不变）。它真的在测键位，不是碰巧过。

### 50 条命令的验证层级

| 层 | 手段 |
| --- | --- |
| 表与上游一致 | `the_table_matches_upstream`（命令名/顺序/默认键位） |
| 自定义 action 已注册 | `every_custom_text_action_is_registered`（源码守卫） |
| action 能改文档 | `transpose_reaches_the_document…`、`scroll_commands_move…` |
| **按键能触发** | **`pressing_the_transpose_chord…`、`the_paragraph_chords…`（本轮）** |

四层都过了，「50 条与上游零差异」才是完整的说法。

## [0.7.56] — 2026-12-05

### 验证

- **发现旧测试测不到接线**。0.7.54 修了 7 条命令的 action 注册，但
  `text_scroll_commands_move_view_without_moving_caret` 一直用
  `workspace.dispatch("ScrollLineUp")` **直接调 dispatch**，跳过了 `bridge.rs` 的
  `on_action` 注册层——而 bug 正在那一层。所以 7 条命令的注册缺失时，这个测试全绿。

  反向验证：删掉 `ScrollLineDown` 的注册，
  - 旧测试 `text_scroll_commands_move_view_without_moving_caret` → **通过**
  - 新测试 `scroll_commands_move_the_editor`（走 `cx.dispatch_action`）→ **失败**
    （`offset -0 → -0`）

  这说明两件事：(1) 旧测试是盲的；(2) 一层测试不能替代另一层。

- 新增 `scroll_commands_move_the_editor`：200 行文档，派发 `ScrollLineDown` 断言
  offset 变负、`ScrollToEndOfDocument` 不回升、`ScrollToBeginningOfDocument` 回零。
  6 条滚动命令走的是 `scroll_editor`，Transpose 测试碰不到这条路径。

### 顺带复核

- 全部 167 个菜单动作都映射到 dispatch 分支（有 `|` 多名字形式的，正则要认）。
- 菜单链路本来就有守卫：`every_menu_action_is_bound_to_a_name` +
  `every_bound_name_is_answered` + `only_documented_gaps_are_answered_with_a_notice`，
  所以菜单没有这类缺口——缺口只在**快捷键**这条不走菜单的路径上。
- 185 个 action 全部被引用，无死代码。

### AGENTS

写进测试约定：测「点了有反应」要 `cx.dispatch_action(window, Action)`，不要
`workspace.dispatch("Name")`。两层都要测——dispatch 测逻辑，dispatch_action 测接线。

## [0.7.55] — 2026-12-05

### 验证

- **50 条文本命令的「能执行」现在有端到端证据了**。0.7.54 修好了 7 条没注册的 action，但那
  只证明了「注册在代码里」。这一版加了两个 UI 测试，真实派发 action、真实看文档变化：

  | 测试 | 派发 | 结果 |
  | --- | --- | --- |
  | `transpose_reaches_the_document_through_its_action` | 自定义 `actions::text::Transpose` | `"abc"` → `"acb"` |
  | `a_bound_gpui_movement_action_moves_the_caret` | GPUI 的 `input::MoveLeft` | 光标 3 → 2 |

  两条覆盖了两条路径：本 crate 定义的 7 个 action、gpui-base 直接处理的 33 + 4 个。
  所以「50 条都能执行」是**测出来的**，不是推出来的。

  第一个测试在 0.7.54 之前会失败——`dispatch_action` 没有 handler，文本不变，断言挂掉。
  它是那条 bug 的回归测试。

### 复核（不是发现新 bug，是确认没有）

- 逐条查了 33 个 `input::*` action 是否都在 gpui-base 有处理：全部有，且签名是 `&ActionName`。
  其中 12 个的方法名与 action 名不同（`MoveUp` 由 `up(&MoveUp)` 处理），一开始按名字匹配
  误报，改按参数类型才对齐。
- 4 个 `ui_actions::Select*` 也都有处理器。
- 编辑器是 `EditorMode`（`MULTI_LINE = true`），所以包在 `.when(is_multi_line())` 里的
  段落/上下/翻页处理器都会注册——这是「实现存在但被门控掉」的另一个可能陷阱，确认没有。

## [0.7.54] — 2026-12-05

### 修复

- **7 条文本命令的快捷键按下去没有反应**。`Transpose`（⌃T）、`ScrollLineUp`/`ScrollLineDown`、
  `ScrollPageUp`/`ScrollPageDown`、`ScrollToBeginningOfDocument`/`ScrollToEndOfDocument`
  三个部分都在：`text_commands` 绑了快捷键、`dispatch` 有实现、`actions.rs` 有类型。
  **缺的是第四部分**——`bridge.rs` 里没有 `on_action` 注册，于是快捷键绑在一个没人监听的
  action 上。

  这不是「少写了一个 match 分支」，是两半都写好了、中间那根线没接。功能矩阵里那句
  「50 条全部实现」因此是错的：命令能通过菜单触发（菜单走 `dispatch`），但快捷键路径是断的。

### 守卫

`every_custom_text_action_is_registered`：把 `text_commands` 里映射到 `crate::actions::text::*`
的每个变体，拿去 `bridge.rs` 里找对应的 `on_action` 注册，找不到就失败。

反向验证过：删掉 `Transpose` 那条注册，测试报

```
these text actions are bound but never registered, so their chords do nothing:
["Transpose → actions::text::Transpose"]
```

它同时断言至少扫到 7 个，所以扫描本身坏掉时也会失败——一个永远扫到零个的检查器会
「通过」所有情况。

### 怎么发现的

不是靠读代码发现的，是靠问一个问题：**50 条命令都真的能执行吗？** 然后去查每个 action
的注册状态。之前几轮一直在核对「表里的命令名和上游是否一致」（那个有测试守着，一直是
对的），却没核对「这些命令是否接上了线」。

## [0.7.53] — 2026-12-05

### 新增

- **Option 点击脚本 / Option+Shift 显示，已实现**。这一项一直记为「平台受限」，理由是
  `MenuItem` 没有修饰键字段。**那个理由错了**——上游根本不读菜单项字段：

  ```swift
  @IBAction func launchScript(_ sender: NSMenuItem) {
      switch NSEvent.modifierFlags {
          case [.option]:         // open
          case [.option, .shift]: // reveal
          default:                // execute
  ```

  它在**动作触发时**读当前的修饰键状态。GPUI 的 `Window::modifiers()` 给的是同一份状态，
  所以这里能补上，不需要 `MenuItem` 的任何改动。

  `Choosing::of` 按上游的**精确集合**匹配：Option → 打开，Option+Shift → 显示，
  其余（含 Option+Command）→ 执行。3 条测试覆盖两个命中组合与七种不命中组合。

### 复核结论

「平台受限」剩下 3 项，逐条重新实测过：

| 项 | 复核方式 | 结论 |
| --- | --- | --- |
| 语法检查 | 重跑 `checkGrammarOfString:` 与 `checkString:types:`，3 句 × 4 语言 | **0/12 与 0/12**，两个 API 都不产出结果，是平台限制 |
| 菜单项 tooltip | 读 `MenuItem::Action` 全部字段（`name`/`action`/`os_action`/`checked`/`disabled`） | 确实没有 tooltip，且无任何替代提示字段 |
| 垂直排版 | GPUI 文本引擎只有横向 shaping | 不是应用层能补的 |

Option-click 这一条从 ⚠️ 变成 🔁，是这轮复核唯一的收获——**它原先被误判为平台受限**。

功能矩阵：158 完整 / 23 等价 / 3 平台受限，共 184 行。

## [0.7.52] — 2026-12-04

### 修复

- **v0.7.51 的 Linux/Windows 构建失败：同一个门控错误第三次出现**。`dispatch_script_event`
  引用了 `crate::apple_events`，而那个模块只在 macOS（和 test）下存在；函数和它的两个调用点
  都没加 `#[cfg(target_os = "macos")]`。v0.7.45、v0.7.46、v0.7.51 是同一个形状。

### 守卫加强（这才是重点）

`tools/check-cfg-guards.py` 之前只查**函数**门控，所以这三次都是 CI 才发现的。现在它查
**模块**门控，两种形状：

1. 同一文件内：`mod platform` 这类子模块被门控、文件里别处引用它却没门控。
2. 跨文件：crate 根（`lib.rs`/`main.rs`）里声明的模块被门控，别的文件引用它却没门控
   —— 这正是三次失败的确切形状。

反向验证过：把 `workspace.rs` 里的 `#[cfg]` 去掉，脚本会报
`refers to apple_events::, declared under #[cfg(any(target_os = "macos", test))] in lib.rs`。

写这个检查时踩了两个自己的坑，都记在脚本注释里：`mod platform` 在好几个文件里各有一份，
按名字跨文件匹配会误报；多行函数签名的收尾行 `) -> T {` 在列 0，不等于「新 item 开始」。

## [0.7.51] — 2026-12-04

### 新增

- **事件脚本真正能跑了**。0.7.50 只做到「读出订阅」，这一版把执行补上：打开与保存文档后，
  经 `NSUserAppleScriptTask` 把 `cEd1`/`edod`、`cEd1`/`edsd` 事件发给每个订阅的
  `.scptd` bundle，文档路径作为直接对象——与上游 `ScriptManager.dispatch(event:)` 同一机制。

  关键点是**这条路径不需要 TCC 自动化授权**：发件人和收件人是同一个进程自己的 task，
  不是跨应用自动化。所以上一版卡住的那道门在这里不存在。

  依赖：`objc2-foundation` 加 `NSUserScriptTask` feature，`block2` 加入（`objc2-foundation`
  用的是同一版本，不是第二份）。

- 脚本目录本来就在 `~/Library/Application Scripts/com.subtext.SubText/`，而这正是
  `NSUserAppleScriptTask` 唯一接受的目录。上游 CHANGELOG 记着这次搬迁的缘由
  （"due to the Sandbox requirement"），SubText 从一开始就在对的位置。

### 未能实测

当前沙箱不允许写 `Application Scripts`（`Operation not permitted`），所以运行时验证做不了：
`NSUserAppleScriptTask` 只接受该目录下的 bundle，别处的 bundle 会被拒绝（实测报
"you don't have permission to view it"）。代码路径、依赖与上游一致，编译与 clippy 干净，
但**「脚本确实被执行了」这一步没有实测证据**。

### 顺带修正

功能矩阵的汇总数字过时了：写着 157/20/4（共 181 行），逐行数是 158/22/4（共 184 行）。
已按逐行统计改正。这类数字没人核对就会一直错下去，所以这次是数出来的，不是抄的。

## [0.7.50] — 2026-12-04

### 新增

- **事件脚本的订阅能被读出来了**。上游的事件脚本是 `.scptd` bundle，在 `Info.plist` 的
  `CotEditorHandlers` 数组里声明它响应哪些事件（`document opened` / `document saved`）。
  `subtext_core::scripts::{ScriptEvent, script_events}` 现在会解析这个数组，7 条测试覆盖：
  两个事件往返、未知名字跳过（不报错，因为脚本可能为更新的 CotEditor 写的）、无 key、
  空数组、磁盘上的 bundle、普通脚本文件订阅为零。

  打开文档与保存文档之后都会派发对应事件。

### 未完成（已实测定位）

**订阅能读，脚本不会运行。** 派发时如实报告「事件脚本 X 没有运行：此版本无法发送它
等待的事件」——静默什么都不做会让人以为脚本坏了。

原因是机制：上游用 `NSUserAppleScriptTask.execute(withAppleEvent:)` 把 Apple event
发给脚本 bundle，处理器名（`on document opened`）**只能由事件触发**。实测确认
`osascript` 只调 `on run`，无法调用具名处理器：

```
osascript h.scpt -e 'return documentOpened("mydoc")'   # 无输出，处理器没被调用
```

要真正运行需要 `NSUserScriptTask`（objc2 有绑定，feature 可启用，`block2` 已在依赖图里）。
这条已写进功能矩阵，是明确的下一步而不是含糊的「做不到」。

## [0.7.49] — 2026-12-04

### 更正

- **0.7.48 的结论是错的，这一版撤回它。** 上一版说「没有任何 Apple event 被分发到这个进程，
  是 gpui 的 `[NSApp run]` 没走 Cocoa 的分发路径」。真实原因是 **TCC 自动化权限**。

  怎么发现的：这次所有脚本调用都返回 `-10004`（`errAEEventNotPermitted`），而上一版看到的是
  超时（exit 124）。同一个探针两次给出不同结果，说明超时不是分发失败——**124 正是一个没人
  应答的权限对话框的样子**。

  对照实验定案：`tell application "TextEdit" to quit` 从同一个 shell 也返回 `-10004`。
  TextEdit 是签名的系统应用，它也被拒，所以拒绝来自这个 shell 的自动化权限，与 SubText 的
  事件分发无关。

  为什么这里授不了权：开发版是 **ad-hoc 签名**（`Signature=adhoc`，无 TeamIdentifier）。
  macOS 按稳定的代码标识记录自动化授权，ad-hoc bundle 拿不到；`tccutil reset` 在沙箱里也不可用。
  正式签名的构建可以。

  所以现在的诚实状态是：**字典已就位并被解析、handler 安装正确、投递未能实测**——卡在签名，
  不是卡在代码。

- 上一版那条「决定性证据」还有一处方法问题：用 `get version` 做探针时，`osascript` 可以从
  bundle 的 Info.plist 本地读到版本号，那个请求可能根本没有发出事件。这一版把这条也写进
  模块文档，避免下次再用它当证据。

## [0.7.48] — 2026-12-04

### 诊断

- **Apple event 到不了这个进程，而且不是我们的问题**。0.7.45 记录了「handler 注册成功但事件不到」，这一轮把范围查清了：

  | 检查 | 结果 |
  | --- | --- |
  | handler 安装 | 成功，23 条命令 ID |
  | `respondsToSelector:` | true |
  | `osascript` 发 `write to console` | 等到超时（exit 124），事件发出但无人应答 |
  | handler 自己的日志 | 一行都没有 |
  | **标准套件事件**（注册 `aevt`/`getd` 探针后发 `get version`） | 脚本从 Info.plist 拿到答案，**探针一次没触发** |
  | 把安装提前到 `gpui_kit::application()` 之前 | 无效 |

  最后两行是决定性的：连 Cocoa 标准套件的事件都到不了，说明不是我们的四字符 ID 或字典的问题，而是**没有任何事件被分发**。方向指向 gpui 的 `[NSApp run]` 没有走 Cocoa 期望的 Apple event 分发路径；`gpui-pre` 是 crates.io 依赖（不是 git），无法像 `gpui-base` 那样 fork 修补。

  已把这条证据链写进 `apple_events` 的模块文档和功能矩阵，替换掉之前「分发未打通」这种含糊说法。

## [0.7.47] — 2026-12-04

### 修复

- **v0.7.45/v0.7.46 的 Linux/Windows 构建失败，真正原因是模块门控不对称**。CI 日志
  （`error[E0433]: cannot find `apple_events` in the crate root`）：`apple_events`
  的**声明**是 `#[cfg(any(target_os = "macos", test))]`，但 `lib.rs` 里的
  `apple_events::install()` 调用**没有门控**——非 macOS 上模块不存在，调用失败。

  两处引用都补上 `#[cfg(target_os = "macos")]`：`lib.rs` 的 `install()` 调用，以及
  `workspace.rs` 的 `install_scripting_sink()` 方法与它的调用点。

  这也说明 v0.7.46 的依赖门控是对的但不够：`cargo tree` 已经确认
  `objc2-core-services` 在 Linux 目标下不在依赖树里，可代码仍引用了不存在的模块。
  依赖层和代码层的门控要**同时**对齐。

### 教训

`tools/check-cfg-guards.py` 抓的是「cfg 门控函数被未门控代码调用」，但这里反过来：
**模块本身被门控，而引用它的代码没门控**。守卫查的是函数定义，模块级门控是它的盲区。
这一条已记进 AGENTS.md。

## [0.7.46] — 2026-12-04

### 修复

- **v0.7.45 的 Linux/Windows 构建失败**：`objc2-core-services` 被放在根 `Cargo.toml` 的公共依赖表里，于是每个平台都会把它拉进依赖图。Core Services 没有非 Apple 实现，Linux 和 Windows 上没有任何东西可链接。改为在 `[workspace.dependencies]` 声明、由 app crate 的 `[target.'cfg(target_os = "macos")'.dependencies]` 引用，并把 `objc2-core-services` feature 也加在同一个 target 段。

  验证：`cargo tree -p subtext-app --target x86_64-unknown-linux-gnu -i objc2-core-services` 输出 `nothing to print`——该 crate 在 Linux 目标下已不在依赖树中。

  顺带：根 `Cargo.toml` 是 virtual manifest，不能有 `[target.*]` 段，所以门控只能落在 app crate 里。

## [0.7.45] — 2026-12-04

### 新增（部分）

- **Apple event 处理器接线**：`objc2-core-services` 加入依赖（`AEEventClass` 需要它，且 `setEventHandler:andSelector:forEventClass:andEventID:` 被 `objc2-core-services` feature 门控）；`NSAppleEventManager` 上为 23 条命令各注册一次 handler（manager 按 class + ID 索引，只注册 class 什么也答不上）；handler 类实现 `handleEvent:withReplyEvent:`，安装时用 `respondsToSelector:` 确认；事件带 text 参数时读出，交给 `dispatch`；回复写 null descriptor（不回复的话脚本会一直等）。
- sink 接到 `Workspace`：脚本请求在主线程之外到达，`dispatch` 需要 `Window`，所以经 `AsyncApp::update` + `window.update` 取当前窗口再 dispatch。

### 未打通（已实测定位）

**事件发出但没有分发到 handler。** `osascript` 发 `write to console` 后等到 exit 124，而 handler 自己的日志一行都没有。对照实验：handler 注册成功（23 条）、`respondsToSelector:` 返回 true、字典里没有的命令立即报 `-2753` 而字典里的命令不报——说明注册与字典都正常，缺的是分发。方向指向 gpui 的 `[NSApp run]` 与 Cocoa 期望的启动完成之间还有差异。

这一项在功能矩阵里如实记为「字典已就位、事件分发未打通」，不写成完成。

### 顺带

- 发现并清理了一个实测陷阱：`/tmp/v742`、`v743`、`v744` 三个解包产物与 `dist/SubText.app` 的 bundle id 相同（`com.subtext.editor`），LaunchServices 可能把 AppleScript 事件路由到旧 bundle。测试前先删掉旧解包目录并 `lsregister -f` 重新注册。

## [0.7.44] — 2026-12-04

### 新增

- **SubText 现在可以被 AppleScript 找到并识别了**。上游的 `CotEditor.sdef`（493 行 / 41 元素：8 类、23 命令、31 属性、5 枚举、2 事件）改写成 `resources/SubText.sdef`，打包时复制进 `Contents/Resources/`，Info.plist 增加 `NSAppleScriptEnabled` + `OSAScriptingDefinition`。

  **实测证据**（打包后的 bundle）：
  - `tell application id "com.subtext.editor" to get name` → 返回 `SubText`
  - `count documents` → 退出码 0（命令被识别）
  - `frobnicate`（拼错）→ `-2753` 变量未定义

  最后一条是关键对照：拼错的命令报错、字典里的命令不报错，说明 **`.sdef` 确实被系统解析了**，不是「连上了但什么都没读」。

- `apple_events` 模块：23 条命令的 Apple event ID → `dispatch` 命令名映射表、请求解析、以及接收端 sink，5 条单测。`NSAppleEventManager` 的注册还没接——它需要 `objc2-core-services` 的 `AEEventClass`，而那个 crate 不在当前依赖图里。映射表先写好，是因为它不会随注册方式改变。

### 说明

这一项之前记为「⚠️ GPUI 无此能力」，是错的（0.7.43 已更正为「可行但未做」）。现在字典这一半做完了，从「完全没有」变成「字典就位、事件处理器待接」。

## [0.7.43] — 2026-12-04

### 修复

- **「打开 AppleScript 字典」的原因说错了**。原来提示「AppleScript support does not exist on GPUI」，把责任推给框架。实测表明**连接层是通的**：gpui 非 headless 时调 `[NSApp run]`（不是 `CFRunLoopRun`），所以 Apple event 处理器会被分发；给一个 bundle 加上 `NSAppleScriptEnabled` + `OSAScriptingDefinition` + `.sdef` 后，AppleScript 的报错从 `-1728`（找不到应用）变成 `-2753`（找到应用、命令未定义）。真正缺的是字典本身与 23 条命令的事件处理器，不是 GPUI 做不到。文案改为如实说明。

### 核实（AppleScript 三项的完整评估）

- `NSAppleEventManager` / `NSAppleEventDescriptor` 在 objc2-foundation 0.3 里都有绑定，feature 可直接启用。
- 上游 `CotEditor.sdef` 493 行、41 个元素：8 个类、23 条命令、31 个属性、5 个枚举、2 个事件。
- **这 23 条命令的语义在本项目里已全部实现**（大小写转换、排序、注释、引号、Unicode 规范化、跳转等），缺的只是把它们接到 Apple event 上。
- `orderFrontScriptingDictionary:` 在 macOS 26 上两个重载都不存在（`respondsToSelector` 均为 0），所以「打开字典」这个动作本身还得另找入口（Script Editor 仍在，可打开 `.sdef` 文件）。

结论：这是一项**可行但规模明确**的工作，不是能力缺口。已写入功能矩阵，替换掉原先含糊的「GPUI 无此能力」。

## [0.7.42] — 2026-12-04

### 新增

- **50 条文本命令与上游的一致性，从「审计过一次」变成「一直被测着」**。
  `text_commands_upstream.rs` 存上游 `TextKeyBindingCommand` 的快照（50 条的命令名、
  Swift case 名、默认键位），由 `tools/snapshot-text-commands.py` 从
  `TextKeyBindingCommand.swift` 生成——`.refs/` 不在版本控制里，所以快照要进仓库。
  `the_table_matches_upstream` 逐条比对 `TEXT_BINDINGS`，命令名或键位任何一处漂移都会
  失败并报出是哪条命令。

  写这条守卫时它立刻抓到一个差异：生成器按字母排序产出 `alt-ctrl-f`，而本项目的约定是
  `ctrl-alt-f`（`keymap.rs` 里都是这个顺序）。GPUI 解析的是名字不是顺序，所以这不是
  功能差异，但快照与表格拼写不一致会报出一个并不存在的差异——生成器改为按
  `ctrl → alt → shift → cmd` 排序。

### 核实

- 反向验证：把 Transpose 的 `ctrl-t` 改成 `ctrl-u`，测试报
  `transpose (Transpose): the default chords differ from upstream`，
  `left: ["ctrl-u"] right: ["ctrl-t"]`。恢复后通过。

## [0.7.41] — 2026-12-04

### 修复

- **「布局方向 ▸ 水平」不再道歉**。上游的 `makeLayoutOrientationHorizontal` 只是清一个标志位，而 SubText 始终是横向排版——命令本来就已满足。之前它和「垂直」共用一个 `notice`，把「已是水平」说成「做不到」。现在水平如实确认，只有垂直保留说明。补 UI 测试。
  - 这顺带暴露了一个语义混淆：`notice`（做不到）和 `set_status`（做到了）原本是同一个通道。`set_status` 改为 `pub(crate)`，两者在源码里可区分——`menu_contract` 的契约测试正是靠读 dispatcher 里的 `notice` 调用找「只会道歉的命令」，确认不能长得像道歉。

### 核实（另三项平台受限的实测证据）

- **Option 点击打开 / Option+Shift 显示**：`gpui_pre::platform::app_menu::MenuItem::Action` 只有 `name`/`action`/`os_action`/`checked`/`disabled` 五个字段，**没有修饰键状态**；且 `gpui-pre` 是 crates.io 依赖（不是 git），无法像 gpui-base 那样在 fork 里补。`Open Scripts Folder` 是已有的替代路径。
- **菜单项 tooltip**：同一个 `MenuItem::Action` 没有 tooltip 字段。
- **事件脚本**：上游派发 Apple event（`AEEventID(code: "edod")` / `"edsd"`），脚本还必须是带 `CotEditorHandlers` 的 app bundle，与 AppleScript 字典同一缺口。普通脚本经 `osascript` 运行不受影响。

平台受限项 7 → **6**。

## [0.7.40] — 2026-12-04

### 修复

- **「编码（重新解释）」错记为等价实现**：矩阵说「能力在，但没有入口」，实际上入口是状态栏的编码选择器——选中后询问「转换还是重新解释」，与上游同一个门。已改为 ✅，并补一条端到端测试（字节以 Latin-1 误读成乱码 → 以 Shift-JIS 重解释恢复「日本語」→ 磁盘字节不变）。

### 核实（平台受限项的实测证据）

- **语法检查**：这台 macOS 的语法检查**不产出结果**。`checkGrammarOfString:` 对 5 个明显语法错误的句子 × 4 种语言（en/en_US/de/fr）全部返回 `NSNotFound`（0/20 命中），`checkString:` 带 `NSTextCheckingTypeGrammar` 也返回 0 条；词典本身有 44 种语言且语言已设为 `en`。SDK 注释还要求客户端自己呈现 `details` 并调 `updateSpellingPanelWithGrammarString:detail:`，即需要语法面板。
- **AppleScript 字典**：上游用 `orderFrontScriptingDictionary:` 打开 app bundle 的 `.sdef`；该 selector 在 macOS 26 上**已不存在**（`respondsToSelector` 为 0），SubText.app 也没有 `.sdef`。要支持得先定义整套脚本对象模型，是 bundle 级能力。

两条证据都写进了矩阵，读者不必再猜「为什么这项没做」。

## [0.7.39] — 2026-12-04

### 新增

- **`tools/check-feature-matrix.py`**：功能矩阵里标 ✅ 的行，其中列的反引号标识符必须能在源码里找到，否则 `tools/check.sh` 失败。这拦的是「模块改名或删除后文档还写着完成」——只有几个月后读文档的人才会发现的那种错。
  - 上游 API 名（`NSTextView`、`terminate:`、`SettingsWindowController`）按形状识别后跳过：它们不在本仓库里，检查它们等于每行都失败。
  - 本项目的 `snake_case` 函数名**不**豁免。第一版豁免过，结果注入的假名字照样通过——反向验证暴露了这个洞，已修正。

### 修复

- **功能矩阵 5 行写了不存在或对不上的标识符**：`set_font(None)`、`set_font(mono_font())`、`bump_font(±1.0)`、`set_font`+`set_font_size`、`select_previous/next_outline_item` 都不是本仓库的函数名（前四个连上游 7.2.0 里都没有）。改为真实函数：`set_font_standard`、`set_font_monospaced`、`scale_font`、`reset_font`、`select_previous_outline_item` / `select_next_outline_item`。

### 核实

- **上游 `TextKeyBindingCommand` 全 50 条逐条比对通过**：命令名、顺序、默认键位与上游 7.2.0 **零差异**（脚本从 `TextKeyBindingCommand.swift` 提取 50 条 label 与 21 条默认键位，与本项目 `TEXT_BINDINGS` 逐条对照，0 处不符）。

## [0.7.38] — 2026-12-04

### 新增

- **自动拼写纠正真正生效**。上游设 `NSTextView.isAutomaticSpellingCorrectionEnabled`，由 AppKit 在文本变化时纠正；GPUI 的 `autocorrect` 只是构造期的平台提示，不改变任何文本，所以这里从编辑器已有的变更通知自己实现：
  - `subtext_core::spelling::word_just_finished` 判定「词刚结束」——必须打了边界符（空格、标点）。正在输入中的词不纠正，否则会与读者抢字。
  - 系统词典判为拼错后，替换为词典的第一个候选；没有候选就原样保留，不删除也不乱换。
  - 数字与下划线组成的串不算词，词典对它们没有意见。
  - 命令 *ToggleAutomaticSpellingCorrection* 现在真的切换这个开关。

- 平台受限项从 8 项降到 **4 项**（语法检查、垂直排版 ×2、AppleScript 字典）。

## [0.7.37] — 2026-12-04

### 新增

- **书写方向（LTR / RTL）真正生效**。上游设 `NSTextView.baseWritingDirection`，它决定每个段落从哪一边开始，即使段落里的字符读起来是另一个方向。gpui-base fork 新增 `BaseWritingDirection`（`Natural` / `LeftToRight` / `RightToLeft`）与 `set_base_writing_direction`，`LineLayout::start_align` 接受它；`Natural` 仍是默认，即按首个强字符推断（UAX #9 P2/P3），所以没设方向的调用方行为不变。pin 升到 `7d1af4a5`。
- **四个替换开关与两个面板命令落地**（之前是「平台受限」提示）：
  - *Smart Quotes* / *Smart Dashes* / *Text Replacement* / *Smart Insert Delete* 现在真的切换——GPUI 编辑器有对应的四个开关，命令写设置并推送到每个窗格。
  - *Show Substitutions* 打开设置里的 Edit 面板（同一批开关的另一个入口）。
  - *Show Fonts* 打开设置里的 Appearance 面板（AppKit 字体面板写的就是那两个字族/字号字段）。
- 平台受限项从 13 项降到 5 项。

## [0.7.36] — 2026-12-04

### 修复

- **macOS 双架构发布仍然只有一个能完成**：`max-parallel: 1` 也没解决——v0.7.35 上 arm64 依旧没拿到 runner（`runner_name` 为空）被取消，反倒是 x86_64 建成了。账户只有一个 `macos-latest` 槽位，matrix 的两个 job 无论如何都会在排队时互相卡住。改成**一个 job 内依次构建两个架构**（`package-macos.sh --target …` 跑两遍），上传为单个 `macos` 产物。一个 job 不会和自己抢 runner。

## [0.7.35] — 2026-12-04

### 修复

- **发布流程的 macOS 构建互相抢同一个 runner**：这个账户的 `macos-latest` 并发只有一个槽位，而 `release.yml` 的 macOS matrix（arm64 与 x86_64）默认并行启动。一个拿到槽位，另一个排队到 15 分钟被 GitHub 取消，整个 run 判失败、`Publish the release` 跳过——v0.7.32、v0.7.33、v0.7.34 连续三次都是这个原因（实测 `macOS (x86_64)` 拿到 `runner_name`，`macOS (arm64)` 的 `runner_name` 为空）。matrix 现在设 `max-parallel: 1`，两个架构依次构建。

## [0.7.34] — 2026-12-04

### 修复

- **发布仍会被 macOS runner 配额卡住**：0.7.33 让 CI 跳过 tag push，但一次 `git push --atomic origin main refs/tags/...` 同时产生分支 push 与 tag push，CI 仍被分支 push 触发，于是和 Release 同时启动。两者都要 `macos-latest`，账户配额不够，三个 macOS 任务全部排队到 15 分钟被取消（`runner_name` 为空即从未分配到机器）。现在两个工作流共用一个 concurrency 组（`subtext-macos-runners`，`cancel-in-progress: false`）：后启动的排队等待，而不是把对方饿死。

## [0.7.33] — 2026-12-04

### 修复

- **发布仍会被 CI 抢 macOS runner**：0.7.30 删掉了发布流程里重复的 check 任务，但 CI 本身在 tag push 时也会跑一遍三平台测试，与发布流程的 macOS 构建抢同一批 `macos-latest` 槽位。v0.7.32 上 CI 的 macOS 任务与发布的 arm64 任务互相排队，15 分钟后双双被 GitHub 取消，整个 run 失败、`Publish the release` 跳过。CI 现在跳过 `v*.*.*` tag push：tag 是发布流程要构建的东西，它自己会在每个平台构建并测试，重复一遍只会抢槽位。

## [0.7.32] — 2026-12-04

### 新增

- **变长 look-behind 规则现在生效**：`fancy-regex` 只接受定长 look-behind，Rust `regex` 完全不支持 look-around，而 ICU（CotEditor 实际使用的引擎）接受变长形式。因此上游有 169 条 `.cotsyntax` 规则在本项目里不生效。新增 `rewrite_lookbehind`：把 `(?<=A)B` 改写成 `(?:A)(B)`，`Pattern::find_at` 取捕获组 1 作为 token 范围——断言变成匹配，token 仍然只是 B。支持出现在模式中间（YAML 的布尔规则就是 `(?=…)(?<!…)(?<=…|…)(?i:yes|no)(?=…)`）与嵌套。
- **不可编译规则从 169 降到 43**（12513/12556 生效）。剩下的 43 条不是本项目的缺口：它们是上游数据里本来就不是合法正则的条目（Haskell 的 `\NUL` 类控制字符转义、Scheme/AppleScript 的裸 `*`/`+` 规则、`\LaTeX`、`<![CDATA[` 等字面量），ICU 在 CotEditor 里同样报错。

## [0.7.31] — 2026-12-04

### 变更

- 功能矩阵统计更新：**154/181 完整（85%）**，等价实现 18 项（10%），平台受限
  降到 **9 项（5%）**。拼写检查、建议面板、共享、打印与页面设置都已落地。

## [0.7.30] — 2026-12-04

### 修复

- **发布流程与 CI 抢 macOS runner，导致发布被取消**：`release.yml` 里的
  `Check (macOS)` 与 `ci.yml` 在同一提交上跑完全相同的 fmt/test/UI/clippy/notices，
  而 GitHub 账户的 `macos-latest` 并发槽位有限。v0.7.28 上 arm64 构建先占了槽位，
  重复的 check 与 x86_64 构建排队到 15 分钟被 GitHub 取消（`runner_name` 为空、
  `steps` 为空，即从未分配到机器），整个 run 判失败，`Publish the release` 被跳过。
  删掉重复的 `check` 任务：CI 就是门禁，发布流程负责构建它已通过的那个提交。

## [0.7.29] — 2026-12-04

### 新增

- **建议面板**（*Edit ▸ Spelling ▸ Show Guess Panel*）现在真的会工作：取光标处的单词，向系统词典要候选，在状态栏列出，并把最佳候选写回文档——也就是面板里预选那一行的效果。无单词或无候选时说明原因，而不是静默。
- `subtext_core::spelling` 新增 `word_at` / `word_range_at`：光标落在单词内、词首、词尾都算命中（点过一点也该给建议），多字节字符内部不 panic，下划线与数字属于单词。3 条单测。

## [0.7.28] — 2026-12-04

### 修复

- **Windows 与 Linux 构建失败**（0.7.27 引入）：`printing` 里读 PDF 的 `inflate` 用了
  `#[link(name = "z")]`，Windows 没有 `z.lib`，链接期报 `LNK1181`。这是链接期错误，
  macOS 上 `cargo check` 完全看不出来。已把该函数及其两个帮手一起门控到 macOS。
- **`tools/check-cfg-guards.py` 补上两个洞**：
  - 之前只扫 `crates/*/src/`，漏掉 `tests/`。UI 测试里 `if available()` 包着的
    macOS-only 调用在 Windows 上同样编译不过——0.7.27 的打印测试正是这个形状。
  - 新增 `#[link]` 检查：没有包在 `#[cfg(target_os = …)]` 里的链接属性会让
    非目标平台的链接器去找不存在的库。反向验证过：把 0.7.26 的形状放回去，
    脚本精确报出那一行。

## [0.7.27] — 2026-12-03

### 新增

- **打印与页面设置**（*File ▸ Print…* / *Page Setup…*）现在可用。上游用 AppKit 的 `NSPrintOperation` 加 `PrintTextView` 排版；GPUI 不暴露打印面板与页面模型，但面板只是界面——排版与绘制可以交给 AppKit 自己：离屏 `NSTextView`（编辑器字体、`textContainerInset` 让出边距）、系统 `NSPrintInfo` 的纸张与可打印区域、系统打印面板。
- 分页逻辑放进 `subtext_core::pagination`：纸张、边距、行高与字宽决定每页行数，页与页的字节范围严格平铺（不重不漏），空文稿给一张空白页。纯函数，6 条单测。
- `Page Setup…` 读系统页面几何并在状态栏报告可打印尺寸、每页行数与列数。

### 说明

- 边距取自 `NSPrintInfo.imageablePageBounds`，不是四个 margin 属性：后者在未启动 `NSApplication` 的进程里返回 0，实测同一对象的 bounds 仍正确（576×734 @ (18,40)）。
- PDF 写出走 `NSView.dataWithPDFInsideRect:`，与打印同一套排版；测试用它验证，因为打印面板无法在测试里驱动。

## [0.7.26] — 2026-12-03

### 新增

- **共享**（*File ▸ Share*）现在可用：读系统共享服务列表（macOS `NSSharingService.sharingServicesForItems:`），按 `canPerformWithItems:` 过滤出真正能接收本文稿的服务，执行时用服务标识符调 `performWithItems:`。本机实测列出 8 项（Mail、Messages、Notes、Freeform、Journal、Reminders、Shortcuts 及一个第三方扩展）。
- 上游用 `NSSharingServicePicker`，那是一个锚在视图上的 AppKit 弹出层，GPUI 没有锚点可用；但弹出层只是「菜单」，服务本身不需要窗口。因此改成状态栏列出服务名 + `share_with` 执行，共享出去的东西与上游一致。
- Windows/Linux 没有系统共享服务，菜单项保留并说明原因。

## [0.7.25] — 2026-12-03

### 修复

- **Windows 上的 CI 失败**：`tools/check-cfg-guards.py` 用 `Path.read_text()` 读源码，Python 在 Windows 上默认用本地代码页（cp1252），遇到源码里的中文注释直接抛 `UnicodeDecodeError`。已显式指定 `encoding="utf-8"`；`tools/generate-notices.py` 的读写也一并固定为 UTF-8，避免同一个坑。

## [0.7.24] — 2026-12-03

### 新增

- **拼写检查**（*Edit ▸ Spelling ▸ Check Spelling*）现在真的会检查：走系统词典（macOS `NSSpellChecker`，经 `objc2-app-kit` 调用，GPUI 本身已依赖同一套绑定），有选区查选区、否则查全文，结果用红色波浪下划线画在语法颜色之上。`subtext_core::spelling` 负责可复现的部分（查哪段文本、报告范围如何清洗与排序、字符边界与选区边缘如何处理），因此这部分能在没有词典的环境里单测。
- **连续拼写检查**（*Check spelling while typing*）：编辑后重新检查；关掉时清除下划线，与 AppKit 的行为一致。
- Windows/Linux 没有系统词典，命令保留并在状态栏说明原因。

### 说明

- 语法检查（*Grammar Checking*）仍为平台受限：`NSSpellChecker.checkGrammarOfString:` 存在，但结果是一组 `NSGrammarDetail`，需要一个「语法与拼写」面板来呈现，该面板尚未实现。
- 自动拼写纠正仍为平台受限：它依赖系统在输入时改写，GPUI 输入层没有该钩子。

## [0.7.23] — 2026-12-03

### 修复

- **0.7.21 的 Linux/Windows 构建失败**：`text_replacements` 写成 `if cfg!(target_os = "macos") { return macos_replacements(); }`，而 `macos_replacements` 本身只在 macOS 上存在。`cfg!` 是运行期布尔值，里面的调用在所有 target 上都要类型检查，于是非 macOS 编译报「cannot find function」。已改为 `#[cfg]` 分支配平。

### 新增

- `tools/check-cfg-guards.py`：源码级检查「只在某平台定义的函数被无门控代码调用」这一类缺陷。它已接入 `tools/check.sh` 与 CI，能精确复现 0.7.21 的失败形状（脚本自身带说明与验证）。这一层是必要的：`--full` 的 cross check 只覆盖 `subtext-core`，app crate 需要本地没有的交叉 C 工具链，因此这类错误原本只能由 CI 发现。

## [0.7.22] — 2026-12-03

### 新增

- **语法高亮的正则引擎加了回溯回退**。CotEditor 用 `NSRegularExpression`（ICU）编译规则，其中 look-around、原子组、占有量词等 Rust `regex` 不接受；此前这些规则被静默跳过，导致 SVG、Fortran、Ada、AsciiDoc 等 43 个语法的部分着色缺失。现在线性规则仍走 `regex`（保留线性时间保证），只有 `regex` 编译失败的规则才交给 `fancy-regex`；ICU 的 `\R` 按其定义展开。
- 12556 条规则里可编译的从 11519 条增加到 12387 条；仍有 169 条使用变长 look-behind，两个引擎都不支持，这些规则不生效。新增守卫测试按包统计可编译规则数，防止回退。

## [0.7.21] — 2026-12-03

### 新增

- **替换文本** 现在真正生效：读系统「文本替换」词典（系统设置 ▸ 键盘 ▸ 文本），对选区做整词替换。规则同样对着真实 `NSTextView` 实测：大小写不敏感、保留词典里的写法、只替换完整单词（`xshi`、`shix`、`shishi` 不动，`(shi)`、`shi.`、`中文shi中文` 会替换）、斜杠与撇号算词字符（`shi/`、`shi's` 不动）、长词条优先。
- 词典每次执行时读取，因此在系统设置里新加的条目不用重启就生效；列表为空和平台没有词典是两条不同的提示。

### 说明

- Windows / Linux 没有系统级文本替换词典，命令会说明原因而不是静默无操作。

## [0.7.20] — 2026-12-03

### 新增

- **替换引号 / 替换破折号** 现在真正生效，不再只是「系统替换服务仅 macOS」的提示。两个命令对选区做纯文本变换，规则对着真实 `NSTextView` 逐条实测：
  - 引号按上下文开合：起始或空白/左括号/斜杠/破折号之后是开引号，字母数字之后是闭引号；`don't`、`5'2"` 里的撇号按词内处理；`'tis`、`'n`、`'s`、`'t` 这类缩约形式按 AppKit 的实测结果决定开合。
  - 破折号按连字符数：两个连字符在数字之间是 en dash（`1--2` → `1–2`），其余是 em dash；三个连字符给一个 em dash，四个给两个，依此类推；被选区边界截断的一串连字符完全不转换。
  - 与 AppKit 一样，变换后光标停在第一个被改字符之后。

### 说明

- 「替换文本」仍依赖系统「文本替换」词典（系统设置 ▸ 键盘 ▸ 文本），GPUI 没有该数据源，保持提示并保留菜单项。

## [0.7.19] — 2026-12-03

### 新增

- **开始朗读 / 停止朗读** 真正可用，不再只是「系统服务仅 macOS」的提示。有选区时朗读选区，没有选区时朗读整篇，与 `NSTextView.startSpeaking(_:)` 一致。文本经标准输入交给系统语音命令，不进命令行也不经剪贴板；Windows 与 Linux 分别用 PowerShell 的 `System.Speech` 与 Speech Dispatcher 的 `spd-say`。
- 菜单门控照 AppKit 的实测结果：空文稿时「开始朗读」禁用，朗读进行中「停止朗读」才可用。切换标签页或关闭正在朗读的文稿会停止朗读。

### 说明

- 朗读用各平台自带语音，因此音色、语速跟随系统设置，SubText 不提供自己的语音选择界面（上游也没有）。
- Windows / Linux 的朗读只做了编译检查，未在真实桌面上听过。

## [0.7.18] — 2026-12-03

### 新增

- **智能引号、破折号与双空格句号**：Mode 面板的三个开关现在真正生效，位置随所选模式（General 或某个语法）。只在交互键入时转换——引号按上下文配成弯引号对，破折号按 AppKit 规则在数字之间用 en dash、其余用 em dash，句末连按两个空格补成「. 」。粘贴、输入法组合与程序化写入保持原样。
- **智能插入删除**：按词粒度（双击选中）复制时带上智能粘贴标记，粘贴会按需在两侧补一个空格；删除整词选区时一并带走相邻的一个空格，与 `NSTextView.smartInsertDeleteEnabled` 一致。

### 说明

- 「文本替换」仍依赖系统「文本替换」词典，GPUI 没有该数据源，保持禁用并注明原因是平台受限。
- gpui-base fork pin 更新至 `a1832df4`（分支 `feat/text-substitutions-smart-insert-delete`），新增 6 条输入层单元测试。

## [0.7.17] — 2026-12-03

- Edit 菜单的「按 Unicode 码点插入」现在打开文档内面板，支持字符预览、最近记录和连续插入。字面换行码点原样写入磁盘；只读文稿的菜单项禁用。

- 同步 CotEditor 新增的 AsciiDoc 语法包，支持识别 `.adoc` 和 `.asciidoc`。语法高亮和大纲仍受部分 ICU 正则规则的兼容性限制。

## [0.7.16] — 2026-12-03

- Mode 面板的自动闭合括号和引号开关现在修改所选语法的设置。切换语法时，立即应用该语法的自动闭合设置。
- 多个标签同时发生外部修改时，逐个提示。保存确认仅对当时的磁盘版本生效。Ask 和 Update 模式下，自动保存遇到外部修改时暂缓写入。

## [0.7.15] — 2026-12-03

### 新增

- **实时检测外部文稿改动**：沿用应用的 2 秒轮询，按文档的修改时间/文件长度检测；General ▸ *When document is changed by another application* 的三个策略现在在文件被改动时生效：Keep 忽略，Update 自动重载，Ask 弹出 Keep/Update 决策框。保存前仍保留竞态检查。

## [0.7.14] — 2026-12-03

### 新增

- **查找高级文本匹配选项生效**：严格区分字符、忽略变音符号、忽略全半角宽度；NFD/限定的 East Asian width fold 只用于文本查找，命中范围映射回原文 grapheme，替换范围保持准确。Unicode TR#29 词边界继续禁用。
- **⌘单击添加/移除插入点**：保留现有光标，二次单击移除对应插入点；Windows/Linux 使用 Control 单击，拖动仍执行普通选择。

### 修复

- **URL 编码不再二次编码**：上游 7.2 的 `urlPercentEncoded` 会先把合法的
  `%XX` 序列解码再重新编码，因此 `a%20b` 编码后仍是 `a%20b`、`%41` 变成 `A`、
  `%E3%81%82` 保持原样；解不出 UTF-8 的合法序列（如 `%FF`）原样保留而周围照常
  编码。SubText 此前对 `%` 一律编码（`a%20b` → `a%2520b`），现已对齐。
- **URL 解码遇无效转义时整段不动**：上游是
  `removingPercentEncoding ?? substring`，Foundation 对「`%` 后不是两位十六进制」
  与「解出的字节不是 UTF-8」都返回 `nil`，因此整段保持原样。此前 SubText 会把
  能解的部分解掉（`a%20b 100%` → `a b 100%`），现在与上游一致。
- 用上游 `StringURLEncodeTests.encode` 的 11 条断言逐条钉住。
- **Delete to End of Paragraph 不再误删到视觉行尾**：新增 gpui-base `DeleteToEndOfParagraph`，跨软换行删除到逻辑段落尾并写入 kill buffer；⌃K 对应上游的段落尾删除。
- **滚动命令方向与编辑器负向滚动偏移一致**：Scroll Up 向 0、Scroll Down 更负，Scroll to End 到达文档底部；均不移动光标。

## [0.7.13] — 2026-12-03

### 新增

- **文本编辑命令 50/50 全部实现**（上游 `TextKeyBindingCommand` 全 50 条）：
  补齐 *Move Paragraph Backward/Forward Extending Selection*、
  *Move Page Up/Down Extending Selection*、*Delete to Beginning of Paragraph*、
  *Yank*。默认键位逐条照抄上游 `shortcuts` 属性——上游大部分方向键命令
  （*Move to Left/Right End of Line*、词选择、行选择、全部滚动命令等）**没有**
  默认键，面板键列因此与上游一样留空；有默认键的是 ⌃F/B/P/N、⌃⌥F/B、⌃A/E、
  ⌃V、⌃⇧F/B/P/N/V、⌃⌥⇧F/B、⌃⇧A/E、⌃K、⌃T、⌃Y。

### 修复

- **⌃A/⌃E 现在是段落（逻辑行）命令，⌘←/⌘→ 才是视觉行**：此前两者都映射到
  `MoveHome`/`MoveEnd`，在软换行下 ⌃A 会先停在视觉行首——与 AppKit
  `moveToBeginningOfParagraph:` 的语义不符。已在 gpui-base fork 加
  `MoveToBeginningOfParagraph`/`MoveToEndOfParagraph` 及其选择变体、段落删除、
  页选择，并把默认绑定按 AppKit 重新对齐（⌃A/⌃E 段落、⌃Y yank、⌥⇞/⌥⇟ 翻页）。
- **⌃Y 取回上一次 kill 的文本**（AppKit kill/yank 语义）：⌃K、⌃U、
  `deleteToBeginningOfParagraph` 会把删掉的文本存进 kill 缓冲，⌃Y 放回；
  与剪贴板互不干扰。

### 依赖

- `gpui-base` 的 `[patch.crates-io]` 修订 `7d6aaa2d` → `96aadf0f`
  （`jincaiw/gpui-kit` 分支 `feat/text-commands-paragraph-yank`）。

## [0.7.12] — 2026-12-03

### 新增

- **文本编辑命令补齐到 45/50 条**（上游 `TextKeyBindingCommand` 全 50 条中）：
  - 新增 *Move to Left/Right End of Line*（及其 Extending Selection 变体）
  - 新增 *Move Left/Right Extending Selection*
  - 新增 *Move to Beginning/End of Paragraph Extending Selection*
  - 新增 *Delete to Beginning of Paragraph*
  - 新增全部 6 条滚动命令 *Scroll Line/Page Up/Down*、*Scroll to Beginning/End of
    Document*（移动视图、不动光标，走编辑器公开的滚动 API）
  - 新增 *Transpose*（⌃T，经 `textops::transpose`，多字节安全）
  - Shortcuts 面板按上游 5 个分类（Movement / Selection / Deletion / Editing /
    Scrolling）分组显示。

### 重构

- **文本编辑命令表移入独立手写模块 `crates/subtext-app/src/text_commands.rs`**。
  `keymap.rs` 是 `tools/generate_menu.py` 的生成物（AGENTS §3），此前文本命令被手写在
  其中，重跑生成器会丢失。现恢复 `keymap.rs` 为纯生成物，文本命令、`TextAction`、
  `TextCategory`、`text_bindings_with_overrides` 与相关测试都在 `text_commands.rs`。

### 已知差异（记账，不阻塞）

- 余 5 条（yank、Move Paragraph Backward/Forward Extending Selection、Move Page
  Up/Down Extending Selection）因 gpui-base 无对应动作、又不宜用错误动作冒充，见
  `docs/PLAN.md` 缺口表。

## [0.7.11] — 2026-12-02

### 修复

- **词移动把 `.` `,` `:` 当词分隔符（对齐 CotEditor）**：上游 `EditorTextView.wordRange`
  把这些标点当额外分隔符，⌥→ 在 `foo.bar` 里停在 `foo` 处，而不是跳过整个点名。
  已在 gpui-base fork 的 `previous_start_of_word_at`/`next_end_of_word_at` 里移植上游
  `nextWord` 的裁剪逻辑（fork 提交 `7d6aaa2d`，分支 `feat/word-word-delimiters`）。
  因为改的是边界函数本身，光标移动、按词选择、按词删除、以及多光标（`move_all_cursors`）
  全部一并生效，应用层无需特判。`word_movement_stops_at_the_coteditor_delimiters`
  钉住 `0→3→4→7`（前）与 `7→4→3→0`（后）的逐步行为。

## [0.7.10] — 2026-12-02

### 修复

- **文本编辑命令的选择类命名对齐上游 7.2**：*Move Forward Extending Selection* 等
  12 条选择命令此前用旧写法「… and Modify Selection」，与 CotEditor 7.2 的
  「… Extending Selection」不一致；面板里现在与上游同名。

### 新增

- **文本编辑命令补齐到 29 条**：新增 *Move Page Up/Down*（⌥⇞/⌥⇟ → `MovePageUp`/
  `MovePageDown`）与 *Move to Beginning/End of Paragraph*（⌃A/⌃E → `MoveHome`/
  `MoveEnd`）。
- **Shortcuts 面板按上游分类分组**：文本编辑命令现分成 *Movement* / *Selection* /
  *Deletion* 三个小标题，与上游 `TextKeyBindingCommand.Category` 一致。

## [0.7.9] — 2026-12-02

### 修复

- **文本编辑命令里「按词移动」真的按词移动了**：0.7.7 的表把 *Move Word Forward*
  与 *Move Word Backward* 误映射到字符移动（`MoveRight`/`MoveLeft`），谁把这两条
  命令改到别的键上，得到的是一格一格的字符步进而非一个词的步进。现已改为框架的
  `MoveToNextWord`/`MoveToPreviousWord`，并补了回归测试（`word_commands_carry_word_actions`）。

### 新增

- **Shortcuts 面板的文本编辑命令补齐到 25 条**：新增 *Move Word Left/Right*、
  以及全部「按词修改选择范围」（⌃⌥⇧F/B、⇥⌥←/→）等命令；面板现在列出**每一条
  已绑定的命令**（此前 19 条绑定里有 9 条不在面板上，用户看不到也改不了）。
  上游 50 条里框架动作集装不下的（transpose/yank、6 条滚动、line-end/paragraph
  移动、deleteToBeginningOfParagraph、paragraph 选择对）如实缺席并注明原因。

### 已知差异（记账，不阻塞）

- 词移动不把 `.` `,` `:` 当额外分隔符：上游 ⌥→ 在 `foo.bar` 停于 `foo`，SubText
  依 UAX #29 把 `foo.bar` 当一个词。改它要么动 gpui-base fork、要么在 workspace
  层自算边界（只看得见主光标、多光标退化为单光标）。0.7.9 选择保留多光标、记账。

## [0.7.8] — 2026-12-02

### 新增

- **接口语言新增 Magyar（匈牙利语）**：上游 7.2.0 的新本地化（Torma Zsolt）。
  471 条按上游 `.xcstrings` 目录逐条对译（以 zh-Hans 值反查英文键），未覆盖的
  串落回英文原文；General 面板的语言单选变成三项。设置窗口的标签列宽对匈牙利语
  按英文处理（词长）。
- **Mode 面板：语法行的右键菜单 *Restore***（上游 7.1.0 的 `contextMenu(for:)`）：
  移除语法自己的 mode，让 General 的选项重新生效——上游写回框架默认值，SubText
  移除覆盖，同一语义、单一事实来源。
- **Format 面板：用户语法的右键 *Import…* / *Delete***：Import… 打开文件对话框，
  把选中的 `.cotsyntax` 文件夹拷进用户 Syntaxes 目录（下次语法合并生效）；Delete
  删除用户目录里的语法包（仅用户语法有此菜单，内置语法不可删——与上游
  `isBundled` 的界线一致）。

### 修复

- 无。

## [0.7.7] — 2026-12-02

### 新增

- **Shortcuts 面板的文本编辑命令**（上游 7.2.0 的 `TextKeyBindingCommand` /
  `TextKeyBindingMap`）：面板新增 *Text Editing* 区，列出移动光标、修改选择范围、
  删除等不在菜单里的命令（⌃F/⌃B/⌃P/⌃N、⌃K、⌥⌫、⌘⌫ 等）及其生效快捷键；可按
  菜单命令同一套对话框改键、单项恢复、全部恢复、撤销。自定义契约与上游一致：
  覆盖替换默认、空串停用、与默认相同即视为未自定义、被别的命令显式占用的键拒绝、
  与菜单命令默认共享的键放行（如 ⌘⌫ 同时是 Edit ▸ Delete 与「删除到行首」的默认）。
  上游 50 条命令中框架动作集装不下的（transpose/yank、scroll 系列、
  deleteToBeginningOfParagraph）如实缺席，原因记录在 `keymap.rs`。
- **SRT 与 WebVTT 语法**（上游 7.2.1 新增的字幕格式）：按上游 `.cotsyntax` 包
  原样收入，时间轴行高亮与大纲随包生效。

### 修复

- **核对记录**：Delete 仅删自动插入的括号、文件夹搜索正则 `^`/`$` 逐行匹配均已
  实现并有测试（gpui-base fork 的 `auto_closed_pairs` 与 `Searcher` 的
  `multi_line`）；词移动把 `.` `,` `:` 当分隔仍缺——分词在 fork 内，待上游 PR，
  见 `docs/PLAN.md` 缺口表。

## [0.7.6] — 2026-12-01

### 新增

- **文件浏览器侧栏重写为真浏览器**：此前侧栏的 *File Browser* 只是最近文件列表。
  现在是上游 `FileBrowserViewController` 的对应物——活动文档所在目录的树（文件夹在前、
  Finder 式大小写不敏感+数字排序）、500 ms 防抖过滤（命中父级自动展开、无结果显示
  *No Filter Results*）、"+" 按钮新建文件/文件夹、右键菜单（在 Finder/文件管理器中显示、
  新窗口打开、外部编辑器打开、移到废纸篓、复制、新建、显示隐藏文件）、双击/回车打开、
  方向键导航、⌘C 复制纯文本路径。展开状态与隐藏文件开关随设置持久化；目录读取全部在
  后台线程。Folder Find 结果行的 **Reveal in File Browser** 随之回归。
- **缩进检测对齐上游 `detectedIndentStyle`**：*Detect indent style on document opening*
  逐行复刻上游 `String+Indenting.swift` 的语义——只看前 100 行的行首字符（Tab 一行、
  两空格起头的行算空格一行），至少 3 行才下结论，某一种以 2:1 以上的多数胜出才算数。
  此前 SubText 只检出「空格 + 宽度取 gcd」，一个 Tab 缩进的文件永远检测不出、宽度还会
  被某几行的连续空格拉走；现在 Tab 文件照上游保持字面 Tab，空格文件沿用模式/Edit 面板
  的宽度而不猜一个。
- **Format ▸ Tab Width 是文档自己的状态**：此前在「模式带缩进覆盖」的文档上，菜单改的
  是模式本身（所有该语法的文档跟着变），与上游 `DocumentViewController.tabWidth`（写
  文本视图，不写模式）不一致。现在宽度与 Tab/空格选择都记在文档上，压过模式的 options；
  只有当「模式 options 或 Edit 面板默认值」这条基线真的被改掉时（Settings 编辑、换语法）
  才按上游 7.2.1 `f574a7a` 的语义清除——改模式的其它选项不再误伤已选的宽度。
- **命令行与 CotEditor 的 `cot` 对齐**：`subtext` 现在认 `-v`/`-h`/`-w`/`-g`/`-r`/`-n`/`-s`/`-l`/`-c`/`--goto` 与 stdin（`-` 或管道）。`-w` 让调用方等到窗口关闭（可当 `$EDITOR`），`-g` 不在前台打开，`--goto FILE:LINE:COLUMN` 按上游的模糊行号语义跳转（负数从末尾数），`-r` 只读、`-s` 指定语法只作用于这次启动打开的文档。
- **Edit › Indent with Tab key 生效**：关闭后 Tab 插入字面制表符、Shift-Tab 仍反缩进（借助上游 gpui-base 新增的 `set_indent_with_tab`）。
- **Window › Indent wrapped lines 宽度生效**：开启后按设定字符数固定悬挂缩进（上游新增 `WrappingIndent::Hanging`）。
- **Page guide / Link 点击**：改用上游新增的 `line_number_width` 与 `index_for_mouse_position`，竖线对齐装订线、⌘点击按鼠标位置命中链接。
- **Mode › Automatic symbol balancing**：此前开关无效。现在关闭后输入左括号/引号不再自动补全右括号/引号，开启（默认）保持原自动闭合行为；按文档语法的 Mode 生效。
- **Edit › Link URLs in document**：此开关此前无效。现在识别文本中的 http/https/ftp 与 www. 链接并加下划线；**Command-click（Windows/Linux 为 Ctrl-click）打开链接**。URL 范围在重高亮时缓存，逐帧不重扫。
- **Integration 面板报告命令行工具的真实状态**：探测 `/usr/local/bin/subtext` 与 `PATH`，按「未安装 / 指向自身 / 指向别处 / 悬空链接」显示图标、tooltip 与 `installed at <path>`；说明文字按装没装分别给出怎么装、能做什么。
- **View › Page guide**：在 Appearance 面板设置的列宽处画一条竖向细线（默认关闭，用文本色）。
  线由光标位置
  反推文本原点后按字体逐字度量列宽绘制，因此不依赖未公开的装订线宽度；随窗口/字号变化重算。

- **命令行细节跟上游 7.2.0 对齐**：`--goto` 改为从右取最多两个整数，文件名里的
  冒号（含 Windows 盘符）不再被吃掉；非 UTF-8 的管道按上游原文报错并退出 1，
  不再静默打开空文档；`-r`/`-s`/跳转只作用于这次启动打开的文档并跳过目录；
  字号放大上限从 4 倍提到上游的 6 倍。

### 修复

- **缩进宽度真的生效了**：此前编辑器从不把 `tab_width` 交给 gpui-base，Tab 键、
  缩进参考线、软换行续行与装订线一律按默认的 2 列算，设置里的 4 与 Format ›
  Tab Width 都只是记了个数。现在每篇文档按「文档自身缩进 → 模式覆盖 → Edit 面板」
  这条链把宽度与制表符/空格交给编辑器（与上游一致：文档状态压过模式 options），
  改设置、改语法、改 Tab Width 都立即生效。
- **同一个文件写两遍只开一篇**：`subtext a.md ./a.md` 以前会开两份，于是 `-r`、
  `-s` 与跳转按「第几篇文档」定位时就落到错的那份上。现在按解析后的真实路径去重
  （还不存在的 `-n` 新文件按字面比较，见上游 7.2.0 `d6808ed`）。
- **把文字替换成空时，查找面板也报告结果**：此前替换字段为空就什么都不显示，
  可「删掉这些词」正是替换成空；现在结果照常显示（如「12 replaced」），只有
  Clear 按钮跟着文本走。顺带修好正则模式下单次替换的结果因反转义而永不出现、
  以及它被随后的刷新清掉的问题（上游 7.2.0 0365d59）。
- **Prevent Editing 变成每篇文档的状态**：此前是全局设置，翻转一篇文档等于翻转所有窗口的所有文档。现在每篇文档各自可编辑/只读，菜单项在 *Prevent Editing* / *Allow Editing* 之间改标题，工具栏铅笔的按下状态与上游一致（按下 = 已锁定），状态栏徽标与行尾选择器只看当前文档。
- **Edit › Select Column Up/Down 走视觉行**：此前按逻辑行行走，在软换行段落里按一次会跳到
  下一段。现在沿屏幕上画出来的行走（软换行一段是好几行、折叠一段是一行），列仍按显示列
  （Tab 停靠点、宽字符 2 列）对齐，短行夹到行尾。借助上游新增的
  `DisplayMap::offset_to_display_row` / `display_row_column_to_offset`。
- **Window › Indent wrapped lines**：该开关此前完全无效。现在开启时软换行续行沿用首行缩进
  （`WrappingIndent::Same`），关闭时续行顶格（`None`）。宽度见「新增」一节：上游
  `WrappingIndent::Hanging` 落地后已按设定字符数生效。
- **Integration 面板的 rmate 描述挪进开关标签**：上游 7.2.0 `7edb3d0` 把说明文字放进
  checkbox 的标签（标题下一行），端口行紧随其后；SubText 原来把说明放在端口行之后。
  描述文案同步更新——rmate 已实现，不再是「监听器尚未实现」的旧话。

## [0.7.0] — 2026-11-30

### 工程

- **UI 框架升到 gpui-kit 0.11.0**（底层 `gpui-pre` 0.3.10 → 0.3.14、`gpui-fast` 0.1.12 →
  0.1.19）。跨 0.9.0 / 0.9.1 / 0.10.0 / 0.11.0 四个版本，收益集中在编辑器本体与组件：光标与
  IME、软件键盘、大文档软换行、Diff 与 Markdown 渲染、DataTable / Tabs / Menu 等。完整评估与
  改动清单见 `docs/UPGRADE-GPUI-0.11.md`。
- **更新检查自带 GitHub 客户端**。gpui-kit 0.11.0 移除了 `http_client::github`（Zed 的
  `gpui-pre-http-client` 0.3.14 不再提供），`crates/subtext-app/src/github.rs` 收下
  `latest_github_release` 与两个 release 类型，行为不变。
- **技能同步到 v0.11.0**：`.agents/skills` 重新安装（仅 `coding-guides.md`、`usage.md`、
  `design-guides.md` 三个参考文件有更新），`skills-lock.json` 的 `ref` 改为 `v0.11.0`。
- **语法定义同步到 CotEditor 7.2.0**：26 个落后的 `.cotsyntax` 包更新（提升高亮准确度与性能）；
  核对上游 `Main.storyboard` 后确认菜单栏与 76 条快捷键与 7.2.0 完全一致。
- **tree-sitter 查询与 grammar 同步**：15 个语言（Bash、C/C++、CSS、Java、JavaScript、Lua、
  Python、Ruby、Rust、Swift、TypeScript、C#、PHP）的高亮/大纲查询更新到 7.2.0，并把
  tree-sitter-c-sharp 0.24.0、php 0.25.2（另 scala 0.26.14、sequel 0.3.13）对齐上游；
  Kotlin 因 pinned grammar 缺 `null` 节点保留旧查询，SQL 因 grammar 不同暂不迁移。

### 新增

- **rmate 远程编辑**：Integration 面板开启后，rmate 客户端送来的文件会在 SubText 中打开（显示远程
  文件名），**保存时写回远程主机**（save/data 握手）；断连时给出提示。
- **开文档到标签页/新窗口（Open documents in tabs）**：Window 面板该选项的 *Never* 生效——已有文档的
  窗口中再打开文件会开**新窗口**而非新标签；其余选项遵循标签页行为。
- **内嵌语言高亮（tree-sitter injections）**：按各语法的 `injections.scm` 叠加子语言高亮——
  HTML 的 `<script>`/`<style>` 按 JavaScript/CSS 着色，Makefile 配方按 Bash，Rust 宏体按 Rust；
  子语言颜色覆盖父语言。支持 `injection.combined`（PHP 的 HTML 跨 `<?php ?>` 片段合并解析）。
- **打开时检测缩进（Detect indent style on document opening）**：此前该开关无效。现打开文件时按行首
  空白推断缩进（空格取各行缩进宽度的最大公约数；含制表符则不猜测），记为**该文档**自身的缩进，
  优先于 Edit 面板默认、低于显式 mode 覆盖；Format 的 Tab 宽度/展开制表符改写该文档的缩进。
- **按语法（Mode）分别设置**：Mode 面板左侧模式列表现列出「General + 各语法」，可选中某个语法
  单独设置其**字体、缩进（含自定义开关/宽度/空格或制表符）、补全**等；运行时按当前文档语法
  取用对应模式（字体、补全、缩进命令与 Tab 宽度）。未自定义的语法回退到 General。
- **启动行为（On startup）三选项生效，并支持零文档窗口**：此前窗口总是新建一个未命名文档。现按
  `no_document_on_launch_option`：*Create New Document*（默认）新建、*Do Nothing* 开空窗口、
  *Show Open Dialog* 开空窗口并弹出打开面板。空文档窗口的编辑区渲染为空页、相关菜单自动禁用。
- **自动保存（Enable Auto Save with Versions）**：此前该开关无效。现开启后，文件型文档在最后
  一次编辑约 2 秒后原地写回（无对话框、无状态提示）；失败（权限、编码不可表示）则保留脏标记
  交给手动保存。SubText 无版本库，故为原地保存。默认关闭。
- **重开上次会话的窗口（Reopen windows from last session）**：此前该开关无效；现记录每次打开/关闭/
  另存为后仍打开的文件路径，启动时若开关开启且命令行未指定文件则重新打开它们（不存在的跳过）；
  未命名文档不记录。
- **保存时自动去除行尾空白**：Edit 面板的「Automatically trim trailing whitespace」此前只是开关；
  现保存时按设置清理每行行尾空白，「包括仅空白行」选项也生效（默认关，行为变化仅在其开启时）。
- **设置导入/导出（General 面板）**：此前 Export…/Import… 是禁用的占位按钮；现用系统文件对话框
  导出当前设置为可移植 JSON，或从文件导入并立即应用（替换设置、重投影主题、重建菜单）。对应
  CotEditor 7.2 把设置导入/导出放进 General 面板的做法。
- **高亮所选文本的全部实例（Highlight instances of selected text）**：此前 Edit 面板已有开关与
  Delay 却无行为；现补上——选中单词后在设定延迟（默认 0.5s）内高亮全文所有同名实例，用独立
  装饰集合绘制，不影响查找/警告标记；默认值对齐 CotEditor（开启、0.5s）。
- **可隐藏语法菜单项（Customize Syntax Menu）**：Format 设置面板的「Available syntaxes」每行
  变为开关，取消勾选的语法从 Format ▸ Syntax 菜单和工具栏语法弹层中移除；当前文档所用的
  语法始终保留，隐藏只影响菜单、不影响已使用它的文档。对应 CotEditor 7.1 的同名功能。
- **命令快捷键可自定义（Shortcuts 面板）**：点击任一命令的快捷键弹出输入框改键，冲突或缺少
  修饰键会被拒绝；每项可单独「恢复默认」，另有「全部恢复」和「撤销」。keymap 生成器新增
  `bindings_with_overrides`，安装时按设置里的覆盖构建键位。对应 CotEditor 7.2 的 Shortcuts
  自定义（菜单命令部分）。

### 修复

- **General「Manage Warnings…」可用**：打开弹窗，提供「Inconsistent line endings」告警开关（写入
  `suppresses_inconsistent_line_ending_alert`）；此前按钮禁用。新增 UI 测试。
- **General「Inconsistent line endings」开关生效**：打开行尾不一致的文件时在状态栏提示（CotEditor 为弹窗，
  SubText 用状态栏），关闭该开关即不再提示。
- **Edit「Auto indent」开关生效**：此前无行为；现映射到编辑器的智能缩进——开启时回车保留上一行缩进，
  关闭则回车不自动缩进。默认开启（与 CotEditor 一致）。
- **Edit「Highlight braces」开关生效**：此前匹配括号提示始终出现；现关闭该开关即不再提示
  （仍跟踪配对，重新打开即刻恢复）。
- **打包：DMG 在受限环境优雅降级**：当 `hdiutil` 不可用（沙箱/受限 CI 会拒绝挂载镜像）时，
  `tools/package-macos.sh` 现在打印警告并保留已生成的 `.app` 与 `.zip`，不再整体失败；
  设置 `SUBTEXT_REQUIRE_DMG=1` 可恢复为强制失败（正式发布用）。
- **「文件被其他程序修改」选项在保存时生效**：此前 `document_conflict_option` 无效。现保存时若发现
  磁盘文件已变：*Keep SubText's version* 直接覆盖（默认，行为不变），*Update to modified version*
  从磁盘重载该文档，*Ask how to resolve* 中止保存并在状态栏提示（再次保存即覆盖，或用 Revert 重载）。
- **注释插入的两个选项现在生效**：Edit 面板的「Insert comment delimiters after indent」与
  「Add a space to comment delimiters」此前被硬编码（总是加空格、总在缩进后）；现按设置调整，
  且默认「加空格」改为 **true** 以对齐 CotEditor 默认。
- **Appearance ▸ System/Light/Dark 现在生效**：此前该单选只写设置、不改变界面；现按
  `document_appearance` 选择组件主题模式（System 跟随主题，Light/Dark 强制），并在设置变化时
  重新投影。原生窗口外观仍随系统（公开 API 无 per-window setter）。
- **「Current line: Change background color」开关无效**：此前编辑器的当前行背景恒由主题绘制，
  与设置无关；现按 `highlight_current_line` 决定是否绘制（Window 面板开关现在真的生效）。

---

## [0.6.2] — 2026-11-10

### 修复

- **Linux 启动失败静默无输出**。0.6.1 在麒麟 V10 上仍可能「点击图标没有任何反应」，原因是
  失败发生在窗口之前，而桌面启动器不显示 stderr。现在三种路径都会留下痕迹：
  - `DISPLAY` 与 `WAYLAND_DISPLAY` 都为空时，GPUI 会静默进入 headless 模式，进程活着但没有
    窗口；SubText 现在直接报错退出，不再假装在运行。
  - 显示服务器连不上时 GPUI 在 `connect_initially` 里 panic，原进程以 101 退出；
    panic 钩子现在把消息和回溯写入日志，并尽量弹出对话框。
  - 没有可用 GPU 适配器时 `open_window` 返回错误，旧代码打印一行后从回调返回，事件循环
    继续跑——进程一直活着却没有窗口。现在报告原因并以状态 1 退出。

  在 Docker 里用纯软件渲染（Xvfb 与 Xorg dummy，只有 llvmpipe）复现了最后一种：Vulkan
  适配器因请求的 `max_color_attachments` 高于驱动上限被拒，GL 适配器没有可用的
  surface format，随后进程以 124（超时）结束。图形设备不可用的机器——尤其是没开 3D
  加速的虚拟机——正是这个症状。

### 新增

- **启动日志**。每次启动写入 `~/.local/state/subtext/startup.log`（遵循 `XDG_STATE_HOME`；
  macOS 为 `~/Library/Logs/SubText/`，Windows 为 `%LOCALAPPDATA%\SubText\Logs\`），含版本、
  pid、GPUI 找到的每个 GPU 适配器与选择结果。日志在 `gpui_kit::application()` 之前安装，
  因此平台连接阶段的错误也在里面。
- **失败对话框**。窗口开不了时按 `zenity` → `kdialog` → `xmessage` → `notify-send` 的顺序
  弹窗，写明失败原因、针对性的处理建议和日志路径；macOS 用 `osascript`。`SUBTEXT_NO_DIALOG`
  可关闭弹窗，适合脚本。
- **`subtext --diagnose`**。打印版本、系统、glibc、`DISPLAY` / `WAYLAND_DISPLAY` / 会话类型、
  资源目录与日志路径，然后照常启动；失败时错误留在终端而不再弹窗，便于
  `subtext --diagnose > report.txt 2>&1` 收集。README 的 Linux 排错一节点名了每种失败日志
  对应的处理方式（glibc、GPU、显示服务器、headless）。
- **Linux 包依赖声明**。`.deb` 的 `Depends` 增加 `libgl1`（Vulkan 不可用时的 OpenGL 退回路径
  需要 glvnd 的 GL 加载器），`Recommends` 增加 `zenity | kdialog | x11-utils`（失败对话框的
  提供方）与 `mesa-vulkan-drivers`（软件 Vulkan，硬件驱动不可用时的兜底；lavapipe 能否用
  取决于发行版的 Mesa 版本）。

## [0.6.1] — 2026-11-06

### 修复

- **麒麟 V10 上装好 `.deb`、点击图标没有任何反应**。Linux 包在 `ubuntu-22.04` 上构建，二进制
  因此要求 glibc 2.35；银河麒麟桌面操作系统 V10（x86_64）是 glibc 2.31，动态链接器在进入
  `main` 之前就退出，桌面启动器又不显示 stderr，于是看起来什么都没发生。构建改到 Ubuntu
  20.04 容器（glibc 2.31），与麒麟一致；CI 新增一步解析 ELF 的 `GLIBC_*` 符号并断言最高
  不超过 2.31，防止基础镜像再次把门槛抬高。
- **Linux 包依赖声明**。`.deb` 增加 `libgcc-s1` 与 `libegl1`（Vulkan 不可用时 GPUI 退回
  OpenGL），`.rpm` 增加 `Requires: glibc >= 2.31`。

### 新增

- **`subtext --version`**。桌面启动器不显示程序的输出，这个参数用来区分「二进制无法加载」
  与「窗口无法创建」；README 的 Linux 排错一节以它开头。
- **列编辑器（⌥⌘C）**。*Edit ▸ Select ▸ Column Editor…*，按 Notepad++ 的 *Column Editor*：
  在选区覆盖的每一行的同一显示列插入同一段文本，或一段数字序列（起始值、增量、十进制 /
  十六进制 / 八进制 / 二进制、可选前导零）。短行先用空格补到目标列，插入结果自然排成一列；
  列号按画出来的位置算（Tab 展开到停靠点、东亚宽字符记 2 列），CRLF 与 CR 换行原样保留。
  没选中文字时只作用于光标所在行。文本引擎是 `textops::insert_at_column`（纯函数，11 条单元
  测试），界面在 `column_editor_sheet.rs`，通道是 *Edit ▸ Select* 下的运行时菜单项。
  局限：入口是选区覆盖的行，不是矩形选区内部——gpui-base 0.8.1 不公开枚举多个选区，工具
  拿不到 ⌥ 拖拽画出的每一行插入点，因此列号由用户在面板里指定（默认取选区起点的显示列）。

## [0.5.1] — 2026-11-04

首个带完整三平台发布产物的版本。

### 新增

- **macOS 磁盘映像**。`tools/package-macos.sh` 现在同时产出 `.app`、`.zip` 与 UDZO `.dmg`
  （窗口内带 `/Applications` 符号链接），并接受 `--target` 以分别构建 Apple 芯片与 Intel
  两种架构。提供 `APPLE_SIGNING_IDENTITY` 时做 hardened-runtime 签名；再提供 `APPLE_ID` /
  `APPLE_TEAM_ID` / `APPLE_APP_PASSWORD` 时走 `notarytool` 公证并装订票据。未提供身份时仍是
  ad-hoc 签名，README 写明了 Gatekeeper 的操作。
- **Linux 系统包**。`tools/package-linux.sh` 除便携 tar.gz 外，产出 `.deb`、`.rpm` 与
  `.AppImage`；安装树包含 `/usr/bin/subtext`、`/usr/share/subtext/resources`、
  `subtext.desktop` 与 hicolor 256px 图标，装好后出现在应用菜单里。
- **Windows 便携包**。`tools/package-windows.ps1` 产出
  `SubText-<版本>-windows-x86_64.zip`，二进制旁边带完整的资源目录。
- **统一发布流程**。`.github/workflows/release.yml` 在 tag push 或手动触发时，于 macOS
  （arm64 / x86_64）、Windows、Linux 三个平台分别测试、构建、打包，汇总后生成
  `SHA256SUMS` 并上传到同一个 GitHub Release。手动触发不指定 tag 时用
  `tools/bump-version.sh` 只递增补丁号。
- **第三方许可清单**。`THIRD-PARTY-NOTICES.md` 由 `tools/generate-notices.py` 从
  `cargo metadata` 生成，随各平台发布包分发。

### 修复

- **检查更新在桌面端从未成功**。`gpui_kit::application()` 在桌面只装 `NullHttpClient`，
  每次请求都返回 `No HttpClient available`。启动时改为安装 `reqwest_client`；GitHub API
  的匿名配额用尽或返回 403 时回退到无配额的 `releases.atom`；弹窗改为说明「被限流」或
  「连不上 GitHub」，而不是传输层原文。
- **Linux 系统安装找不到资源**。`Resources::discover` 增加
  `<exe>/../share/subtext/resources`，`/usr/bin/subtext` 与 AppImage 里的二进制都能找到
  同一份语法与主题。
- **LaTeX 大纲与高亮**。接入 `codebook-tree-sitter-latex`，大纲改回 `outline.scm` 查询，
  不再依赖手写的线性扫描。
- **Shell Script 的高亮查询**。查询目录按语法名映射到 `queries/Bash/`，与 CotEditor 的
  `TreeSitterSyntax(name:)` 一致。
- **Windows / Linux 上的 workspace 测试编译失败**。`subtext-app` 把 macOS 专属的
  `cocoa` 放进了通用 `dev-dependencies`，`cargo test --workspace` 在非 Apple 平台上会先
  编译 `core-foundation` 并报 `std::os::unix` 缺失。改为 `cfg(target_os = "macos")` 下的
  开发依赖；macOS Intel 的发布构建同时改为给 `rust-toolchain.toml` 钉住的工具链安装目标。
- **Windows / Linux 的快捷键冲突**。Command 在非 macOS 上映射为 Ctrl 后，Cocoa 的
  Control 仍是 Ctrl，⌃⌘F 折叠成 Ctrl+F 并抢在 Find 前面，另有 4 组同类冲突（含
  Ctrl+S 的 Save / Show Sidebar）。生成器改为按修饰键**组合**取键位而不是逐个改名
  （⌃⌘F → Ctrl+Alt+F，⌥⌘ → Ctrl+Alt+Shift，⌃ → Alt），并新增一条按宿主平台解析
  全部快捷键、断言两两不重复的测试——正是它抓出了 ⌥⌘H 与 ⌃⌘H 的同键。
- **只在 macOS 成立的测试**。脚本路径比较改为 `Path::join`；更新检查的 fixture 用
  `platform_asset_suffix()` 取名；两条断言 ⌘ 拼写的 Snippets 测试标注为 macOS 专用。

### 验证

- macOS 产物在本机构建，检查了 `Info.plist`、架构与包内资源；另用隔离的 `HOME` 从
  `dist/SubText.app` 启动并打开一份中文 Markdown，确认资源加载、语法识别、UTF-8 状态栏
  与中文渲染。`tools/check.sh` 全绿。
- Linux 的 `.deb` / `.rpm` / `.AppImage` / tar.gz 在 Ubuntu 22.04 容器里用同一套安装树
  产出并检查了元数据与文件清单（占位二进制，不证明真实二进制的运行）。
- Linux 与 Windows 的正式构建、测试与打包由 CI runner 完成，本机没有对应系统与工具链。
  workflow 先跑 `cargo test --workspace` 再打包；这不等于在真机上安装并运行过，README 的
  平台状态表按这个事实写。

---

## [0.5.0] — 2026-11-04

### 新增

- **软件更新检查**。*SubText ▸ 检查更新…* 位于 *关于* 之后，正是 Sparkle 在 CotEditor 启动时
  插入该菜单项的位置。它读本项目的 GitHub Releases，按版本号比较；启动时另有一次自动检查，遵守
  *General* 面板的“自动检查更新”与“有预发布版本时更新”两个开关，并把上次检查的时间写进设置——
  与 Sparkle 的 24 小时间隔同义。手动检查不受间隔与自动开关限制，失败时弹窗说明原因；自动检查
  失败只记日志，不打断启动。发现新版本时对话框给出版本号，*Download* 打开本平台压缩包的下载地址；
  本应用未签名，不静默替换正在运行的 bundle（`update.rs` 开头写了这条边界）。
- **列编辑**。⌥ 拖拽画出矩形选区，随后键入的内容落在块内每一行的同一列；*Edit ▸ Select Column
  Up/Down* 的多光标扩展照旧。UI 测试 `option_dragging_selects_a_block_and_typing_fills_it` 用真实
  鼠标事件覆盖拖拽与输入。
- **列选择按显示列对齐**。*Select Column Up/Down* 以前按字符数取列：中文与英文混排时，从
  “名称 状态”里取的列落到 “Alpha ready” 上会偏两个字符。现在列号按编辑器画出来的宽度计算——制表符
  展开到 Tab 停靠点、东亚宽字符记两列、组合字符记零列——两行文字看起来在第几列，插入点就落在第几列。
  UI 测试 `select_column_lines_up_wide_characters_with_what_is_painted` 覆盖中英混排。

### 修复

- **行距不再过窄**。CotEditor 的 `lineHeightMultiple` 乘的是字体自身的行高（ascent + descent），
  而 GPUI 的 `DefiniteLength::Fraction` 乘的是字号：13pt × 1.3 得 16.9pt，上游是 19.5–20.8pt，
  同一设置在本应用里明显更挤。现在先向文本系统取字体的自然行高再乘倍率，按像素交给编辑器。
- **关于窗口不再显示上游站点**。左栏的 `coteditor.com` 换成本项目的仓库地址
  `github.com/jincaiw/subtext`；右栏的描述改成介绍 SubText 自身（语法定义、主题、键盘操作与
  GPUI Kit），不再出现 CotEditor 字样。

### 验证

- 单元测试与 UI 集成测试全部通过，clippy 零自有警告；新增
  `option_dragging_selects_a_block_and_typing_fills_it`、
  `select_column_lines_up_wide_characters_with_what_is_painted`、
  `the_line_height_is_the_fonts_own_height_times_the_multiple`、
  `a_manual_update_check_reports_a_failed_request_but_the_launch_check_does_not`、
  `update` 模块的六条纯函数测试（版本比较、平台压缩包选择、24 小时间隔、GitHub 返回体的解析）
  与 `display_column` / `offset_for_display_column` 的两条往返测试。

---

## [0.4.1] — 2026-11-04

0.4.0 发布后发现的三个缺陷的修复版。

### 修复

- **回退键、回车键与方向键重新可用**。重建菜单时调用的 `clear_key_bindings()` 会清空整个
  键盘表，包括框架在启动时注册的编辑器按键（Backspace、Enter、方向键、Tab、按词删除）。
  打开、关闭或切换文档都会重建菜单，所以第一次重建之后，文档只能输入普通字符——它们走输入
  法，不经过键盘表。现在清空前先快照带上下文的框架绑定，清空后再放回；菜单、片段与脚本的
  绑定照旧重建。
- **关于窗口不再裁切文字**。右栏的自动最小宽度被资源绝对路径撑到窗口之外，描述与路径都被
  右缘切掉。右栏改为 `min_w_0`，文字占满内容宽度并正常换行；同时删掉只对开发有用的
  “资源: …” 行——正式版里它显示的也是与读者无关的安装路径——换成 Apache License 2.0 说明。
- **触控板双指缩放生效**。编辑器面板接上 `on_pinch`，按上游 `magnify(with:)` 的相对倍率调整
  当前文档的字号（0.25–4.0），并在状态栏报告实际字号。

### 验证

- 792 项单元测试、43 个 UI 集成测试通过；新增
  `backspace_enter_and_arrows_edit_the_document`，用真实按键覆盖退格、方向键与回车。
- 关于窗口以窗口截图复核；`tools/check.sh --full`（fmt、clippy、Linux/Windows 交叉检查）通过。

---

## [0.4.0] — 2026-11-03

这一版把设置窗口、工具栏和长下拉菜单按上游重画了一遍：面板顺序、控件几何、禁用态与文案都
对 CotEditor 的视图逐个核过。没做的能力不再藏起来，直接写在它该出现的位置。

### 新增

- **自定义工具栏改用窗口内的浮动面板**。AppKit 的 palette 浮在真实工具栏之上：项可以从
  格子拖进工具栏、拖回格子、在工具栏里排序。`Dialog` 会遮住整窗，底下什么都接不住，所以
  面板改由 workspace 画在标题栏下方，只关闭它周围的遮挡。格子仍是 4 列 × 125 pt，面板
  616 pt 宽，尺寸与间距按 2× 截图标定；点击格子也能加入或移除，留给不能拖拽的手。
- **Appearance 面板按上游重排**。标准字体与等宽字体各有样本、字号步进器、*Select…*
  字体族列表和 *Antialias* / *Ligatures* 开关；其下依次是行高、外观（System / Light /
  Dark）、状态栏（Tinted / Opaque）、编辑器不透明度（0.2–1.0，滑块加百分比输入）与主题。
  默认值逐条对齐 `DefaultSettings.swift`（行高 1.3、标准字体连字开、等宽字体连字关），
  老配置里的 `font_family` / `font_size` 自动迁移。不透明度画在「纸」上而不是窗口上：
  chrome 保持不透明，只有底板与正文一起变淡。
- **Mode 面板补上 Indentation 分组**。*Use custom settings* 打开后给出 *Prefer using*
  （Spaces / Tabs）与 *Indent width*（1–99）；它是 Edit 面板默认值的覆盖，二者只有一份
  生效口径。Format 菜单的 *Tab Width* / *Expand Tabs* 写的是「当前生效」的那一份。
- **设置窗口自绘 88 pt 顶栏**。32 pt 标题行加 56 pt 九格工具栏（图标在上、名字在下），
  窗口按所开面板量高；标题仍写进系统窗口标题，Mission Control 与辅助技术读到的随面板变化。
- **General 与 Integration 面板按上游 `Grid` 重排**。复选框与缩进说明恢复从属关系，
  标签跨列处与上方控件左缘对齐；自动保存与命令行的说明改成描述 SubText 的实际行为。
- **文档窗口记住上次的内容尺寸**。退出再进不再回到平台默认大小；位置仍交给平台的窗口
  级联，避免翻转坐标系把窗口越开越靠下。Window 面板的 *Width* / *Height* 逐维覆盖，
  只有大于 0 的值生效。
- **工具栏的检查器跟踪分隔条**。槽位与 4 × 36 pt 描边框不随检查器开关变化，颜色按参考
  窗口的像素标定；它不可移除，也不出现在自定义面板里。
- **长下拉菜单可以滚动**。语法、编码、字体族与片段语法列表在超过屏幕时出现竖向滚动条，
  不再把后半截静默截掉。

### 修复

- **注释命令跟着选区变灰，*Toggle Comment* 还跟着变标题**。选区整块已注释时标题为
  *Uncomment*，否则为 *Comment Out*；标题只看能否整块取消注释，与上游一样不看可编辑性，
  置灰则由可注释性决定。快捷键在标题移动后仍按动作解析，不会因此丢失。
- **中文界面共用同一套 12 rem 标签列，把控件推得太靠右**。标签列改为按语言定宽：
  英文 12 rem、中文 9.5 rem；Mode 与 Appearance 面板继续用各自的更窄定值。
- **Window 面板的五个不可见字符开关不再被父开关禁用**。上游只让它们决定父开关打开后
  显示哪些字符，父开关关着也可以先选。
- **Integration 的 Port 行禁用时，数值与标签一起变灰**，不再出现「两个灰按钮夹一个黑数字」。
- **工具栏悬停提示与菜单同名**：*Show Sidebar* / *Hide Sidebar* / *Show Inspector* /
  *Hide Inspector*，中文表里也有对应条目。
- **步进器的值格收窄到 2.5 rem**，三位数不再把行顶到面板右缘。

### 平台

- macOS（`aarch64-apple-darwin`）为验证平台：发布包已实际启动并截图核对。
- Linux 与 Windows 仍未实际运行验证；`subtext-core` 的交叉类型检查照旧在 CI 中执行。
  这两个平台若有发布产物，见 release 资产说明。

---

## [0.3.60] — 2026-11-01

### 新增

- **界面支持中英文，默认中文**。新增 `localization` 模块与
  `resources/strings/zh-Hans.tsv` 翻译表（860 条）：英文原文是键，表里给出简体中文，
  调用点是 `t("Save")`，因此加一门语言不需要改任何调用点。文案取自 CotEditor 自己的
  `Main.strings` 与 `Localizables/` 下的 56 个 String Catalog，只把 "CotEditor" 换成
  "SubText"，其余措辞未动。默认简体中文——本应用的用户先读中文，一个不打招呼就开成英文的
  编辑器比需要手动切走的更糟。*设置 ▸ 通用 ▸ 语言* 可以即时切换，选择随设置持久化，
  重启后第一帧就是选定的语言。
- **菜单树在构建完成之后才翻译**。`menus` 按英文字面量查找运行时子菜单（*Line Endings*、
  *Text Encoding*、*Syntax*…），`keymap` 也按英文菜单路径索引快捷键，边建边翻会把两者
  一起打断。于是 `menu::app_menus` 与 `menus::build` 全程保持英文，`localize_menus` 在
  树建好、交给平台之前跑一次。`Menu`/`MenuItem` 不实现 `Clone`，这一趟是消费后重建——这
  正是它能覆盖全树的原因：漏掉一个 `MenuItem` 分支会编译失败，而不是悄悄留下英文。
- **统一标题栏**。上游文档窗口用 `NSWindowStyleMaskFullSizeContentView`，工具栏画在
  标题栏那一行里，红绿灯在左、文件名居中。现在 `TitleBar::window_options()` 给出同样的
  窗口样式（透明标题、控件内缩 9 点），工具栏作为 `TitleBar` 的子节点而不是它下面的一行；
  文件名是标签而非输入框，改名仍归 *文件 ▸ 重命名*。拖动与双击交给 `TitleBar` 自己，
  不再让 AppKit 同时把这一行当成移动区域（那会给行内每次点击加上双击判定延迟）。

### 修复

- **导航栏的关闭分屏按钮不再置灰**。上游没有分屏可关时把 ✕ 淡到全透明
  （`.opacity(canClose ? 1 : 0)`）并留在原位，所以旁边的大纲导航器不会随分屏开关左右跳动；
  这里照做，`.disabled(!canClose)` 仍然保留，它是把按钮移出命中测试和 Tab 顺序的那一环。
- **大纲导航箭头恒为上下**。上游的箭头跟着 `textView.layoutOrientation`（**文字**竖排）
  翻转，而不是跟着分屏方向；GPUI 的文本引擎不能竖排（*显示 ▸ 文字方向* 已明确提示这一点），
  那条分支不可达，因此箭头不再随分屏方向左右翻转。分隔线高度也从 `0.75rem` 改成 `1rem`，
  对齐 24pt 栏里 `Divider().padding(.vertical, 4)` 的 16pt。
- **底部状态栏铺满整个窗口**。面板根节点是行 flex，它的子节点没有 `w_full` 时会收缩到内部
  最宽的东西——状态栏那串计数与选择器——于是状态栏、导航栏和当前行高亮都在那里停住，
  到不了检查器的边缘。
- **菜单栏不再显示 CotEditor 的名字**。生成器在写出标题和命令路径时统一把上游名字换成
  SubText：应用程序菜单，About / Donate / Hide / Quit，帮助菜单，以及 Quick Actions
  面板搜索的命令路径都改过来了。`resources/menu.json` 仍保留上游原文，作为可核对的来源；
  翻译只发生在生成阶段。
- **菜单命令不再「点了没反应」**。`bridge::run` 在窗口已经处于 GPUI 更新栈上时再次更新
  窗口会返回 `window not found`，而错误被忽略，于是每条菜单命令都被静默丢掉；现在把执行
  延迟到当前更新结束之后，命令才落到 workspace。编辑类命令（Undo / Redo / Cut / Copy /
  Paste / Select All）也改为把文本引擎自己的 action 沿焦点路径重新派发，与按快捷键走同一
  段代码，因此在查找框、设置文本框里同样有效。
- **系统命令真正接线**：Hide、Hide Others、Show All、Arrange in Front 和 Show Character
  Viewer 不再只弹一句“由系统处理”，而是调用对应的 GPUI/AppKit 操作。

### 测试

- 新增 5 个端到端菜单测试，覆盖大写转换、行排序、反转行、删除重复行、清理行尾空白，全部
  经过菜单 action → bridge → dispatch 的真实路径并读回文档内容。
- 新增品牌回归测试：直接从实际构建出的菜单栏、`COMMANDS` 路径和快捷键标签里查找上游名字。
- `menu_contract` 新增“只弹提示”的命令清单：新增一个只报“未实现”的菜单项会让测试失败，
  必须显式登记并说明原因，避免再次出现点了没反应的条目。
- 新增 `localization` 的 5 个测试：翻译表可解析且条目齐全、每门语言都有自称、活动语言
  往返、菜单翻译覆盖整棵树（含 Services），以及英文下菜单树逐项不变。
- UI 测试新增菜单编辑命令的端到端用例（撤销、全选后复制、剪切、粘贴、粘贴为纯文本），
  与原有的文本变换用例一并走菜单 action → bridge → dispatch 的真实路径。

---

## [0.3.59] — 2026-10-31

### 新增

- **新建窗口（⇧⌘N）真的开一个窗口了**。上游每个文档一个 `NSWindow`，`newDocument:` 与
  `newDocumentAsWindow:` 都会新建窗口（后者只是先把 `tabbingPreference` 设成 manual）；
  SubText 之前只回一句「文档以标签页打开」。现在 *File ▸ New* 与 *File ▸ New Window* 都打开
  一个独立窗口，`open_new_window` 把语法表、主题和当前设置一并带过去；*File ▸ New Tab*（⌘T）
  仍然只在当前窗口加标签。
- **多窗口时命令和菜单跟随前台窗口**。`bridge` 记下最近被激活的文档窗口：全局命令优先在该
  窗口的 workspace 里执行（设置 / Quick Actions 等浮动窗口拿走键盘时也不会投错文档），
  应用程序菜单栏只由前台文档窗口安装，切回另一个窗口时它会清掉缓存并重装自己的菜单状态。
  关掉窗口里的最后一个标签时，若还有别的文档窗口就关掉这个窗口（上游的行为）；作为最后一个
  窗口则保留一个空白文档。
- **列选择是真多光标**（⌃⇧↑ / ⌃⇧↓）。`select_column` 用 `EditorState::add_selection` 在上一行 /
  下一行的同一列加插入点，连按会继续向外长；键入落在每一行。上游按软换行后的视觉行取列，
  GPUI 没有公开的视觉行接口，这里按逻辑行 + 字符列（未折行时一致）。
- **LaTeX 有大纲了**。上游的 tree-sitter 语法在 crates.io 上缺外部扫描器，链接失败；按
  `outline.scm` 的语义实现了线性扫描：`\part`…`\subparagraph` 七级标题、`\title` 与
  `\caption`（排除 `subfigure` / `subtable`），标题取花括号内部并折叠空白，注释与可选参数
  都处理。
- **捐赠窗口**（*SubText ▸ Donate…*）是一个 560×380 的独立面板：咖啡图标、说明文字，以及
  *Open CotEditor in App Store* / *Open GitHub Sponsors* 两个链接。SubText 没有自己的捐赠
  账户，文案与链接都如实指向上游项目。

### 修复

- **`subtext file.txt` 只剩一个标签页**。此前 `Workspace::new` 先建一个空文档，命令行文件
  再追加，于是「Untitled」和文件并排；上游用 `transientDocument` 在打开真实文件时丢掉那个
  空文档。现在 `Workspace::new_with_paths` 在启动时直接打开文件，根本不建临时文档；
  路径读不出来时（文件不存在 / 无权限）退回一个未命名文档，而不是留一个空窗口。

### 平台受限（菜单保留 + 说明）

- **打印 / 页面设置**：上游用 AppKit 的 `NSPrintOperation`；GPUI 不暴露打印面板与页面布局。
- **书写方向 LTR / RTL**：GPUI 没有段落基准方向（只有字符级 bidi shaping）。
- **布局方向 水平 / 垂直**：GPUI 只做横向排版。

### 工程

- 新增 UI 测试 `new_window_opens_a_second_document_window`（窗口数 +1，新窗口能画帧）、
  `command_line_paths_do_not_leave_a_starter_tab`（`document_count() == 1`，含坏路径回退）与
  `select_column_down_adds_a_caret_on_each_line`（一次键入落在三行）。UI 测试 23 → 26。
- 新增 4 条列选择单元测试与 5 条 LaTeX 大纲单元测试。
- 窗口关闭观察器随 `Workspaces` 注册一次，前台记录不会指向已关闭的窗口。
- 面板冒烟 23 → 24 步（第 23 步打开捐赠窗口）。
- **759** 项测试全绿、26 项 UI 测试全绿、clippy 零自有警告、`cargo fmt --check` 零差异。
- 实机截图确认 `subtext a.md` 的标签栏只有一项，标题为 `a.md`；捐赠面板排版见
  `/tmp/subtext-donation.png`。

## [0.3.58] — 2026-10-31

### 修复

- **工具栏的默认项终于和 CotEditor 一样了**。此前画的是 新建 / 打开 / 存储 / 标题 / 侧栏 /
  检查器，而上游 `toolbarDefaultItemIdentifiers(_:)` 对文本文档给的是
  **Syntax 弹出按钮 · 弹性空隙 · Inspector 开关** —— 没有文件命令，也没有标题（标题在窗口标题栏）。
  默认项按上游重排，旧的一行删掉。

### 新增

- **工具栏可自定义**（*View ▸ Customize Toolbar…*）。调色板左边是当前项，可拖动改序、− 移除；
  右边是可用项，点击加入；底部 *Default Set* 恢复默认，*Done* 关闭。允许项与上游
  `toolbarAllowedItemIdentifiers(_:)` 同序（Syntax、Text Size、Writing Direction、Indent、
  Comment、Tab Style、Wrap Lines、Invisibles、Indent Guides、Keep on Top、Editable、
  Spell Check、Emoji & Symbols、Fonts、Find、Print、Share、Space、Flexible Space），
  `flexibleSpace` 与 `toggleInspector` 和 AppKit 一样不可移除。每次编辑立即写回设置。
- 工具栏配置存成上游的标识符字符串（`syntaxStyle` / `textSize` / `flexibleSpace` …），
  因此可以和 CotEditor 的项逐条对照；未知标识符被容忍并丢弃，不会让整份设置回退到默认值。
- 状态项按下时显示选中态；书写方向、布局方向、系统面板等尚不可用的项照列，按下时仍在状态栏说明。

### 工程

- 新增 `crates/subtext-app/src/toolbar.rs`：允许项 / 默认项 / 不可移除项、序列化、调色板，
  以及 11 条单元测试。
- 新增 UI 测试 `dragging_a_row_reorders_the_toolbar`：用真实指针把第一行拖到第三行，
  按行自身的 bounds 断言顺序变化。UI 测试 22 → 23。
- 面板冒烟 22 → 23 步（第 22 步打开自定义工具栏对话框）；`tools/peek-panel.sh` 的步骤表补上
  Quick Actions 与 Customize Toolbar。
- **750** 项测试全绿、23 项 UI 测试全绿、clippy 零自有警告、`cargo fmt --check` 零差异。

### 已知限制

- 调色板的**加入 / 移除手势**与上游不同：AppKit 是跨列表拖拽，GPUI 没有跨列表落点，改为
  「点击加入 / − 移除」，拖动只负责改序。见 `docs/PLAN.md` §22.52。

## [0.3.57] — 2026-10-31

### 工程

- **修掉一条偶发的 UI 测试竞态**（`the_ui_harness_writes_settings_into_a_temporary_directory`）。
  这个测试套件的 config root 是进程级的，22 个测试共享同一份 `Settings.json`：本测试保存之后、
  读回之前，另一个并行测试自己的保存可能落进来，断言「文件里是我写的值」就会偶发失败。
  现在读文件移进保存后的同一个同步步骤，断言改成确定性的「保存的确实是临时目录里的设置文件」
  —— 文件路径那条断言（不碰开发者的真实设置）原样保留，那是这条测试的本意。
  连续三轮并行全绿确认。产品代码零改动。

## [0.3.56] — 2026-10-30

### 修复

- **SQL 的大纲与高亮接线了**。发布的 `tree-sitter-sequel` 0.3.11 缺 PostgreSQL 专属的节点
  （15 个关键字与存储过程两项），照 Kotlin 的做法把引用它们的查询模式修剪掉：其余的节点全部
  工作，SQL 从「大纲与高亮都空」变成可用。上游语法追上那天把删掉的两段加回来，门禁测试会提醒。

## [0.3.55] — 2026-10-30

### 修复

- **Kotlin 的高亮接线了**。门禁测试给出真实报错：`Invalid node type "null"` at 133:2 —— 查询写
  的匿名节点 `"null"`，在 `tree-sitter-kotlin-sg` 里是命名节点 `null_literal`。缺口表原来的诊断
  （`type_identifier`、`break` 被改名）是错的，查过 `node-types.json`，两个都还在。改一处节点名、
  门禁计数 19 → 20，Kotlin 高亮回到与上游一致的着色。

## [0.3.54] — 2026-10-30

### 修复

- **大纲抽取挪到后台线程**。此前导航栏每次重绘、门控检查每次比较都要在主线程跑一遍
  `outline::entries` —— 1 MB 的 Markdown 是 **112 ms**（release，实测）。现在缓存在文档上、解析在
  `background_executor` 上：编辑触发一次后台解析，结果回来时比对代数，文档已改过就丢弃重算。
  在飞的那几帧导航栏与菜单门控读空大纲 —— 一帧没有条目，好过一帧 112 ms。
  0.3.53 为「帧内解析」打的 128 KiB 阈值随之删除：解析不在帧内，就不需要阈值。

## [0.3.53] — 2026-10-30

### 修复

- **导航栏不再在帧内解析大文件的大纲**。冷缓存意味着 deferred 的门控检查还没跑；此前这一帧会
  就地跑一遍 `outline::entries` —— 1 MB 的 Markdown 是 **112 ms**（release，实测），等于把卡顿
  做成可见的掉帧。现在 128 KiB 以上直接不带大纲画这一帧，让门控检查把缓存填上；128 KiB 以下
  照旧同步抽取，一毫秒的解析比「导航栏闪一下空白」划算。逐编辑的那 112 ms 仍在（后台解析是
  下一步），这一条只封住**每帧**的代价。

## [0.3.52] — 2026-10-30

### 工程

- **把 Foundation 替换字符的探针搬进 `tools/`**（`swift tools/probe-foundation-lossy.swift`）。
  §22.49 的结论是跑它得出的，但当时它只是一次性的 `/tmp/probe.swift` —— 下次有人怀疑这条规则
  还得重写一遍。工具带着结论一起存，重跑一次就有答案。产品代码零改动。

## [0.3.51] — 2026-10-30

### 修复

- **警告检查器 *Converted* 列显示 `?`，与 CotEditor 一致**。此前编码写不出的字符在这一列显示
  `�`（U+FFFD）—— 那是 `encoding_rs` 标位置用的解码器记号，不是 Foundation 的替换物。用 Swift
  探针问过 Foundation 本人：`String.data(using:allowLossyConversion:)` 对 Shift-JIS、EUC-JP、
  Latin-1、CP1252 一律写 U+003F，没有第二种答案（缺口表原来记的「`?` / `＼`」是记错了）。

## [0.3.50] — 2026-10-30

### 修复

- **警告检查器的表格改成压缩列宽**，与上游的 SwiftUI `Table` 一致。此前三列塞不进窄检查器时面板
  向右滚动（代码里还写着「一个 Converted 半截够不着的警告，不算警告」——话对，解法不对：上游
  根本不用滚）。根因是组件库的 `TableHead` / `TableCell` 各带一个 `MIN_CELL_WIDTH` 地板，而它
  在 `refine_style` 之前上，所以单元格自己的 `min_w(px(0.))` 能把它按回去；配合内层
  `.min_w_0().truncate()`，列按 `flex_basis` 分宽度、长文本带省略号，外层不再横向滚动。

## [0.3.49] — 2026-10-30

### 修复

- **编码列表改成拖拽排序**，与上游的 `List(selection:)` 一致：拖动行改顺序（拖选中行带走整个
  选区），⌫ 删除选中项，说明文字回到 *Drag encodings to change the order:*。此前是一对上下箭头
  —— 能力相同、手势不同，缺口表从 §8.11 起记着这条。行换成组件库的 `ListItem`：GPUI 的拖拽挂在
  元素自身的 interactivity 上，`Button` 没有 `on_drag`，外面套一层 `div` 也收不到按下的命中。
  拖动时跟随指针的是 `DragPreview`，指针下的那一行用 `drag_over` 染色。

### 工程

- `EncodingList::insert_at`：拖拽的落点是一个下标，而 `insert_after` 只服务 Add 按钮。
- 落点算术抽成 `landing_index()`（Foundation `move(fromOffsets:toOffset:)` 的纯函数形式），
  向下 / 向上 / 成块 / 原地 / 分隔符 / 末尾六条测试覆盖。
- 拖拽手势本身有 UI 测试了（`dragging_a_row_reorders_the_encoding_list`）：把 sheet 直接挂进
  测试窗口，按下第一行、拖到第三行、松手，断言第一行的 y 变大。为此给 dev-dependencies 加了一行
  `subtext-core`，让集成测试能构造 `EncodingList`。UI 测试 21 → 22。

## [0.3.48] — 2026-10-30

### 修复

- **大纲导航的两项菜单跟着光标置灰**。上游的 *Select Previous / Next Outline Item* 由
  `canSelectPreviousItem` / `canSelectNextItem` 决定能不能用 —— 光标在第一个标题里时后退是灰的、
  前进是活的，一个「大纲空不空」的布尔值说不出这件事。此前两项恒可用，靠状态栏说一句
  *No previous outline item*。现在生成器把条件烘进条目
  （`!state.can_previous_outline` / `!state.can_next_outline`），工作区在光标变化时比较三个布尔值、
  必要时才重建菜单栏。
  连带一处行为变化：置灰的命令不出现在 Quick Actions（⌘K）里 —— 与 *Straighten Quotes*
  在空选区时被剔掉是同一条规则，不是新规矩。

### 工程

- **大纲有了按编辑失效的缓存**。`outline::entries` 跑一份 918 KiB 的 Markdown 要 **112 ms**
  （release，实测；每 100 字节一个标题的病态文档 182 ms），而导航栏每次重绘都在重算它 ——
  每敲一个字付一次。现在抽一次存在文档上，只在编辑与换语法时失效；`nav_outline` 读缓存，
  缓存冷时照旧抽取但不写回（`render` 不该改状态）。
- 新增 `MenuGates::for_editor`（纯函数：光标 + 大纲 → 三个门控）与两条契约测试；
  `MenuGates` 的三个布尔值收成一个字段，一起读写、一起比较。
- 缺口表：删掉「大纲导航两项不能按状态置灰」「大纲导航找不到条目时不置灰」，新增「大纲抽取在
  主线程上」—— 这一轮把「每帧一次」降到「每次编辑一次」，线程模型没有动（**24 → 23**）。

## [0.3.47] — 2026-10-30

### 工程

- **补上 §22.45 的记录，并补做两项升级后的验证**。上一轮（0.3.46）把框架升了、门禁全过了，
  但漏了 `PLAN.md` 里每个阶段都有的那一节，也漏了面板冒烟。这一轮：
  - `docs/PLAN.md` 新增 §22.45：三轮实测的表格、`secondary` 那条「编译期静默、启动即死」、
    生成器为什么用宏而不是内联 `if cfg!`，以及一条自证伪（第一版评估说 `test-support` 不可用，
    实际是本地 crates.io 索引过期）。
  - `SUBTEXT_PANEL_SWEEP=1` 面板冒烟 **22/22、退出码 0**、stderr 无 `FAILED` 无 panic ——
    0.8.1 的破坏性变更没有一处落在这些界面上。
  - release bundle 打开后检查器四段渲染正常（只证明没画坏，不证明手感）。
- 产品代码零改动。

## [0.3.46] — 2026-10-30

### 工程

- **UI 框架升到 gpui-kit 0.8.1**（底层 gpui-pre 0.3.9 → 0.3.10）。收益都落在编辑器本体上：
  tab 现在按 tab stop 测量、折行与绘制（#3622），横向滚动范围跟着排好的文本宽度走；
  单行视口的光标裁切、reflow 之后的光标可见性、垂直滚动 clamp 一并修掉（#3583 等）；
  编辑器可以自己画滚动条（#3644）；获得焦点的控件会请外层容器把它滚进视野（#3625）。
  逐条评估与三轮实测见 `docs/UPGRADE-GPUI-0.8.md`。
- **工具链钉到 1.99.1**（新增 `rust-toolchain.toml`）。gpui-pre 0.3.10 用了
  `Option::map_or_default`，1.96 上还是 unstable —— 不钉版本的话，「能不能编译」
  取决于跑 CI 那天 stable 是哪一版，而这件事不该由日期决定。
- **键位不再写 `secondary`**。0.3.10 的 `Keystroke::parse` 拒绝在没有操作系统时解析
  `secondary`，而 `KeyBinding::new` 把这次拒绝变成 `.unwrap()` 的 panic：编译期一声不响，
  启动即死。生成器改成 `secondary!` 宏，在编译期拼出 `cmd-`（macOS）或 `ctrl-`（其余），
  表里的写法仍然和 storyboard 一样。设置文件与脚本文件里的键位没有字面量可用，改走
  `KeyBinding::load(…, cx)`，`snippets::bindings` / `scripts::bindings` 因此各多收一个 `App`。
- `snippets::offered` 从 `bindings` 里拆出来：过滤规则是值得测的那一半，而它不需要 `App`；
  `bound` 测试改为直接断言 `offered` 的答案，不再借一个 `KeyBinding` 兜一圈。
- 两条行为变更需要真机确认（`cargo test` 覆盖不到）：0.8.0 起 macOS 的滚动默认 bounce
  （NSScrollView 手感）；嵌套滚动不再串联，最内层吃掉整个手势，到末端也不外溢。
  不接受的容器可以加 `.scroll_bounce(false)`。

## [0.3.45] — 2026-10-30

### 修复

- **跑 UI 测试不再改写用户的 `Settings.json`**。测试打开的是真 workspace，而打开文档、拖动分隔线、
  开合查找结果都会 `settings.save()` —— 一次 `cargo test` 就把开发者的设置覆盖成测试值，最近文档还会
  被 `/tmp/subtext-ui-tests-*` 挤满。现在 `config_directory()` 在 `ui-tests` 特性下可以被覆盖，
  测试 harness 把它钉到每次运行唯一的临时目录；其他构建里这段代码被 `#[cfg]` 编译掉，运行时行为不变。

### 工程

- 新增守卫测试 `the_ui_harness_writes_settings_into_a_temporary_directory`：断言 `Settings::path()`
  位于临时目录，并写一次确认落点。删掉覆盖那一句，它立刻红在真实路径上。UI 测试 20 → 21 条。
- 顺带删掉拖拽测试里「读完写回」的补丁：隔离之后它是多余的，而且它和污染的来源是同一个动作。

## [0.3.44] — 2026-10-30

### 工程

- **分栏拖拽的手势测到了**（`dragging_the_inspector_divider_resizes_the_pane`）：在分隔线的位置按下、
  向左拖 60 点，断言检查器内容左移 40..80 点、设置里的 `inspector_width` 变大。
- 缺口表删掉「拖动分栏的手势没测过」（**25 → 24**）。§22.28 / §22.29 里那两条结论都是错的：
  按坐标的拖拽一直有（`TestWindowExt::drag`），手柄也一直有 id（`("resizable-handle", ix)`）；
  真正的问题只是坐标——手柄在**面板左边缘**，而 `inspector-path` 前面还有一整列标签（68px）。
- 记一条测试卫生：`Settings::load()` 读真实设置文件，拖拽会写回。测试改为以读到的宽度为准、结束时
  恢复原值，否则每跑一次就把检查器撑宽一点。

## [0.3.43] — 2026-10-30

### 工程

- **结果表的行点击终于有测试了**（`clicking_a_result_row_selects_that_match`）：点第二行、断言选中的
  正是第二个匹配。它同时是 §22.41 那条修复的**红/绿对照** —— 临时删掉 `reconcile_panel_height`，
  测试立刻红在 `190px vs 390px`。
- 补齐了两件让测试可行的事：单元格加 `.test_support()`（自绘的行默认不进 observation 的注册表，
  无 `test-support` 特性时原样返回、零成本）；测试里 `resize` 之后调 `Window::bounds_changed(cx)` ——
  布局读的是 `viewport_size`，只有它会把平台尺寸搬进去。
- 更正 §22.41 结尾的两句「没验到」：不是 harness 不重排，也不是点不到按钮，而是上面两件没做。

## [0.3.42] — 2026-10-30

### 修复

- **点 *Find All* 之后面板会长高了**。此前结果区展开、窗口却停在折叠高度：`resize_find_panel` 用
  `find_window.update(...)` 去改尺寸，而 *Find All* 的点击处理器就跑在那个窗口自己的 update 里 ——
  窗口在更新期间不能再被进入，`update_window_id` 返回 `window not found`，外层 `.ok()` 把它吞掉，
  于是结果区拿到 0 高度、表格一行都画不出来。现在高度由面板自己在**开/关结果区的两个处理器**里应用
  （`FindPanel::reconcile_panel_height`），公式只留在 `Workspace::find_panel_height` 一处。

### 工程

- 结果表的单元格补了 id（`find-result-<row>-line` / `-text`），为将来的行点击测试铺路。
- **记录一条未验证**：harness 在「窗口更新期间发出的 resize」之后不重排（窗口已 390，`table` 仍 0px），
  沙箱也无法点按钮（合成点击后 `find_results()` 仍是 `(0, false)`）。所以行点击测试仍未写成，
  真机确认留给下一轮。§22.40 的「行没有 id」只对了一半。

## [0.3.41] — 2026-10-30

### 工程

- **查找的两条按钮路径补上断言**：`find_all_lists_every_match`（两处匹配 → 结果表两行）、
  `replace_all_rewrites_every_match`（`alpha`→`X` 两处都替换）。两条都通过 —— 功能本来就对，缺的是守护。
  18 条 UI 测试。
- 记一条未覆盖：结果表的**行点击**（跳到匹配）没有可寻址的 `ElementId`，`window.click` 点不到，
  与 §22.28 的分隔线同类。要闭它得先给行加 id。

## [0.3.40] — 2026-10-30

### 工程

- **`closing_a_sheet_gives_the_keyboard_back_to_the_editor`**：打开包围面板 → Esc 关闭 → 不点任何东西
  直接打字，字落在文档里。验的是设计指南那条「浮层关闭后焦点回到触发器」，结果本来就对（16 条 UI 测试）。
- **记下第二条测试边界**：即使装上 `bridge::install` + `register`，`window.dispatch_action` 也到不了
  应用级的 `on_action` —— `NewDocument` 派发后文档数都没变。所以命令层（绑定 / 动作 / bridge）在这套
  harness 里整体不可达，能验的只有元素自身的处理器与捕获阶段的键盘。

## [0.3.39] — 2026-10-30

### 更正

- **撤销没有坏 —— 0.3.38 记的「⌘Z 不生效」是误判，已撤销**，缺口表里那条也删了。真实原因：UI 测试里
  `window.press` 走的 `Window::dispatch_keystroke` **不查键位表**，只处理文本输入；连 `backspace`、
  `cmd-a`、本仓自己的 `cmd-s` 在测试里都"不生效"，而它们在真实应用里显然可用（快捷键走的是 macOS 原生
  菜单的 key equivalent，headless 测试里没有那条路）。
- 因此这套 UI 测试能验证的是**捕获阶段的 `key_down` 处理器**（§22.30 以来的 Esc/Enter 都属于这类），
  不能验证键位绑定。§22.38 记下了这个边界。

## [0.3.38] — 2026-10-30

### 工程

- **`typing_then_saving_writes_the_file`**：打字后保存，读回文件确认是编辑后的内容 —— 缓冲到磁盘这一段
  现在有断言（15 条 UI 测试）。
- **⌘Z 不生效，记成缺口**：打字后 `cmd-z` / `ctrl-z` 都无反应。gpui-base 有 `cmd-z → Undo` 的绑定
  （context `"Input"`）也有 undo 实现，而本仓 `dispatch` 对 `Undo` 只发一句「Handled by the text engine」
  的提示。缺口表里写了下一步：确认 Editor 的 key context 与 `"Input"` 是否一致。缺口 25 → 26。

## [0.3.37] — 2026-10-30

### 修复

- **打开文档后可以直接打字了**。此前没人把焦点交给编辑器，光标停在窗口上，按键无处可去 ——
  用户必须先点一下正文。`push_document` 与 `open_path` 的「已打开」分支现在都调 `focus_active_editor`。
- **切换文档会把光标带过去**。此前 ⌃⇥ 之后继续打字，字会进**上一个文档**（用户看不见的那个）——
  编辑器里最糟的一类 bug。`next_tab` 现在也接 `window` 并聚焦新文档。

### 工程

- 两条 UI 测试（14 条）：`typing_lands_in_the_editor_without_a_click`、
  `switching_documents_moves_the_caret_with_the_document`。两条都是先红后绿。
- 记一条方法论：此前的测试**只读缓冲、从没写过**。读走 `active_text`，写要靠焦点 —— 两条路径。

## [0.3.36] — 2026-10-30

### 修复

- **替换字段里按 Return 现在会替换并跳到下一个**。此前同样什么都不发生 —— §22.34 只接了查询字段那一半，
  特意留在替换字段的「自己的含义」其实一直没实现，现在是 `replace_and_find_next`。

### 工程

- 新增 `enter_in_the_replacement_field_replaces_and_finds_next`（12 条 UI 测试）。写它时踩到一个前提错误：
  `show_find(true)` 把焦点放在**替换**框（⌥⌘F 的语义），第一版测试因此把查询打进了替换框，
  看上去像功能坏了 —— 读一次输入框的值就分清了。

## [0.3.35] — 2026-10-30

### 修复

- **查找字段里按 Return 现在会跳到下一个匹配**。此前什么也不会发生 —— 上游把 Return 当作 *find next*。
  回车在面板根上接管，但只在查询字段有焦点时，替换字段的 Return 保持自己的含义。

### 工程

- 新增 `enter_in_the_find_field_goes_to_the_next_match`（11 条 UI 测试）。写它的过程也留下一条经验：
  `find_status()` 先读到「0 个匹配」像搜索坏了，手动调 `find_step` 才证明搜索是好的、缺的是按键 ——
  两次读数对照比盯着一个数猜快。

## [0.3.34] — 2026-10-30

### 修复

- **Escape 关闭查找条**。光标在查询框里时按 Esc 没有反应（输入框先吃键，和 §22.30 同一机制）；现在面板
  根元素在捕获阶段接住它，走 `remove_window`（与标题栏的关闭按钮同一条路）。

### 工程

- **⌘F 的焦点本来是对的**：`focus_find_field` 的 `defer` 在窗口层有效（失效的是对话框层，§22.31）。
  现在有断言盯着它，不再靠推测。
- 查找条的两个输入框补了 `id`（`find-query` / `find-replacement`）。
- `remove_window` 在测试环境里不可观察（探针证明处理器跑到了，但元素树与窗口列表都不变），所以
  Escape 这条**没有**写成断言 —— 理由记在测试注释与 §22.33 里。UI 测试 9 → 10 条。

## [0.3.33] — 2026-10-30

### 修复

- **`Sort Lines by Pattern` 面板也拿走键盘了**：此前焦点留在编辑器，打开后按 Esc / Enter 都没有反应。
  现在打开即把光标放进分隔符字段（这一屏的第一个输入框），根元素在捕获阶段接管 Esc（关闭）与
  Enter（排序并关闭，`sort_key` 不合法时不提交）。

### 工程

- 扫了一遍同类面板：`Saved Scopes` 只有列表、没有输入框，`Dialog` 自身的 Esc 已经够用，因此没有改动。
- 新增 `the_sort_sheet_answers_enter_and_escape`（9 条 UI 测试）。

## [0.3.32] — 2026-10-30

### 修复

- **对话框打开时拿走键盘**。此前焦点留在编辑器里：打开 `Custom Surround` 后直接打字会打进**文档**，
  Esc 也没有反应，除非先用鼠标点一下输入框。现在打开即把光标放进第一个字段 —— 在首次渲染里用
  `window.focus`（`defer` 的两个变体都无效，因为它们排在本次焦点处理之后）。
- **Enter 仍然确认**：字段拿到焦点后键先到 `Input`、`Dialog` 的 `on_ok` 收不到，所以两个 sheet 的根元素
  在捕获阶段接管 Enter（包围：提交并关闭；颜色码：插入并关闭）。

### 工程

- 新增 `the_surround_sheet_opens_with_the_caret_in_begin` 与
  `the_color_code_sheet_answers_enter_and_escape` 两条 UI 测试；原来那两条 Escape 测试不再需要「先点输入框」。

## [0.3.31] — 2026-10-30

### 文档

- **分栏拖拽第二次尝试的记录**：加「先 hover、分四步移动」之后结果不变（基准元素左边缘 716px → 716px），
  说明不是 hover、不是偏移、不是事件顺序；`drag_to` 也绕不过去（它要两个可查到的元素，而手柄没有 id、
  面板没注册）。缺口理由改成「缺的是框架层：手柄可寻址，或公开按坐标的拖拽模拟」。

## [Unreleased]

### 修复

- **Escape 现在能关掉带输入框的对话框**。此前焦点在输入框里时按 Escape 毫无反应：`Input` 在冒泡阶段
  就把键吃掉了，`Dialog` 的 `close_on_escape` 收不到。现在 sheet 的根元素在**捕获阶段**先接住它
  （`DismissOnEscape` 扩展 trait），`Custom Surround`、`Edit Color Code`、`Multiple Replace` 三处都用上了。

### 工程

- 新增两条 UI 测试：`escape_dismisses_the_custom_surround_sheet`、`escape_dismisses_the_color_code_sheet`
  —— 修之前都是红的。颜色码的输入框补了 `id("color-code-field")` 供测试聚焦。
- 分栏拖拽的第二次尝试记进 §22.29（加 hover 后结果不变，`drag_to` 也绕不过去）。

## [0.3.30] — 2026-10-30

### 文档

- **「拖动分栏的手势没测过」这条缺口换成了可执行的理由**：试过用 UI 测试驱动（按下 → 左移 → 抬起，
  七个偏移量各一次），分隔线没有反应；原因是面板没有注册 `test_support()`
  （`find(("resizable-panel", n))` 全部 None），手柄也没有可取到的 `ElementId`。要闭它得先补这两样，
  然后用 `drag_to`。行为没有变化，只是把「没有测试可用」改写成了「差一次改动」。

## [0.3.29] — 2026-10-30

### 修复

- **Mode 设置页里 `Smart copy/paste` 不再折成两行**。选项列与模式列表并排，一共只有约 340 px，而标签列
  固定 12 rem（192 px），留给开关的 150 px 放不下一个短标签。这一页改用 7 rem 的标签列
  （`field_with_column`），其它页不变。控件可用宽度 136 → 216 px。
- **没有说明的开关不再弹出空白 tooltip**：`.tooltip("")` 会照样造一张卡片。改成只有 `appkit_only` 的
  开关才挂 tooltip（`.when(...)`）。

### 工程

- 新增 UI 测试 `mode_pane_switches_stay_on_one_line`：三个短标签开关的高度必须 < 26 px（做过对照组，
  把列宽改回 12 rem 会得到「35px tall」）。缺口表 26 → 25。

## [0.3.28] — 2026-10-30

### 工程

- **UI 测试从 2 条扩到 4 条，新增的三条都是尺寸断言**，锁住过去三轮靠截图修出来的布局缺陷：
  Custom Surround 的两个按钮、Multiple Replace 的 `Done`、设置窗口的 *Manage Warnings…* 与
  *Edit List…* 都不能超过 200 px（§22.24、§22.19）。
- **每条断言都做过对照**：人为把 `div().size_full()` 或去掉 `h_flex()` 放回去，确认测试会失败并给出
  实际宽度（510 px / 536 px）。没有对照过的阈值等于没断言。
- 公共的启动步骤抽成 `open_workspace_with_document`，注释记下两个坑（`open_path` 是异步的、
  对话框要下一帧才进元素树）。

## [0.3.27] — 2026-10-30

### 工程

- **UI 集成测试可用了**。缺口表里「UI 集成测试不可用」的说法是错的：打开 `gpui-kit` 的
  `test-support` 时，冲突只是 `cocoa` 被 `gpui-fast-macos` 钉在 `=0.26.0` 而锁文件里是 `0.26.1`。
  把它写进 `subtext-app` 的 dev-dependency 就解析得开，再用默认关闭的 `ui-tests` 特性隔离编译成本。
- **新增两个 UI 测试**（`crates/subtext-app/tests/ui.rs`）：一个证明测试框架本身能点击并读回结果，
  一个打开真实的 `Workspace` 与 Custom Surround 对话框，断言两个按钮都在、`Begin` 为空时 OK 不动缓冲、
  填了内容再点会关掉 sheet —— 这是 §22.24 的回归测试。
- CI 增加 `cargo test -p subtext-app --features ui-tests --test ui --locked`。
- 缺口表 27 → 26。

## [0.3.26] — 2026-10-30

### 修复

- **Multiple Replace 的 `Done` 此前是一条横贯整个对话框的横幅**（`Saved Scopes` 的 `OK` 同理）：`DialogClose`
  渲染成 `div().size_full()`，单独放在 footer 里就占满整行。两处都换成普通按钮。
- **三个对话框 footer 里的 `DialogClose` 会挤压同一行的其他按钮**（有损保存、未保存关闭、文字编码变更）：
  取消换成普通 `Button` + `window.close_dialog(cx)`。
- **包围与颜色码对话框删掉 footer**，`Cancel` / `OK` 回到 sheet 里自己画 —— 与上游一致，而且 `OK` 的置灰
  现在跟着输入实时变（footer 里的按钮只在对话框重建时读一次 sheet）。

### 文档与工具

- **撤销 §22.18 的三条错误结论**：`screencapture -l` **能**截到对话框；没有 footer 的对话框**不会**塌陷；
  `DialogFooter` **不是**「只渲染一个 `DialogClose`」。真正的原因是 `DialogClose` 占满整行，加上对话框
  一开始太窄（24 rem）。缺口表 28 → 27。
- `tools/peek-overlay.sh` 改回 `screencapture -l`（不再截全屏再裁）：全屏一旦有窗口浮在上面就作废。
- `docs/UI-CHECKLIST.md` 规则 5 换成正确的 `DialogClose` 说明，自检加一条。

## [0.3.25] — 2026-10-30

### 更正

- **0.3.24 记下的「Quick Actions 第 6 条之后既看不到也选不到」是误判，已撤销**，缺口表里那条也删了。
  面板的结果是一个 `v_virtual_list` + `Scrollbar`：把高亮压到第 9 条，列表整体上移，前几条滚出视野 ——
  方向键与滚动都正常（组件自带 `moving_past_the_visible_rows_scrolls_the_list` 测试）。
- 当时 8 次下移全部落空，原因是**探针发得太早**：同一帧里先打 `save` 再派发 `SelectDown`，而结果行要等
  观察者回调才重建（`refresh` 走 `observe_in`），那 8 次按键打在空列表上。延后 900 ms 再发就正常了。

## [0.3.24] — 2026-10-30

### 工程

- **面板冒烟扩到 22 步**：加入 Quick Actions（浮动命令面板），此前它不在任何自动检查里。
- **Quick Actions 第一次被截图核对**：字段、图标、面包屑、快捷键、高亮都正确。

### 已知问题

- **Quick Actions 里第 6 条之后的结果既看不到也选不到**：面板高度被 `18.75rem` 封顶，而组件库的结果列表
  是 `overflow_hidden`（不滚动）；下箭头也不处理。要修得把结果区换成可滚动列表。见缺口表。

## [0.3.23] — 2026-10-29

### 工程

- **截图走查收官**：Folder Find 侧栏、File Browser 侧栏、Find & Replace 浮窗三处确认无布局缺陷
  （语法着色也在截图里核对了）。
- **`SUBTEXT_PANEL_PEEK=19` 此前拍不出东西**：step 19 只切换侧栏页签、不打开侧栏（sweep 里靠
  step 18 先开）。现在每个 step 独立成立，单步 peek 才可信。

## [0.3.22] — 2026-10-29

### 修复

- **Snippets 页的 `+` / `−` 现在是有边框的按钮**。它们用了 `ghost()`，于是只剩两个图标、像散落的
  符号；上游是两个带边框的 `NSButton`。

### 工程

- **截图走查入库**：`tools/peek-panel.sh <step> <窗口标题>` 截真窗口，`tools/peek-overlay.sh <step>`
  截对话框（`screencapture -l` 截不到对话框，它在窗口之上的独立层）。两份脚本都轮询 `pgrep`
  等上一个进程真的退出 —— `pkill` 返回不等于进程已消失，而截到旧窗口时三次不同的源码改动会产出
  逐字节相同的图。
- **`docs/UI-CHECKLIST.md`**：把这一系列走查修掉的 11 处缺陷归纳成 7 条规则，每条都指到具体的
  文件、提交与截图。改界面前读一遍，比每次靠截图发现快。

## [0.3.21] — 2026-10-29

### 修复

- **Shortcuts 页的 *Restore Defaults* 按钮之前在窗口外面**（只露出上边缘）：列表 `max_h(28rem)` 太高，
  把按钮行推出了窗口底边。降到 22 rem。
- **Window 页的 `Indent wrapped lines by … spaces` 被右边缘裁成 `spac`**：给这行加 `flex_wrap`，
  并把 stepper 的数值区从 4 rem 收到 2.5 rem。
- **Edit 页的 `Indent width:` 与 `Prefer using:` 不在同一列**：这一行没走 `field`，补上同样的
  12 rem 右对齐标签列。
- **Integration 页**：*Learn More…* 不再被拉成整行；说明文字里的 Markdown 反引号（`` `cot` ``）
  换成弯引号 —— 那是界面文案，不是 README。

### 文档

- 设置窗口九个页全部走查完毕（§22.20）。Snippets 的 `+` / `−` 没有按钮外观，没定位到构造位置，
  记进缺口表。

## [0.3.20] — 2026-10-29

### 修复

- **设置窗口不再开成全屏宽**。它此前只设了最小尺寸，于是继承主窗口的 1536 px，内容只用掉 530、右边
  三分之二空着。现在固定 760×580 居中。
- **设置页里两个按钮不再被拉成整行**（General 的 *Manage Warnings…*、Format 的 *Edit List…*）：
  按钮直接挂在 `v_flex` 上，列的交叉轴会 stretch 它。
- **Format 的编码列表改成左对齐**。行是 `Button`，而它的内部布局硬编码居中，一列编码名读起来像一列标题。

### 文档

- 设置窗口走查记进 §22.19；Mode 页的间距与换行**没修成**，连同「改了两处、截图逐字节相同、已回退」
  一起记进缺口表。

## [0.3.19] — 2026-10-29

### 修复

- **两个对话框的内容一直是被裁的**。`Custom Surround` 只显示 `Begin:`、`End:` 与**所有按钮**都在对话框
  之外；`Edit Color Code` 的 `Notation` 值被截成 `Hexade`、色值被截成 `#00`。原因是两者都没有 `footer`，
  而 sheet 自己画的按钮行在定宽对话框里放不下。现在都加了 `footer`（Cancel）、加宽到 32 rem，包围的两个
  字段改成上下排 —— 颜色码的标签列也因此有了位置。
- **`OK` 仍然不可见**：组件库这一版的 `DialogFooter` 只渲染一个 `DialogClose`，普通 `Button` 完全不渲染
  （四种写法都试过，见缺口表）。两个对话框现在用 **Enter 提交**、footer 的 Cancel 取消 —— 上游的
  `CustomSurroundView` 本来就是 `onSubmit`，Enter 是主路径。

### 工程

- **`SUBTEXT_PANEL_PEEK=<n>`**：打开第 n 个面板并停住，用于截图走查（`panel_sweep` 只回答「不崩」）。
- 走查方法本身也修了一处：`screencapture -l <windowid>` **截不到 GPUI 的对话框**（它在窗口之上的独立合成层），
  之前所有「sheet 已打开」的判断都只证明了进程没崩 —— 必须截全屏再裁窗口区域。

## [0.3.18] — 2026-10-29

### 新增

- **文稿检查器的四段现在有展开动画**，折叠到底时卸载（与上游的 `DisclosureGroup` 一样）。
  此前用的是无样式的 `AccordionTrigger`，把「chevron 位置不对」和「不要动画」一起舍掉了 ——
  动画其实在 `spring` / `MotionReveal` / `AccordionPanel` 三个基元上，与 trigger 用哪一个无关。

### 修复

- **检查器的 Full Path 改成中间省略**（上游是 `truncationMode(.middle)`），并且**悬停能看到全文、
  点击复制完整路径**。此前是尾部截断、没有 tooltip：`div` 挂不上 tooltip（`ManagedTooltipExt` 是
  组件库内部 trait），所以路径改成一个 ghost 按钮 —— 点击复制正好替代上游的
  `textSelection(.enabled)`。

## [0.3.17] — 2026-10-29

### 性能

- **状态栏的字符 / 词 / 行数改成缓存的**。它此前每次重绘都数一遍全文 —— 而重绘包括**每次光标
  移动和光标闪烁**。实测 1 MB 文本数一遍要 **24 ms**（release），所以大文件里移动光标会掉帧。
  现在计数挂在文档上，只在编辑时作废：1.11 MB 的文件打开时算一次，之后五次光标移动一次都没再算。

## [0.3.16] — 2026-10-29

### 修复

- **括号配对现在跟随光标移动**，不再只在打字后闪。上游在每次选区变化时判，SubText 把它挂在
  `InputEvent::Change` 上 —— 而矩阵里给的理由「编辑器不报纯光标移动」与 `subscribe_pane` 自己的
  注释相反。`observe(editor)` 一直都能收到光标移动（`sync_menu_gates` 就靠它），所以这只是接线
  漏了一处。顺手做了两层去重：先比选区（光标闪烁时不扫配对，`matching_symbol_pair` 对大文件是
  O(n)），再比配对（沿同一个 `foo(bar)` 移动不重复淡出）。

## [0.3.15] — 2026-10-29

### 新增

- **Help 菜单的帮助项现在真的打开文档**（仓库的 `docs/` 目录），不再只在状态栏说「文档在源码树
  里」。上游按锚点翻帮助书，纯可执行文件没有帮助书。
- **Edit ▸ Copy as Rich Text 现在真的复制富文本**。此前它提示「由文本引擎处理」，实际只拿到纯
  文本。现在把选区的语法着色写成剪贴板的 **RTF** 类型（同时带纯文本，粘到只收文本的地方也能用）：
  上游的 `copyWithStyle:` 写 `NSAttributedString`，而 GPUI 的剪贴板没有富文本，所以 RTF 由
  `subtext-core::richtext` 生成、经 `osascript` 写进 pasteboard。

### 文档

- **矩阵里 11 条「未实现」逐条回到上游核对**，十条里有五条的理由不准确，已改正：向上/下扩展
  列选择其实是**多光标**（不是视觉行模型）；Unicode 输入面板、共享是 AppKit 弹出层（⚠️ 而不是
  ⏳）；字体面板其实是 🔁（Format ▸ Font 已有字体族与字号）；事件脚本走的是 Apple event +
  带 `CotEditorHandlers` 的 app bundle；新建窗口是**设计决定**而不是能力缺失。

## [0.3.14] — 2026-10-29

### 新增

- **Help ▸ Create Issue Report 现在真的建一份报告文档**。此前它只在状态栏说一句「请到仓库提
  issue」。上游的做法是打开**一个新的未命名文档**，内容是一份 Markdown 模板，版本号、系统与语言
  已经填好，语法是 Markdown —— 版本和系统正是报告里最常写错的两项。SubText 现在照做。
- **官网 / 报告问题 / 发行说明三条命令现在真的打开网页**（`App::open_url`），不再只是提示。
  What's New 上游是独立窗口，离它最近的是同一版本的 release notes，所以那一条打开 release 页面。

### 工程

- `subtext-core` 新增 `issuereport`：`Environment`（版本 / 系统 / 语言，各自有取法与退路）
  与 `IssueReport::template`，版式由 5 条单元测试盯住。
- `subtext-core` 新增 `richtext`：`Run` → RTF，8 条单元测试盯颜色表顺序、转义、`\uN?` 的
  有符号码元、代理对与半点字号。
- 面板冒烟多一步：算上「创建报告」开的那个文档，20 → 21 个界面。

## [0.3.13] — 2026-10-29

### 新增

- **`Script ▸ Show Console` 真的打开了控制台**。它此前只在状态栏说一句「未实现」，但控制台是
  **脚本报错唯一的去处**：上游把脚本的标准错误交给控制台并把窗口提到前面，SubText 却塞进一行
  状态栏里，多行的 traceback 从第二行起就丢了。现在有一个 360×200 的窗口显示「时间戳 + 脚本名 +
  等宽正文」，右上 Clear 清空；日志是全局的，关掉窗口再打开还在。脚本失败时自动写入并打开。
- **大纲里选中的条目现在会居中显示**。上游的 `selectItem(id:)` 以
  `centerSelectionInVisibleArea` 收尾，SubText 只做到「滚入可见」。此前记的理由是
  「选中行的处理器拿不到 `Window`」—— 其实 `Context::observe_in` 就带 window。接上之后还要
  注意时机：光标几何来自上一帧的 prepaint，要把居中推迟**两帧**才能读到新光标（推迟一帧会把
  视图顶回第一行）。

### 工程

- **面板冒烟多一步**：控制台也算进 `SUBTEXT_PANEL_SWEEP`，19 → 20 个界面。

## [0.3.12] — 2026-10-29

### 新增

- **Format ▸ Center Selection in Visible Area 现在真的居中**。此前它只在状态栏说一句
  「Jumped to the selection」；`EditorState` 没有居中的接口，但 `prepaint_caret_geometry`
  给出光标在内容坐标里的位置、`set_scroll_offset` 可以设滚动偏移，两者相减就是答案。

### 工程

- **面板冒烟**：`SUBTEXT_PANEL_SWEEP=1` 让 debug 版在启动后依次打开 19 个界面（三个 sheet、
  三个检查器页、查找面板、九个设置页、关于窗口、侧栏两页）再退出。任何一处 panic 都会让退出码
  非 0 —— 这是第一个能覆盖「从没打开过的界面」的自动判据。

## [0.3.11] — 2026-10-29

### 新增

- **二十一种语言终于有语法着色了**（其中 19 种已生效）。Rust、Python、JavaScript、TypeScript、C、C++、Java、Go、
  Ruby、PHP、Swift、Kotlin、Scala、Lua、Bash、SQL、Makefile、C#、HTML、CSS 这些语法**没有**
  `Highlights.json` —— 它们的颜色是 CotEditor 放在 `queries/<Name>/highlights.scm` 里的
  tree-sitter 查询。现在照用上游的查询：冲突按「后声明的规则更具体」消解，按文档顺序上色，
  字符串里的 `//` 不会被当成注释。

### 修复

- **编辑器现在真的会画语法着色了**。文档面板渲染的是 `gpui-component` 的 `Editor`，而它
  每一帧都用组件主题重设一次编辑器样式，把应用设的颜色**在读到之前**覆盖掉 —— 于是
  SubText 至今没有任何语法着色，正则那 47 个语法也一样。现在把 `.cottheme` 的正文色、
  背景色与十个 token 的颜色投影进组件主题（`highlight::project_theme`），启动与切换主题时
  各做一次。
- **编辑器主题的其余部分也来自 `.cottheme` 了**：选区、光标、不可见字符、当前行高亮与行号槽
  此前仍是组件库自带的浅色主题，换一个深色主题时文字变了、选区还是那套蓝。现在这六项都按
  CotEditor 主题投影（缺的键仍按 CotEditor 的默认值补）。

## [0.3.9] — 2026-10-29

### 修复

- **大纲的每一行都按它自己语言的规矩写了**。上一版接上 tree-sitter 时只搬了七个格式器，
  其余走「名字 + 参数表」，于是 Go 的方法丢了接收者、Ruby 的丢了 `self.`、Scala 显示成
  `f(a: Int)` 而不是 `f(a)`、Swift 的方法只剩一个名字、C# 的析构函数丢了 `~`。现在十四个
  格式器全部移植：`(*T).M(a int)`、`self.m(a, b)`、`f(a, b)`、`m(a:b:)`、`~A()`、
  `IFoo.M()`、`G<T>(T a)`、`m<T>(a: T)`，以及 Swift 的 `MARK: - X` 折叠成 `X`。

## [0.3.8] — 2026-10-29

### 新增

- **21 种语言的大纲**。Markdown、Python、JavaScript、TypeScript、Rust、HTML、CSS、C、C++、
  Java、Go、Ruby、PHP、Swift、Kotlin、Scala、Lua、Bash、Makefile、C# 的大纲不是正则规则，
  而是 CotEditor 放在 `queries/<Name>/outline.scm` 里的 tree-sitter 查询 —— 此前 SubText
  只读 `Regex/Outlines.json`，这些语言的大纲面板**一直是空的**。现在照用上游的查询与语法，
  函数行带参数表（`main(int argc, char **argv)`）、HTML 取文本而不是标签、Markdown 去掉
  `#`。跳级标题与 `title` 的层级也按上游的 `normalizedLevels` 归一化了。

### 修复

- **`.md` 文件不再以 Plain Text 打开**。`SyntaxKind` 的取值与上游不一致（写成了
  `code`/`markup`/`none`，上游只有 `general`/`code`），于是七个说 `"kind": "general"` 的语法
  整份 `Info.json` 反序列化失败；`read_json` 把解析失败当成「文件不存在」，这些语法因此
  丢了 fileMap —— Markdown、LaTeX、BibTeX、BBCode、Plain Text 的扩展名映射全部失效。
- 大纲不再合并「同跨度同标签」的两条规则 —— 上游不去重，那是 SubText 自己的规则。

## [0.3.7] — 2026-10-24

### 修复

- **ISO Latin 1 / Latin 5 / Thai (ISO 8859-11) 现在是严格实现**。此前这三条借用了
  Windows 代码页（1252 / 1254 / 874），而它们在 `0x80`–`0x9F` 上与标准不同 ——
  一份 Latin-1 文件里的 `0x80` 会显示成 `€` 而不是 U+0080。现在按 Foundation 实测的
  字节表解码与编码，与 CotEditor 一致；Thai 还补上了 TIS-620 留的八个空洞。

## [0.3.6] — 2026-10-19

### 工程

- **全仓接入 `cargo fmt`**：49 个文件一次性格式化，CI 把 `cargo fmt --all --check`
  作为第一道门禁。生成菜单的两个文件由生成器自己格式化，所以重新生成不会把树弄脏。

## [0.3.5] — 2026-10-19

### 新增

- **编码菜单补上 *Unicode (UTF-16)* 与 *Unicode (UTF-32)***：这两条按「让 BOM 决定
  字节序」工作，写出时带本机字节序的标记，读入时由标记决定字节序。

### 修复

- **宽 Unicode 编码不再多写字节序标记**：*UTF-16LE/BE*、*UTF-32LE/BE* 这四条此前都
  带着标记写，比 CotEditor 多两个字节；现在按 Foundation 的行为不写（只有「未指定
  字节序」的两条带标记）。
- **NFKC Case-Fold 现在真的会折叠**。此前这一项在菜单里，点了只在状态栏说「需要
  CaseFolding.txt」——现在那张表和 `Default_Ignorable_Code_Point` 都由 Foundation 生成，
  `Straße` 变成 `strasse`、`ﬁ` 变成 `fi`，与 CotEditor 逐字符一致（400 条随机语料
  对拍过）。
- **关闭文档时选 *Save* 现在真的会保存并关闭**。此前对未保存过的新文档，这个按钮
  什么都不写（只在状态栏留一句 `no path`）；对已命名的文档，写的是**前台**那个标签
  而不是被关闭的那个。保存与关闭现在都按文档身份走：新文档先要路径、拿到路径后写盘，
  写完才关标签；在保存面板里取消就什么都不发生，标签留着。

## [0.3.4] — 2026-10-19

### 新增

- **Inspect Character 的大字形是衬线体**：与 CotEditor 一样用系统衬线（macOS 的
  *New York*、Windows 的 Georgia、其它平台的 DejaVu Serif），64pt。
- ***Find All* 的下拉里可以 *Select All***：一次把所有匹配选中（编辑器的多重选择），
  状态栏报出选了几个。此前那一项是灰的。
- **检查器里的 code point 有了描边框**：每个码位一个小圆角方框、等宽数字，
  选中多个标量时自动换行——与 CotEditor 的检查器同一形状。

### 工程

- **持续集成**：push 到 `main` 与 PR 时在 macOS 上跑全部测试与 clippy（`-D warnings`），
  并额外为 Linux 与 Windows 目标检查三个纯 Rust crate 的平台分支。
  第一次跑就抓到一个本地工具链看不见的 clippy 新 lint。

## [0.3.3] — 2026-10-19

### 新增

- **没选中文字时 *Straighten Quotes* 是灰的**：与 CotEditor 的菜单校验一致——选中一段
  文字它就会变亮。菜单栏只在选区「空 ↔ 非空」翻转时重建，不是每次光标移动。
- **查找标记会淡出**：命中后的黄色标记不再是「亮一下突然消失」，而是分五档淡完，
  总时长仍是 700 毫秒。
- **高级计数的胶囊可以拖动**：把它拖到正文的任何位置，停止计数后回到右上角。
  拖出窗口边缘不做（现由编辑区裁剪）。

## [0.3.2] — 2026-10-18

### 新增

- **配对括号会闪一下**：光标紧跟 `(` `[` `{` 时，配对的那个括号亮一下——与查找命中
  同一个黄色标记。嵌套会被正确计数，不配对的括号不亮。
- **增量搜索会把所有匹配标出来**：在查找字段里打字，正文里每一个匹配都带上浅灰底，
  关掉查找面板或清空查询就消失——与 macOS 的 *未强调选中背景色* 同一个意思。
- **警告检查器会在正文里标出问题字符**：打开 Warnings 面板时，每个不兼容字符
  都带上同样的灰底，切到别的面板就消失。
- **两个 HFS+ 规范化形态**（Text ▸ Unicode Normalizations ▸ *Modified NFD* / *Modified NFC*）：
  与 macOS 文件系统同名的那两种形态，此前只列在菜单里、触发时说明「没有表」。
  现在按 Apple 的实测行为实现：`Ω` `K` `Å` 与 CJK 兼容汉字不分解，组合符号仍规范排序，
  组合形态会跳过 Unicode 拒绝组合的那些字符。只有 *NFKC Case-Fold* 仍未做。
- **文档检查器的 `Tags` 行**：读文件的 `com.apple.metadata:_kMDItemUserTags`
  扩展属性（binary plist），在 *File* 段里逐条列出标签名与它的 Finder 颜色；
  没有标签时显示 `–`。文件没有被 Finder 打过标签、或系统不是 macOS，行照样在。
- **警告检查器的表可以排序**：点表头按那一列排，再点一次反向；活动的列表头带
  箭头。`Line` 按数字排（第 2 行在第 10 行之前），点一行仍会选中编辑器里的
  那个字符。不可见的字符（制表符、不换行空格等）在 *Character* 列显示成
  `U+XXXX`，不再是一格空白。列表长了在面板内滚动，不再压到下一节。

## [0.3.1] — 2026-10-18

### 新增

- **菜单命令的覆盖门禁**：新增 `menu_contract.rs`，随 `cargo test` 检查
  「生成表点名的每个命令 → bridge 里有绑定 → dispatch 里有分支」三段链条，
  并对解析结果设下限（表结构变形态时响亮失败，而不是无声地空差分）。
- **查找命中会闪一下**：*Find Next* / *Find Previous*、点 *Find All* 的结果行、
  文件夹查找跳转、*Inspect Character*，都会在匹配上闪一块黄色标记（上游
  `showFindIndicator`）后消失。标记画在文字背后，文字颜色不受影响。
- **增量搜索会移动光标**：停止输入 200 ms 后，光标移到当前匹配并在那里闪一下
  —— 此前只更新匹配计数，光标不动。`Find All` 表仍不受增量搜索影响。
- **自动补全（*Suggest completions while typing*）**：打字停顿 250 ms 后弹出候选
  列表，按上游 `performCompletion` 的四条守卫——选区为空、词长 ≥ 3、光标前不是
  空白、光标后不是字母数字。接受或 Esc 后不会再弹（上游 `insertCompletion`
  不重新装弹）。Mode 面板的 *Suggest completions while typing* 开关由此生效；
  *Standard words* 改为禁用并写明理由（AppKit 的系统词表 Rust 侧够不着）。

## [0.3.0] — 2026-10-17

### 新增

- **Find All 的分体下拉**：主体点击查找，caret 菜单给 *Highlight All* 与
  *Select All*（后者在编辑器支持多选前禁用）——上游 `Menu(primaryAction:)` 的形态。
- **查找面板记住窗口位置与大小**：关掉再 ⌘F，面板回到上次所在的帧
  （上游 `windowFrameAutosaveName`）。
- **关闭有未保存改动的文档会先询问**：上游 `DocumentClosingAlert` 的
  *Save* / *Don't Save* / *Cancel*（Don't Save 为破坏性样式），文案逐句对齐；
  有损时 *Save* 变 *Save Available Text* 并在正文写明不兼容字符将被替换或删除。
  空文档与干净文档不打扰。
- **有损保存的三选**：按 Shift JIS 等编码保存遇到不兼容字符时，弹
  *Save Available Text* / *Review Incompatible Characters* / *Cancel* ——
  第一项为本会话允许有损写盘（上游 `allowsLossySaving`），第二项打开
  Warnings 检查器。此前只有「取消」一条路。

## [0.2.0] — 2026-10-15

把 v0.1.0 里「菜单项保留、触发时在状态栏说明原因」的功能大部分真正做出来，
并把 UI 对齐 GPUI Kit 的设计规范。菜单仍是 258 项；快捷键从 72 条变成 75 条
（三条控制字符键位此前被生成器读成了空串）。

### 新增

**补上的功能（原来只有占位提示）**

- 分屏编辑器（`Display ▸ Split Editor` 三项），每个分屏独立撤销栈与光标。
- 文件夹查找：正则/字面量、区分大小写、包含隐藏文件、文件类型过滤、作用域
  （含保存的命名作用域）、后台扫描 + 进度、结果树。
- 多重替换：可编辑的规则表、TSV 导入导出模型、正则/忽略大小写/整词。
- 按模式排序（整行 / 分隔字段 / 正则三种排序键 + 五种开关 + 样例预览）。
- 编辑颜色代码（11 种记法，与 `ColorPicker` 联动）。
- 选区扩展：选择包围符号、按行拆分选区。
- 代码片段与文件拖放：设置窗口的 Snippets 面板（两个页签）、插入片段子菜单、
  `<<<SELECTION>>>` / `<<<CURSOR>>>` 令牌、拖放文件的 11 个令牌与五种图片格式。
- 快速操作（⌘K）：子序列匹配菜单路径、浮动面板、命令来源包含运行时条目。
- `Edit ▸ Straighten Quotes`（`[‘’‚‛]`→`'`、`[“”„‟]`→`"`）。
- `Find ▸ Select Previous / Next Outline Item`（⌃⌘↑ / ⌃⌘↓），落点是条目匹配的**范围**。
- **编码优先级列表编辑**（`Format ▸ Text Encoding ▸ Customize Encodings List…`
  与设置窗口 Format 面板的 *Edit List…*）：增删改序、Add 菜单、Restore Defaults，
  那份列表同时驱动编码菜单与打开文件时的探测顺序。
- **侧栏与检查器可以拖动改宽**，宽度会记住：上游是 `NSSplitViewController`，
  两条分隔线都能拖且位置自动保存，现在 SubText 也是。侧栏 11–24 rem、检查器 12–26 rem，
  文档区吃掉富余。
- **默认编码是一个「文件编码」**：`Format` 面板的 *Default text encoding* 选的是
  codec **加** 是否写字节序标记，选择器里因此有了 *Unicode (UTF-8) with BOM*
  （紧跟 UTF-8），列表的分隔符画成横线。新建文档带上所选编码的标记 ——
  包括 UTF-16 / UTF-32 本来就该有的那一个。
- **窗口框架按上游的层次重排**：上游的 `WindowContentViewController` 是
  「侧栏 / 内容 / 检查器」三栏，**状态栏挂在内容项上**、**导航栏挂在每个编辑分屏里**。
  SubText 此前把两条栏都放在窗口底部，因此状态栏横跨侧栏与检查器、导航栏则是一条
  与上游无关的「语法 — 换行符」文字。现在：
  - 状态栏属于内容列，到侧栏边缘为止，内容是上游的那一行：不可编辑徽标 ·
    Lines / Characters / Words / Location / Line / Column · 文件大小 · 编码选择器 ·
    换行符选择器。六个计数各由一个开关控制（Window 面板的 *Status Bar* 一节），
    有选区时显示 `entire (selected)`。
  - 导航栏每个分屏一条：关闭分屏 · 分隔线 · 上一个 / 下一个 · 大纲菜单 ·
    分屏按钮（右键改方向）。关闭按钮在只有一个分屏时不可见，上一个/下一个的
    箭头随分屏方向换（竖直分屏用左右箭头）。
- **编码切换会问「转换还是重解释」**：`Format ▸ Text Encoding` 的菜单项与状态栏的
  编码选择器现在走同一个动作，并且与上游一样先弹
  *Convert* / *Reinterpret* / *Cancel* —— 文档没有文件或文本为空时直接改。
- **文档检查器按上游重排成四段**：原来是 SubText 自己编的十二行平铺列表，现在是
  `DocumentInspectorView` 的四个可折叠段 —— **File**（Created / Modified / Size /
  Permissions / Owner / Full Path，末行带 *Show in Finder*）、**Text Settings**
  （Encoding / Line Endings / Mode）、**Count**（Lines / Characters / Words /
  Location / Line / Column）、**Character**（选中单个字符时给 code point，
  单标量再给 Name / Block / Category；没有选区时写 *Not selected*）。
  `Count` 的三对计数与状态栏是同一个来源，所以两处不会给出不同的数。
- **Unicode 数据补真**：区块表从 72 条「大致会遇到的」补成上游那份 **346 条**
  （Unicode 17.0，未分配返回「无」而不是自造的 `No Block`）；`General_Category`
  从 `char` 谓词拼出来的近似换成 `unicode-properties` 的真表，30 个类别与上游的
  长名/短名逐条对齐（`Uppercase Letter (Lu)`）；控制字符补上 ASCII / ISO 6429 的名字
  （`NULL`、`NEXT LINE`…）。
- **文件属性**：Created / Modified / Size / Permissions（`644 (-rw-r--r--)`，
  含 setuid/setgid/sticky）/ Owner，日期按本机时区格式化。
- **`Icon::rotate` 让分屏方向回到「一个符号转 -90°」**，与上游的
  `.rotationEffect(.degrees(isVertical ? -90 : 0))` 同形。
- **Inspect Character 改成锚定选中字符的 popover**：原来是模态对话框加十行平铺的
  键值，现在是上游那样 —— 贴在字符上方（装不下翻到下方）、点外面或按 Escape 关掉、
  选区不是一个字符就不弹。内容也按 `CharacterInspectorView` 重排：一个大字形、
  名字（多标量时写 `<a letter consisting of N characters>`，无名时写 *Unknown*），
  然后是 Code Point（含代理对，deprecated 时带徽标）/ Block（点一下换成
  `Blocks.txt` 的名字）/ Category / Version；多标量的字符改成每个标量一个可折叠行。
  变体字符（`✔️`、`👍🏻`）名字后面括号里写 *Emoji Style* / *Skin Tone I-II*，
  控制字符的大字形画的是 Control Picture（`␀`、`␊`、`␡`）并改用次级色。
- **`tools/generate_unicode_tables.swift`**：面板要的 `age`（哪个 Unicode 版本收的）、
  `isDeprecated`、`isVariationSelector` 三个属性从 Swift 标准库生成
  （1787 / 8 / 4 段），生成的文件入库，构建不需要 Swift。
- **查找面板改成一个独立的浮动窗口**：`⌘F` 原来在文档窗口顶上开一条横条；上游的
  `FindPanelController` 是一个 `NSPanel` —— 标题 *Find & Replace* 的浮动工具窗口。
  现在也是：两个 **44pt 高、圆角描边**的字段（Find / Replace with）、一行三个复选框
  （Regular Expression / Ignore Case / **In Selection**）、
  `[Find All] [Replace All] … [Replace] [◀] [▶]` 的按钮行。窗口 520×190 居中打开，
  用窗口自己的关闭键。`⌘E` / `⇧⌘E` 顺带把面板带出来。
  结果消息按上游放在**查找字段的尾随边缘**上（和清空按钮一起，字段为空时不画），
  有当前匹配时是 `1/4`、否则是 `4 matches` —— 上游 `positionMessage` 的
  `defaultValue` 就是 `"\(index)/\(self.count)"`，不是「1 of 4」。
- **`Find All` 的结果列表**：面板中间那一段 —— 上游三段纵向 split 的第二段，
  默认收起、`Find All` 找到东西才打开并占 200 点。现在也有：`[⌃]`
  折叠按钮加粗体的 `Found N matches in "文件名."`、一行 `Find text: 查询`、
  一个两列表格（`Line` 右对齐窄栏 / `Matched Text` 尾截断），右键出
  *Text Size ▸ Bigger / Smaller / Reset to Default*。打开与折叠时面板窗口跟着长高、
  收回。行号是**六种**换行符的口径（与状态栏一致），表头的头部截断按**字形簇**
  回退 16 个而不是按标量。行可以像上游一样**多选**（⌘ 切换、⇧ 范围），
  `⌘C` 把选中行按显示顺序放到剪贴板；只选一行时编辑器选区跟着移过去。
  `Line` 表头可以点按排序（升/降），排序重排的是同一份行数组，
  复制顺序随之。正则捕获时每个捕获组按上游 `textHighlighterColor.decompose`
  的同一算法（实测默认强调色 α0.4 均分色相）画背景色，重叠处最细的组赢 ——
  group 0（整匹配）也画。菜单栏的 *Bigger/Smaller/Reset Font* 与 *Copy*
  在表格持有键盘焦点时作用于表格，其余时候照旧归编辑器。
- **查找面板的两个历史菜单**：每个字段左上角一个图标按钮（放大镜 / 铅笔），
  下拉列出最近 20 条查找 / 替换串（去重后追加尾部、空串不记），超过 64 字符的
  条目显示截断，点击把那一串填回字段而不触发搜索；尾部的 *Clear Recent …*
  在没有历史时禁用。文字区按上游 `FindPanelTextClipView` 的 32/24 点内边距
  避开图标与清空按钮。替换动作同时把查找与替换串记入历史，并在替换字段的
  尾随边缘显示 `N replaced`，替换文本一改就消失。
- **正则速查弹层**：*Regular Expression* 开关旁的 ？ 按钮弹出上游那份
  *Basic Regular Expression Syntax* 速查 —— 五组定义（字符 / 锚点 / 量词 /
  扩展组 / 反向引用）逐条照搬，两列布局，尾部是通向 ICU 规范的外链。
  弹层在面板窗口内限高滚动（上游的可拖出 popover 能浮在窗口外，GPUI 做不到）。
- **高级查找选项弹层**：字段行右端的 ⋯ 按钮弹出上游 `FindSettingsView` 的
  三节十个开关。其中六个真实生效 —— *Wrap search around* 与
  *Match only whole words* 是原有设置，*Search incrementally* 是新能力
  （输入即搜，Find All 的结果表不受它影响），*Dot matches line separators*、
  *Anchors match lines* 与 *Unescape replacement text* 接进正则引擎
  （`^`/`$` 不再固定按行匹配，替换文本里的 `\n` 默认被解字）。另外四个
  （严格逐字符等价、忽略变音符、忽略全半角宽度、TR#29 词边界）是 regex
  引擎没有的能力：开关照列、禁用并在提示里说明原因。
- **新增 *In Selection***：只在选区里查找。它是把搜索的 **scope** 收窄，匹配仍然是
  整篇的偏移量，所以编辑器选中它们时不需要换算。
- **警告检查器按上游重排成两栏**：`Inspector ▸ Warnings` 原来是一列自己编的提示文字，
  现在是上游那两块 —— **Incompatible Characters**（Line / Character / Converted 三列）
  与 **Inconsistent Line Endings**（Line / Line Ending 两列），各带一句状态行
  （`Found N …` 或 `No issues found.`），两栏之间可以拖动改高，点一行把编辑器选区
  放到那个字符上。「不兼容」的判定照上游：**有损编码再解码回来，不等就是有问题**，
  一段里不止一个字符就对半切开递归 —— 所以 Shift-JIS 里 `\` 会变成 `＼` 这种事也抓得到。
- **保存不再静默写坏文件**：`Document::save` 一直丢掉了编码器的 `had_errors` 标志，
  于是把一份带 emoji 的文档按 Shift-JIS 保存，磁盘上会**静默**出现 `&#65533;`，
  而文件看起来保存成功了。现在会拒绝并报出上游那句话
  （*The document contains characters incompatible with "Japanese (Shift JIS)"*），
  磁盘上什么都不会留下。上游给的是三个选择（*Save Available Text* / *Change Encoding* /
  *Cancel*），SubText 做的是「取消」，并把「改编码」指到状态栏的编码选择器上。
- **补全（`Edit ▸ Complete`，⌥⎋）**：此前是占位提示，现在是上游那套 ——
  在光标处的词上按下，弹出候选列表（文档里以它开头的词 + 语法 `Completion.json` 里
  以它开头的词），↑↓ 选、Enter/Tab 插入、Esc 或左右方向键取消，继续打字会重新过滤。
  词里带括号的（`foo()`）插完光标停在括号中间。Mode 面板的
  *Words in document* / *Words defined in syntax* 两个开关**第一次真的生效**。
- **高级计数按上游重做**：`Text ▸ Advanced Character Count…` 原来是标题为
  *Document Statistics* 的静态对话框（九行固定的数字），现在是上游那个活计数器 ——
  先开一个 sheet 选选项（三个空白复选框 + *Unit* 菜单，选到 *Byte* 再给一个编码菜单，
  不是字形簇时再给一个规范化开关与菜单），按 **Start** 后正文右上角浮出一颗胶囊，
  显示计数（有选区就数选区，否则数整篇）并随打字自己更新；齿轮打开**同一份**选项面板，
  右键可以 *Copy* 那个数字或 *Stop Count*。字节单位编不出来时显示红三角 + *failed*。
  计数算法逐条照上游 `String.count(options:)`（忽略换行去 `\R`、忽略空白去
  `[\t\p{Zs}]`、连续空白折成一个、再规范化、再按单位数）。
- **`Text ▸ Surround Selection With ▸ Custom…`（⇧⌘L）**：文本菜单最后一个占位提示，
  现在是上游那个 sheet —— *Surround with:* 下面 `Begin:` 与 `End:` 两个输入框
  （`End` 的提示文字跟着 `Begin` 走），加一对 Cancel / OK。**end 留空表示「和 begin
  一样」**，所以 `"` 打一次就得到 `"…"`；**begin 为空时 OK 置灰**。用过的那一对会记住，
  下次打开就是它。

**运行时填充的菜单**

原来 11 个空占位子菜单里的 7 个现在是运行时构建的：`Format ▸ Line Endings` /
`Text Encoding` / `Syntax` / `Theme`、`Text ▸ Unicode Normalizations`、
`Text ▸ Insert Snippet`、顶层 `Script`，外加 `File ▸ Open Recent` 的最近文档列表。

**大纲改用 `Tree`**

可折叠层级、子序列过滤（`gt` 能找到 "Guten Tag"）、光标跟随、条目范围导航。

**设置窗口**

从 5 个面板扩到上游的 9 个（General / Appearance / Window / Edit / Mode / Format /
Snippets / Shortcuts / Integration），标签、顺序与分组逐项对齐。

### 变更

- **编码自动探测与上游同序**：BOM → 文件里的编码声明（可关闭）→ 按用户的优先级列表
  逐个试 → 默认编码。原来的统计猜测（`chardetng`）删掉了 —— 上游没有这一步，
  猜测会把「按用户排的顺序」变成「按统计概率」。
- 设置窗口的默认编码选择器跟着用户的优先级列表走。
- `LineEnding::ALL` 顺序修正为上游 `allCases` 的 `LF, CR, CRLF, NEL, LS, PS`。
- 编码注册表与上游默认列表逐条对齐（38 条照搬 / 22 条如实缺席 / 8 条超集近似）。
- **布局与界面令牌按 GPUI Kit 的设计规范复核**：应用层的间距一律 rem，
  只保留四处有理由的 `px`（窗口最小尺寸、`window.resize` 要的 `Pixels`、
  一物理像素的分隔线、用户设置的字号）；大纲的分类颜色收进命名的令牌模块，
  不再是散在分支里的字面量；滚动区域改成「外框负责滚动、内层负责内边距」，
  滚动条贴区域边缘而不是穿在内边距里。

### 修复

- **三个字符计数一直算错，而状态栏和检查器都在用它们**：
  - *Characters* 数的是 Unicode 标量而不是**扩展字形簇**（Swift 的 `String.count`），
    所以 `👍🏻` 报 2 而不是 1、`\r\n` 报 2 而不是 1；
  - *Lines* 把结尾的换行符算成了新开一行（`"a\nb c\n\n"` 报 4 而不是 3，
    空文档报 1 而不是 0）—— 上游的 `numberOfLines` 是「一行一个换行符，
    文本不以换行符结尾时再加一」；
  - *Words* 按空白与 CJK 标点切，所以 `plain-text` 报 1 而不是 2；
  - *Unicode Scalars* 干脆是 *Characters* 的副本。
  现在分别按扩展字形簇、上游的行数规则与 UAX #29 词边界算，并把上游
  `StringCountingTests.swift` 的四组向量搬成测试。**`Words` 与上游仍有一处差异**
  （ICU 的分词带词典），已记账。
- **三个快捷键在生成菜单表时被 base64 吃掉了**：storyboard 里凡是**控制字符**做键位
  的地方（Interface Builder 不能把控制字符写成 XML 属性），存的是
  `<string key="keyEquivalent" base64-UTF8="YES">`。提取时没解这层，于是
  **Edit ▸ Delete（⌘⌫）**、**Text ▸ Delete Line（⇧⌘⌫）** 与
  **Edit ▸ Complete（⌥⎋）** 三条键位读成了空串，快捷键表一直少三条。
  `Delete Line` 最刺眼 —— 命令本身早就能用，只是快捷键丢了。生成器现在会解这两个
  控制字符，快捷键表从 72 条变成 **75 条**。
- **`Edit ▸ Delete` 此前只是弹一句提示**：它绑的是「Handled by the text engine」，
  而 AppKit 的文本视图并不绑定 ⌘⌫，所以那条快捷键等于没有。上游的 `delete:` 是
  「删选区，否则删光标前一个字符」，现在照做（单位是扩展字形簇，`👍🏻` 一次删干净）。
- **五个内置包围命令包错了对象**：`Surround Selection With` 的 Single Quotes /
  Double Quotes / Parentheses / Braces / Brackets 一直包的是**行**，而上游包的是
  **选区**（`String.surround(in:begin:end:)`）。两个能看见的后果：在 `hello world`
  里只选中 `world` 按 ⇧⌘9，原来得到 `(hello world)`，现在是 `hello (world)`；
  没有选区只有一个光标时按 ⌘'，原来把整行包起来，现在是**在光标处插入一对引号**
  并把光标留在两半中间 —— 那本来就是这个快捷键的意思。
- **多标量字符的 Inspect Character 一打开就崩**：每个标量一行的展开状态是按标量序号
  取的，而选中时只建了 Block 名的那个向量，于是 `index out of bounds` 直接把进程
  abort。两个向量现在一起按标量数建好，取值也改成越界时当作收起。
- **状态栏的六个开关没有代码读**：Window 面板 *Status Bar* 一节的  *Show lines / characters / words / location / line / column* 六项，此前改了没有任何
  反应 —— 与上面那条 BOM 开关是同一类缺陷（界面在，行为不在）。状态栏按上游重写后
  六个开关各自生效，关掉的项不再出现。
- **状态位置量只认 `\n`**：`textops` 里算行列的函数数的是 `\n` 字节与标量，
  用 CR / NEL / LS / PS 写的文档行号永远是 1。状态栏要的是上游
  `StringCountingTests.swift` 那个问题（`Location` 0 基、`Line` 1 基、`Column` **0 基**，
  单位是扩展字形簇），所以新写了 `textops::status_position`，把上游的三组向量逐条
  搬成测试；原来那个函数留在原地服务 Go to Line。
- **「保存 UTF-8 时加字节序标记」这个开关是死的，而且上游没有这个开关**：
  SubText 的 Edit 面板里有一个 *Add a byte-order mark when saving as UTF-8*，
  但新建文档一律写 `Bom::None`，打开它没有任何效果；而 CotEditor 的 Edit 面板只有
  四节（Indentation / Whitespace / Comment / Content parse），根本没有这一段。
  `saveUTF8BOM` 在上游是 Format 面板默认编码的「标记那一半」，不是独立开关。
  现在它随默认编码一起设，新建文档真的带上标记（UTF-16 / UTF-32 的标记也一并修正），
  那个自造的开关删掉了。
- **设置文件里任何一个嵌套对象不完整，整份设置会被静默重置**：`Settings` 上有
  `#[serde(default)]`，但六个 `*Options` 结构都没有。容器级的那个只覆盖「顶层键缺失」，
  一个**存在但不完整**的嵌套对象会让反序列化整体失败，而读取路径是
  `unwrap_or_default()` —— 用户设过的每一项都被丢掉，文件按设计留在磁盘上，
  用户永远不知道为什么。这条同时是向前兼容的硬伤：给嵌套结构加字段就会让已有设置
  全部读不出来。六个结构各补 `#[serde(default)]`，并加两条测试盯住。
- **查找栏在最小窗口宽度下装不下**：两个定宽输入框加四个命令按钮的最小宽度是
  776 px，而窗口最小宽度是 720 px，窄窗下尾部按钮被裁掉且无法到达。
  输入框改成有下限的弹性宽度，计数格截断，主任务在每个允许的宽度上都在。
- **三个副窗口没有 Base `Root`**：设置窗口、关于窗口、快速操作面板此前用
  `cx.open_window` 而不是 `gpui_kit::open_window`，因此没有组件窗口状态，
  一开对话框就会崩。三处已改正，并加了一条判据（`grep -rn 'cx\.open_window' crates/` 应为空）。
- **`⌘F` 打开的面板拿不到光标**：焦点是在**文档窗口**上给的
  （`focus_handle(cx).focus(window, cx)`），而 GPUI 的 `Window::focus` 是**按窗口存的**
  —— 文档窗口于是拿着一个它根本不画的句柄，面板的查找框反而没有焦点，键盘输入
  不会进去。改成在面板自己的窗口里给焦点。这条是照抄上游那句
  `initialFirstResponder = textView` 的字面意思才发现的：**「谁是第一响应者」是窗口的属性**。
- **查找字段画了两层边框**：上游只有一层（`strokeBorder(.separator)` 叠在裁圆角的字段上），
  而 SubText 在外层 `div` 的描边之外，`Input` 组件自己又画了一层。现在把组件那层关掉，
  由外层负责，并按 `is_focused(window)` 在 `border` / `ring` 之间切换描边色 ——
  等价于上游的「分隔色描边 + exterior 焦点环」，而且只有一层。
- 编辑器容器的高度误用「随基准字号缩放」的写法，实际只有一行高，改为 `h_full()`。
- 上次记录里写错的框架 API 名（`gpui_kit::relative` 不存在，正确的是 `gpui_kit::rems`）。

### 已知限制

以下功能的菜单项**保留**，触发时在状态栏说明原因：

- **平台受限（macOS 专属）**：拼写检查、语法检查、语音朗读、AppleScript dictionary、
  系统替换服务（Replace Quotes / Dashes / Text）。
- **未实现**：打印与页面设置、工具栏自定义、书写方向（RTL）、
  Unicode 规范化的 3 个 Apple 形态（NFKC Case-Fold / Modified NFD / Modified NFC）、
  补全、显示 Unicode 输入面板、向上/下扩展列选择、共享、捐赠窗口、更新日志窗口。
- **与上游手势不同**：编码列表编辑器用箭头按钮代替拖拽、用 Delete 按钮代替 Delete 键
  （`gpui-component` 0.7.3 没有拖拽重排，也没有能上报 Delete 键的列表）。

完整清单见 [docs/FEATURE-MATRIX.md](docs/FEATURE-MATRIX.md)，
逐条偏差见 [docs/PLAN.md](docs/PLAN.md) 的「已知缺口」表。

### 跨平台

- 已在 `aarch64-apple-darwin` 上完成编译、测试与运行验证。
- `x86_64-pc-windows-msvc` 与 `x86_64-unknown-linux-gnu` 的交叉检查**未完成**：
  两者都停在依赖的构建脚本上（Windows 需要 `llvm-rc`，Linux 需要
  `x86_64-linux-gnu-gcc`），本机没有这两个工具。不是代码问题，补法见 PLAN 的缺口表。

### 测试

**655** 项测试全部通过（v0.1.0 是 124 项）：

| Crate | 数量 |
| --- | --- |
| `subtext-core` | 382 |
| `subtext-app` | 236 |
| `subtext-syntax` | 29 |
| `subtext-theme` | 7 |
| doctest | 1 |
| **合计** | **655** |

`cargo clippy --workspace --all-targets` 零自有警告。

## [0.1.0] — 2026-10-14

首个版本。以 [GPUI Kit](https://github.com/longbridge/gpui-kit) 0.7.3 重写
[CotEditor](https://github.com/coteditor/CotEditor)，支持 macOS / Windows / Linux。

### 新增

**菜单与快捷键**

- 完整的应用菜单栏：258 个菜单项、28 个顶层菜单，结构与 CotEditor 逐项一致。
- 72 条快捷键，键位与 CotEditor 一致（`secondary` 在 macOS 上是 ⌘，
  在 Windows / Linux 上是 Ctrl）。
- 182 个类型化动作，分 10 个命名空间。
- `tools/generate_menu.py`：从 `resources/menu.json` 生成 `menu.rs` 与 `keymap.rs`，
  并自动附上测试守卫。

**文本处理**

- 38 个文本操作：切换/行内/块注释、取消注释、左右缩进、缩进转空格/制表符、
  5 种包围、修剪行尾空白、上下移行、排序、反转、打乱、删除重复行、复制行、
  删除行、合并行、大小写转换、全半角转换、URL 编解码、4 种 Unicode 规范化。
- 6 种换行符：LF / CRLF / CR / NEL / LS / PS。
- 6 种 BOM 的识别与保留：UTF-8 / UTF-16 LE,BE / UTF-32 LE,BE。
- 编码自动探测：UTF-8 有效性 → 统计猜测（chardetng）→ 用户默认编码。
- 字符统计：字符数、字数、行数、字节数。

**语法与主题**

- 直接复用 CotEditor 的 70 个 `.cotsyntax` bundle（`Info` / `Edit` / `Completion` /
  `Highlights` / `Regex/Highlights` / `Regex/Outlines`）。
- 直接复用 CotEditor 的 14 个 `.cottheme`。
- 高亮规则引擎复刻 CotEditor 的优先级与终止符语义。
- 大纲提取复刻 CotEditor 的 4 条隐式语义：多行锚点、空白压缩、
  缩进即层级、`separator` 产分隔项。

**界面**

- 主窗口：工具栏、标签栏、侧边栏、检查器、导航栏、状态栏、查找条。
- 侧边栏：文件浏览器、文件夹查找。
- 检查器：文稿信息、大纲、警告。
- 设置窗口：常规 / 外观 / 编辑器 / 格式 / 快捷键 五个面板。
- 关于窗口。
- 跳转到指定行对话框。

**查找与替换**

- 正则、区分大小写、全字匹配、循环查找、反向查找。
- 查找下一个/上一个、查找全部、选择全部匹配、全部替换、替换并查找下一个。
- 用所选内容查找 / 替换、高亮全部、移除高亮。

### 已知限制

以下功能的菜单项**保留**，触发时在状态栏说明原因：

- **平台受限（macOS 专属）**：拼写检查、语法检查、语音朗读、AppleScript。
- **未实现**：打印与页面设置、文件夹查找逻辑、多重替换、分屏编辑器、
  代码片段、快速操作、颜色代码编辑、书写方向（RTL）、选区扩展命令、
  按模式排序、工具栏自定义。

### 跨平台

- 已在 `aarch64-apple-darwin` 上完成编译、测试与运行验证。
- Windows / Linux 目标的编译验证待补。
- 等宽字体按平台选择：macOS `Menlo` / Windows `Consolas` / Linux `DejaVu Sans Mono`。

### 测试

124 项测试全部通过：

| Crate | 数量 |
| --- | --- |
| `subtext-core` | 56 |
| `subtext-syntax` | 29 |
| `subtext-theme` | 7 |
| `subtext-app` | 32 |
| **合计** | **124** |

`cargo clippy --workspace --all-targets` 零警告。

[0.1.0]: https://github.com/local/subtext/releases/tag/v0.1.0
