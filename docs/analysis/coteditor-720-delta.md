# CotEditor 7.2.0 对比基线

> 目标：CotEditor **7.2.0**（2026-11-21 发布，系统要求 macOS 26+）。
> 对比日期：2026-11-29。上游源码解包在 `.refs/CotEditor-7.2.0`（已 gitignore）。
> 关联：[功能对照表](../FEATURE-MATRIX.md) · [升级评估](../UPGRADE-GPUI-0.11.md)

---

## 1. 菜单与快捷键：已一致（本仓无需改动）

用脚本把上游 `CotEditor/Storyboards/Base.lproj/Main.storyboard` 还原成与
`resources/menu.json` 相同的行结构（path / title / key / mods / action），逐项比对：

| 指标 | CotEditor 7.2.0 | SubText menu.json | 结果 |
| --- | --- | --- | --- |
| 顶层菜单 | 10 | 10 | 同序同名 ✅ |
| 菜单行（含分隔符） | 258 | 258 | ✅ |
| 菜单行（不含分隔符） | 206 | 206 | ✅ |
| 新增 / 删除项 | — | — | **0 / 0** ✅ |

三处看似“键位不同”的地方，实为 storyboard 把特殊键写成 base64 UTF-8：
`CA` = 退格（Delete、Delete Line）、`Gw` = Escape（Complete）。本仓 menu.json
已按 §8.20 还原，属于既有正确处理，不是缺口。

**结论：0.8.1 → 7.2.0 的菜单栏结构与 76 条快捷键已完全对齐，不需要改 `resources/menu.json`。**

---

## 2. 设置面板：9/9 齐备

上游 `Sources/Settings Window/Panes/` 的九块面板，本仓 `settings_window.rs` 一一对应：

| 面板 | 上游 7.2.0 | SubText | 状态 |
| --- | --- | --- | --- |
| General | GeneralSettingsView | render_general | ✅ 面板在，选项见 §4 |
| Appearance | AppearanceSettingsView | render_appearance | ✅ |
| Window | WindowSettingsView | render_window | ✅ |
| Edit | EditSettingsView | render_edit | ✅ |
| Mode | ModeSettingsView | render_mode（含 ModeIndent） | ✅ |
| Format | FormatSettingsView | render_format | ✅ |
| Snippets | SnippetsSettingsView | render_snippets | ✅ |
| Shortcuts | ShortcutsSettingsView | render_shortcuts | ✅ |
| Integration | IntegrationSettingsView | render_integration | ✅ |

面板数量与名称一致；差异在**面板内部的选项**与**交互**（§4）。

---

## 3. 资源

- **主题**：14/14 与 7.2.0 **逐字节一致**（含 7.1.2 新增的 Classic (Dark)）。无需改动。
- **语法**：70/70 齐备。其中 **26 个**定义落后于 7.2.0，已同步（见下），53 项
  `cargo test -p subtext-syntax` 全过。
  刷新清单：AppleScript、BBCode、C#、CoffeeScript、D、DTD、Dart、Erlang、Fortran、
  Git Config、INI、JSON、Julia、Lua、Markdown、Perl、Python、R、SVG、Swift、Tcl、
  Verilog、XML、YAML、jq、reStructuredText。
- **tree-sitter 查询**（`resources/queries`，22 语言）：上游对应
  `Packages/Syntax/Sources/SyntaxParsers/Queries`。查询用到的语法节点名与
  `tree-sitter-*` 语法 crate 的版本强耦合。已同步 15 语言（Bash、C、C++、CSS、Java、JavaScript、Lua、Python、Ruby、Rust、
  Swift、TypeScript、C#、PHP）的高亮/大纲查询到 7.2.0，并把这些语法 crate 对齐
  （c-sharp 0.24.0、php 0.25.2，另 scala→0.26.14、sequel→0.3.13），53 项 syntax
  测试通过。Kotlin 的新查询用到 `tree-sitter-kotlin-sg 0.4` 没有的 `null` 节点，保留旧
  查询；SQL 因本仓用 `tree-sitter-sequel`、上游用 `tree-sitter-sql`（不同语法）暂不迁移。

---

## 4. 7.1.0 – 7.2.0 功能增量与处置

| 变更 | 版本 | 类型 | SubText 现状 | 处置 |
| --- | --- | --- | --- | --- |
| 按 Mode 设缩进样式/宽度 | 7.1.0 | 可移植 | 已有 ModeIndent | ✅ |
| Appearance「Status bar」背景 Tinted/Opaque | 7.1.0 | 可移植 | 已有 status-bar-background 单选 | ✅ |
| 新主题 Classic (Dark) | 7.1.2 | 资源 | 已随主题同步 | ✅ |
| Format「Available syntaxes」自定义/隐藏语法（Customize Syntax Menu） | 7.1.0 | 可移植 | ✅ 已实现：Format 面板每行开关，隐藏后从 Format ▸ Syntax 与工具栏语法弹层移除（当前语法仍可见） | ✅ |
| 设置对话框可缩放、拖拽删/导入语法、Mode 列表右键、语法编辑器错误徽章 | 7.1.0 | 可移植 | ✅ 0.7.8：Mode 列表右键 *Restore*（移除语法自己的 mode，General 生效）；Available-syntaxes 用户语法的右键 *Import…*/*Delete*（文件导入对话框 + 用户目录删除；上游的拖拽删依赖跨应用拖拽通道，暂缺）。对话框缩放与语法编辑器错误徽章依赖 SubText 没有的语法编辑器 | ✅ |
| 远程编辑 rmate over SSH（Integration 面板，端口） | 7.2.0 | 可移植但重 | 未见 | 待评估 |
| iCloud 设置副本（General，「Keep a copy in iCloud」） | 7.2.0 | macOS 专属 | — | 不移植 |
| Shortcuts 面板：菜单命令快捷键可自定义、单项恢复默认、恢复全部、撤销 | 7.2.0 | 可移植 | ✅ 已实现（对话框输入 + 冲突校验；生成表新增 bindings_with_overrides） | ✅ |
| Shortcuts：`文本编辑命令`（移动光标/删除等）也可自定义 | 7.2.0 | 可移植 | ✅ 已实现（0.7.7，0.7.9 补齐 25 条并修字移动）：`keymap::TEXT_BINDINGS` 对照上游 `TextKeyBindingCommand`，`text_editing_shortcuts` 设置 + Shortcuts 面板 Text Editing 区，契约同 `TextKeyBindingMap`（覆盖替换默认、空串停用、同默认不存、夺取者胜；与菜单默认共享键的豁免同 `hasDefaultShortcut`）。上游 50 条命令中框架动作集装不下的（transpose/yank/scroll 系列、line-end/paragraph 移动、deleteToBeginningOfParagraph、paragraph 选择对）如实缺席并注明。0.7.9 修：`Move Word Forward/Backward` 曾误映射到字符移动，已改为真正的词移动。0.7.10 补齐到 29 条；**0.7.12 补齐到 45 条，0.7.13 补齐到 50/50 条（全部）**（新增 line-end 移动、paragraph/page 选择、deleteToBeginningOfParagraph、transpose、6 条滚动，命令表移入独立手写模块 `text_commands.rs`，`keymap.rs` 恢复为纯生成物）（新增 Move Page Up/Down、Move to Beginning/End of Paragraph），并把选择命令的标签改成上游 7.2 的「… Extending Selection」（原写法「… and Modify Selection」与上游不一致），面板按上游的 Movement / Selection / Deletion 分类分组。面板列出全部 50 条命令，默认键位照抄上游 `shortcuts`（上游多数方向键命令无默认键，键列同样留空）。`.,:` 额外分隔符已在 0.7.11 于 gpui-base fork 里对齐（`7d6aaa2d`，移植上游 `nextWord` 裁剪；改边界函数故多光标同样生效），见 PLAN 缺口表 | ✅ |
| 设置导入/导出从 File 菜单移到 General 面板 | 7.2.0 | 可移植 | ✅ 已实现：General 面板 Export…/Import… 用系统文件对话框导出/导入可移植 JSON | ✅ |
| Donation 移到独立窗口 | 7.2.0 | — | 已有 DonationView | ✅ |
| 行为：Ctrl-Opt-F/B 把 . , : 当词分隔；Delete 只删自动插入的括号；文件夹搜索 ^$ 逐行 | 7.2.0 | 可移植 | 待核 | 待做 |
| 匈牙利语本地化 | 7.2.0 | 可移植 | ✅ 0.7.8：新语言 Magyar（`hu.tsv`，471 条按上游目录对译；未覆盖的串落回英文） | ✅ |
| 20 种语法的定义更新（性能/准确性） | 7.2.0 | 资源 | 已随 26 包同步 | ✅ |
| 「Highlight instances of selected text」高亮所选文本的全部实例（含 Delay） | 既有 | 可移植 | ✅ 已实现行为：默认开、0.5s 延迟，独立装饰集合，不干扰查找/警告标记 | ✅ |
| 「Link URLs in document」文档内 URL 链接 | 既有 | 可移植但重 | 仅有开关，行为未接 | 待做 |
| 「Automatically trim trailing whitespace」保存时去行尾空白（含仅空白行） | 既有 | 可移植 | ✅ 已实现（保存时按设置清理） | ✅ |
| Appearance「System/Light/Dark」外观选择 | 既有 | 可移植 | ✅ 已实现（组件主题模式；原生窗口外观仍随系统） | ✅ |
| General「Reopen windows from last session」 | 既有 | 可移植 | ✅ 已实现（记录会话文件，启动时重开） | ✅ |
| General「Enable Auto Save with Versions」 | 既有 | 可移植 | ✅ 已实现（防抖原地保存；无版本库，默认关） | ✅ |
| General「On startup: Create New / Show Open Dialog / Do Nothing」 | 既有 | 可移植 | ✅ 已实现（支持零文档窗口） | ✅ |
| Mode 面板按语法分别设置（字体/缩进/补全） | 既有 | 可移植 | ✅ 已实现（模式列表 + 运行期按语法取用） | ✅ |
| Edit「Detect indent style on document opening」 | 既有 | 可移植 | ✅ 已实现并改齐上游 7.2.1 语义：`detectedIndentStyle` 逐行对照（前 100 行、首字符计数、3 行下限、2:1 多数决），检出 tab 风格也生效；只切「Tab 展开」开关，宽度仍走模式/Edit 面板 | ✅ |
| Edit「Highlight braces」匹配括号提示开关 | 既有 | 可移植 | ✅ 已实现（关闭则不出提示） | ✅ |
| Edit「Auto indent」回车自动缩进 | 既有 | 可移植 | ✅ 已实现（映射编辑器智能缩进） | ✅ |
| General「Inconsistent line endings」打开提示 | 既有 | 可移植 | ✅ 已实现（状态栏提示；关闭开关即静默） | ✅ |
| Window「Open documents in tabs」 | 既有 | 可移植 | ✅ *Never* 生效（新窗口）；Always/Respect/Automatically 走标签页 | ✅ |
| General「When document is changed by another application」 | 既有 | 可移植 | ✅ 保存时检测并处理（Keep 覆盖 / Update 重载 / Ask 中止提示；无文件监视） | ✅ |
| 注释：Insert after indent / Add a space 两个选项 | 既有 | 可移植 | ✅ 已实现（按设置插入；默认加空格 = CE 默认） | ✅ |

**判定**：7.1 的“大件”本仓已基本落地；7.2 的剩余真实缺口集中在**几个面板内交互**、
**可自定义的编辑命令快捷键**、以及**若干编辑行为细节**。iCloud / rmate 属 macOS 生态，
跨平台不追求逐字一致（与既有非目标一致：Services、AppleScript、Sparkle 同理）。

---

## 4b. 上游 7.2.0 之后的提交（7.2.0..main，截至 2026-12-02）

上游 `main` 在 7.2.0 之后有 20 条提交（多数是 VoiceOver/本地化微调）。逐条核对：

| 提交 | 内容 | SubText 处置 |
| --- | --- | --- |
| `c57f1c3` / `98da51e` | VoiceOver 通告 | GPUI 测试树可断言 label；运行期 VoiceOver 通告不可用（既有非目标） |
| `146963e` | 竖排文本的箭头快捷键 | 竖排布局不可用（既有非目标） |
| `d248a8b` / `84a5368` / `1cee3ad` | 本地化微调 | 随用随取；hu 本地化仍缺（可选） |
| `f574a7a` | **模式改动后缩进宽度被重置** — 上游的修复是：偏好发布者只在「该文档自己的 indent options 真的变了」时才重放。已对齐：文档记 `base_indent`，`rebase_indent` 比较后才清 override；模式切换（`applyMode`）仍无条件重放 | ✅ 已对齐并加 UI 测试 |
| `77eabc2` | General 面板 iCloud 导入菜单列出已删除副本 | SubText 导入走本地文件对话框，无 iCloud 元数据缓存，问题不存在 |
| `7edb3d0` | Integration 面板 rmate 描述挪进 toggle 标签 | ✅ 已对齐（描述在 checkbox 标题下、端口行在上） |
| `1e72c13` | 编辑器最大放大 4×→6× | ✅ 已随命令行一轮对齐（0.7.5） |
| `0365d59` | 替换为空也报结果 | ✅ 已随 0.7.5 对齐 |
| `ca52497` | Copy File Path 写纯文本而非 NSURL | ✅ 本就写 `NSPasteboardTypeString` 纯文本，注释记录 |
| `715bee1` | 过滤时新增文件崩溃 | SubText 文件浏览器按上游重写后不容忍过期节点（无 unwrap） |
| `fb7dd5c` | tree-sitter-scala 0.26.14 | ✅ 已随 7.2.0 资源同步 |
| 其余 | README/图标/代码风格 | 不适用 |

---

## 5. 可移植 backlog（按价值/成本排序，供后续轮次）

1. ~~**Format 面板：隐藏语法（Customize Syntax Menu）**~~ —— ✅ 已在第 2 轮实现
   （`settings.hidden_syntaxes` + Format 面板每行 Checkbox；Format ▸ Syntax 与工具栏语法
   弹层都过滤，当前语法始终保留）。
2. ~~**Shortcuts：文本编辑命令可自定义**~~ —— ✅ 已实现（0.7.7，见 §4 表）。
   撤销按钮沿用命令快捷键的那一套（快照含两张覆盖表）。
3. ~~**编辑行为对齐**~~ —— 核对于 0.7.7：Delete 仅删自动补全的括号**已实现**
   （gpui-base fork 的 `auto_closed_pairs` 记录自动插入的括号对，backspace 只在
   `generated` 时双删，手动输入的括号只删字符；fork 自带
   `test_backspace_deletes_empty_pair`/`test_backspace_keeps_closer_with_content`
   等测试）。文件夹搜索正则 `^`/`$` 逐行匹配**已实现**（`Searcher` 的
   `multi_line: true`，`multiline_controls_whether_anchors_match_lines` 钉住）。
   词移动把 `.` `,` `:` 视为分隔**未做**：分词在 gpui-base fork 内
   （`previous_start_of_word_at` 走 `split_word_bound_indices`），改它要再开一个
   上游 PR；记账在 `docs/PLAN.md` 缺口表。
4. ~~**设置面板交互**~~ —— ✅ 0.7.8（见 §4 表）：Mode 右键 Restore、语法列表
   Import…/Delete。对话框缩放与语法编辑器徽章仍待做（依赖不存在的语法编辑器）。
5. **tree-sitter 查询同步**：✅ 已同步 15 语言并 bump grammar（见 §3）；余下 Kotlin（需
   支持 `null` 节点的 grammar）与 SQL（本仓 `tree-sitter-sequel` 与上游 `tree-sitter-sql` 不同语法）。
6. ~~**本地化**：hu~~ —— ✅ 0.7.8（471/924 条，余下落回英文）。

macOS 专属、不追求跨平台一致：iCloud 设置副本、rmate/SSH、Services、AppleScript 字典、
Sparkle 自动更新。

---

## 6. 本轮验证

- `cargo test -p subtext-syntax --locked`：**53 passed**（资源刷新后）。
- `cargo test --workspace --locked`：见本轮日志（资源更新后全量）。
- 菜单比对脚本为一次性 Python（`/tmp/menudiff2.py`），不入库。
