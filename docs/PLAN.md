# SubText 实施计划

> 配套文档：[评估报告](EVALUATION.md) · [架构说明](ARCHITECTURE.md) · [功能对照表](FEATURE-MATRIX.md)

---

## 1. 总策略

把 CotEditor 当作**规格说明**，而不是当作代码来翻译。

因此顺序是：**先固化数据 → 再搭骨架 → 最后填行为**。

理由：菜单、快捷键、语法、主题这四样是「数据」，可以机器提取、逐字节比对，
是保真度的地基；如果先写行为，后面每加一个菜单项都要回头改结构。

---

## 2. 阶段划分

### 阶段 0 — 环境与参考基线 ✅

| 任务 | 产出 | 状态 |
| --- | --- | --- |
| 验证工具链 | Rust 1.96.1 / arm64 | ✅ |
| 克隆参考仓库 | `.refs/gpui-kit`、`.refs/CotEditor` | ✅ |
| 建立工作区 | 4 个 crate 的 Cargo workspace | ✅ |

### 阶段 1 — 数据提取与固化 ✅

| 任务 | 产出 | 状态 |
| --- | --- | --- |
| 提取菜单表 | `resources/menu.json`（258 项 / 28 路径 / 168 命令 / 52 分隔符） | ✅ |
| 提取快捷键表 | `resources/menu.json` 的 `mods` + `key` 列 | ✅ |
| 复刻 `.cotsyntax` 解析 | `subtext-syntax`，70 个 bundle 全部可读 | ✅ |
| 复刻 `.cottheme` 解析 | `subtext-theme`，14 个主题全部可读 | ✅ |
| 复刻高亮规则优先级 | `subtext-syntax::highlight`，10 种 token | ✅ |

**验收标准**：`cargo test -p subtext-syntax -p subtext-theme` 全绿，且能读遍
`resources/` 下所有文件。

### 阶段 2 — 核心逻辑 ✅

| 任务 | 产出 | 状态 |
| --- | --- | --- |
| 编码与 BOM | `subtext-core::encoding`（6 种 BOM、编码注册表、探测回退链） | ✅ |
| 换行符 | `subtext-core::line_ending`（LF/CRLF/CR/NEL/LS/PS） | ✅ |
| 文档模型 | `subtext-core::document` | ✅ |
| 文本操作 | `subtext-core::textops`（30+ 个操作） | ✅ |
| 查找引擎 | `subtext-core::finder`（正则、全字、循环、反向） | ✅ |
| 字符统计 | `subtext-core::charinfo` | ✅ |
| 大纲提取 | `subtext-app::outline`（复刻 4 条隐式语义） | ✅ |

**验收标准**：`subtext-core` 56 项 + `subtext-syntax` 29 项 + `subtext-theme` 7 项测试全绿。

### 阶段 3 — UI 骨架 ✅

| 任务 | 产出 | 状态 |
| --- | --- | --- |
| 动作词表 | `actions.rs`，182 个类型化动作（10 个命名空间） | ✅ |
| 菜单生成 | `tools/generate_menu.py` → `menu.rs` | ✅ |
| 快捷键生成 | 同生成器 → `keymap.rs`（76 条 + 76 行显示表） | ✅ |
| 运行时接线 | `bridge.rs`，动作 → 命令名的单点映射 | ✅ |
| 主窗口 | `workspace.rs`（标签栏、编辑器、侧栏、检查器、状态栏） | ✅ |
| 高亮接入 | `highlighter.rs`，`.cotsyntax` 规则接到 GPUI 的 `InputHighlighter` | ✅ |
| 设置窗口 | `settings_window.rs`，5 个面板（**v0.2 阶段 7.8 已纠正为 9 个**） | ✅ |
| 关于窗口 | `dialogs.rs` | ✅ |

**验收标准**：应用能启动、能开文件、能高亮、菜单可点。

### 阶段 4 — 编译、测试与运行验证 ✅

| 任务 | 产出 | 状态 |
| --- | --- | --- |
| 首次编译 | 从 54 个错误降至 0 | ✅ |
| 全量测试 | 124 项（32 + 56 + 29 + 7）全绿 | ✅ |
| clippy | `--workspace --all-targets` 零警告 | ✅ |
| 启动冒烟 | `./target/debug/subtext` 稳定存活 | ✅ |
| 命令行开文件 | `./target/debug/subtext /tmp/subtext-demo.rs` | ✅ |

### 阶段 5 — 文档 ✅

| 任务 | 产出 | 状态 |
| --- | --- | --- |
| 评估报告 | `docs/EVALUATION.md` | ✅ |
| 实施计划 | `docs/PLAN.md`（本文） | ✅ |
| 架构说明 | `docs/ARCHITECTURE.md` | ✅ |
| 功能对照表 | `docs/FEATURE-MATRIX.md` | ✅ |

### 阶段 6 — 提交与发布 ✅

| 任务 | 产出 | 状态 |
| --- | --- | --- |
| 仓库初始化 | `git init -b main` + `.gitignore`（排除 `.refs/`、`target/`、`dist/`） | ✅ |
| 首次提交 | 345 个文件，42 个非资源文件 | ✅ |
| 打标签 | 注解标签 `v0.1.0` | ✅ |
| 图标 | `tools/make_icon.py`，纯标准库绘制 7 种尺寸 → `.icns` | ✅ |
| Release 构建 | `cargo build --release`，1 分 51 秒，产物 21 MB | ✅ |
| macOS 打包 | `tools/package-macos.sh` → `dist/SubText.app` + zip（8.5 MB） | ✅ |
| 自包含验证 | 隐藏源码树 `resources/` 后 bundle 仍能启动 | ✅ |
| 发布说明 | `CHANGELOG.md` | ✅ |

---

## 3. 跨平台验证计划

| 目标 | 状态 | 说明 |
| --- | --- | --- |
| `aarch64-apple-darwin` | ✅ 已验证 | 开发机，编译 + 测试 + 运行 |
| `x86_64-apple-darwin` | ⏳ 待验证 | 需要 `rustup target add` |
| `x86_64-pc-windows-msvc` | ⏳ 待验证 | 需要 Windows 主机或交叉工具链 |
| `x86_64-unknown-linux-gnu` | ⏳ 待验证 | 需要 Linux 主机或交叉工具链 |

**已知平台差异点**（代码中已用 `#[cfg]` 处理）：

- 等宽字体：macOS `Menlo` / Windows `Consolas` / Linux `DejaVu Sans Mono`
  （`dispatch.rs::mono_font()`）。
- `secondary` 修饰键：macOS = Command，Windows/Linux = Control（由 GPUI 处理）。
- 拼写 / AppleScript：仅 macOS，其余平台走「不可用」提示。
- 语音朗读：走各平台自带的语音命令（`say` / PowerShell `System.Speech` / `spd-say`），三平台都实现，Windows/Linux 未实测。

---

## 4. 明确的非目标（v0.1.0）

这些**不阻塞** 0.1.0 发布，菜单项保留但触发时提示未实现：

- 打印与页面设置
- AppleScript 字典
- 拼写检查 / 语法检查 / 语音朗读
- 文件夹查找（Folder Find）
- 多重替换（Multiple Replace）
- 分屏编辑器
- 代码片段（Snippets）
- 快速操作（Quick Actions）
- 颜色代码编辑
- 书写方向（RTL）
- 选区扩展命令（Select Enclosing Symbols 等）

详见 [FEATURE-MATRIX.md](FEATURE-MATRIX.md)。

---

# v0.2 计划

v0.1.0 交付了完整的功能面（菜单 258 项 / 快捷键 72 条 / 动作 182 个），
但 UI 层是在未读 gpui-kit 两份规范的情况下写的。

v0.2 因此分成两条线：**先按规范纠正 UI，再补功能**。
纠正排在前面，因为功能会复用被纠正后的结构 —— 先加功能再改结构，等于写两遍。

## 阶段 7 — 按规范纠正 UI ✅

依据 [UI 审计报告](UI-AUDIT-v0.2.md)。

| 任务 | 内容 | 优先级 | 状态 |
| --- | --- | --- | --- |
| 7.1 `ElementId` 改用领域 ID | 标签关闭键 / 选择列表行 / 大纲项 | P0 | ✅ |
| 7.2 补滚动归属 | 侧栏与检查器 body，2 处 | P0 | ✅ |
| 7.3 补无障碍名 | 图标按钮加 `accessibility_label` + `tooltip` | P0 | ✅ |
| 7.4 选中语义改用语义组件 | 多选一控件改 `RadioGroup` / `TabBar::segmented()` | P1 | ✅ |
| 7.5 可点击 `div` 改语义组件 | 标签栏 / 侧栏 / 检查器 / Snippets 页签 | P1 | ✅ |
| 7.6 `px()` 字面量改 rem 档位 | 全部改 `rems()`；保留 3 类合法例外并注释 | P2 | ✅ |
| 7.7 大纲改用 `Tree` | 层级不再用缩进模拟 | P3 | ✅ 见 §8.0 |
| 7.8 设置窗口对齐上游 9 面板 | 见 §7.8 下方 | P0 | ✅ |

**验收标准**：
- 代码中 `px(` 只出现在三类合法例外处，且每处有注释说明理由；
- 所有 `ElementId` 都不含列表下标；
- 所有图标按钮都有无障碍名；
- 侧栏与检查器在内容溢出时可滚动；
- 多选一控件不再出现 `primary()`。

### 7.8 设置窗口重写（P0）

v0.1.0 的设置窗口是**照猜测写的**：上游有 9 个面板，SubText 只做了 5 个，
且把 Format 的换行符 / 编码 / 语法塞进了 General。详见审计报告 §9。

本轮：

1. `SettingsPane` 扩到 9 个变体，顺序、标签、图标逐一对齐
   （`SettingsPane::symbol()` 保留上游 SF Symbol 名，`icon_for()` 做映射）；
2. `Settings` 模型按上游 `@AppStorage` 键扩展为六个分组，
   字段名沿用上游键名，便于回溯；
3. 各面板按上游 `Grid(alignment: .leadingFirstTextBaseline)` 的
   「右对齐标签 + 左对齐控件」两列结构重写；
4. 无法兑现的开关禁用并说明原因，不假装生效；
5. 三个描述同一个缩进决定的字段收敛到 `Settings::set_indentation()` 一处写入。

**同轮发现的错误**：`gpui_kit::relative()` 是上一轮凭空写出的名字，并不存在；
正确的辅助函数是 `rems()`。11 处调用全部改正，详见审计报告 §11.1。

**8.7d 期间发现的崩溃（已修）**：打开设置窗口会 panic ——
`cannot read subtext_app::workspace::Workspace while it is already being updated`。
根因是开窗路径：Settings… 与 *Edit Snippets…* 都在 `Workspace::update` 里派发，
而 `App::open_window` **在返回前就构造并绘制**新窗口的根视图
（`gpui-pre/src/app.rs:1500-1513`，其中 `window.draw(cx)` 会把 `Render::render` 跑一遍），
于是 `SettingsWindow::new` 的 `workspace.read_with(..)` 与首帧渲染里的
`self.settings(cx)` 都在读一个正被 lease 的实体。改成把整个开窗动作
`cx.defer` 到本轮 effect 周期末尾：`update_entity_erased` 在 `App::update` 的闭包内部
就调了 `end_lease`，`flush_effects` 则在最外层 update 结束时才跑，所以那时 workspace
已经回到实体表里，读它是合法的。开窗本来也不是调用方要等的事，晚一拍没有代价。

这个 bug 从阶段 7.8 重写设置窗口起就存在，一直没被触发过——因为此前所有验证都只
启动了主窗口，从没真正打开过设置窗口。8.7d 的冒烟第一次把它踩了出来。

## 阶段 8 — 补齐高价值缺失功能 ✅

从 [FEATURE-MATRIX](FEATURE-MATRIX.md) 的 39 项未实现中，按「用户可感知收益 ÷ 工作量」排序：

| 顺序 | 功能 | 理由 | 状态 |
| --- | --- | --- | --- |
| 8.0 | 大纲改 `Tree` | 阶段 7.7 顺延；`Tree` / `TreeState` 已提供 | ✅ |
| 8.1 | 分屏编辑器 | 菜单里 3 项，`h_resizable`/`v_resizable` 已提供 | ✅ |
| 8.2 | 文件夹查找 | 侧栏面板已在，缺查找逻辑 | ✅ |
| 8.3 | 多重替换 | 需要一张可编辑的规则表 | ✅ |
| 8.4 | 颜色代码编辑 | `ColorPicker` 组件已提供 | ✅ |
| 8.5 | 按模式排序 | 纯逻辑，`subtext-core` 可测 | ✅ |
| 8.6 | 选区扩展命令 | 纯逻辑（选包围符号、按行拆分） | ✅ |
| 8.7 | 代码片段 + 文件拖放 | 需要编辑器与存储 | ✅ |
| 8.8 | 快速操作 | 需要面板框架 | ✅ |
| 8.9 | 运行时填充的菜单子菜单 | 8.8 暴露出来的缺口（见下） | ✅ 8.9a–8.9h |
| 8.10 | 大纲导航命令 | 8.0 留下的大纲条目只有行号，没有位置 | ✅ |
| 8.11 | 编码优先级列表编辑 | 上游探测顺序就是这份列表；SubText 用的是统计猜测 | ✅ |
| 8.12 | 桌面 UI 与布局按设计规范复核 | 两个技能的规范是**要求**；逐条对账而非凭印象 | ✅ |
| 8.13 | 侧栏与检查器可拖动改宽 | 上游是 `NSSplitViewController`，两条分隔线都能拖且会自存 | ✅ |
| 8.14 | 默认编码是一个「文件编码」 | 上游选的是 `FileEncoding`（codec + BOM）；SubText 选 codec，BOM 开关是死的 | ✅ |
| 8.15 | 文档窗口的状态栏与导航栏 | 上游两者都不在窗口这一层：状态栏属于内容列、导航栏属于每个分屏 | ✅ |
| 8.16 | 文档检查器按上游重排 | 8.15 读窗口层次时发现检查器的行集是自编的；顺带查出三个计数（Characters / Lines / Words）算错 | ✅ |
| 8.17 | Inspect Character 改成锚定选区的 popover | 8.16 补 `ScalarInfo` 时发现：上游是 popover（`preferredEdge: .minY` + `.semitransient`），SubText 是模态对话框、十行平铺 | ✅ |
| 8.18 | 自定义包围 + 五个内置包围的语义 | 文本菜单最后一个占位提示；做它的时候用上游 fixture 发现内置命令一直包的是**行**而不是**选区** | ✅ |
| 8.19 | 高级计数重做成「选项 + 胶囊」 | 上游是带七个选项的活计数器（sheet → 胶囊 → 齿轮 popover），SubText 是一个静态对话框 | ✅ |
| 8.20 | 补全 + 三个被 base64 吃掉的快捷键 | `Edit ▸ Complete` 是占位提示，Mode 面板的三个补全开关没人读；顺带发现 ⌘⌫ / ⇧⌘⌫ / ⌥⎋ 三条键位在 storyboard 里是 base64 存的，一直没被读出来 | ✅ |
| 8.21 | 警告检查器按上游重排成两栏 | 上游是 `VSplitView` 的两个面板（不兼容字符 / 不一致换行符），各带状态行与表格；SubText 是一列自编的提示。顺带查出保存路径丢掉了有损标志，会把 `&#65533;` 静默写进文件 | ✅ |
| 8.22 | 查找面板改成独立的浮动窗口 | 上游 `FindPanelController` 是 `NSPanel`（标题 *Find & Replace*），内容是三段纵向布局；SubText 是窗口内的一条横条。顺带补上 *In Selection*。**照抄注释会写错三处**：位置消息是 `1/4` 不是 `1 of 4`、消息是字段的尾随附件不是独立一行、焦点必须给在面板自己的窗口里 | ✅ |
| 8.23 | *Find All* 的结果列表 | §8.22 之后面板中间那一段还空着 —— 上游是**三段**纵向 split，中间是默认收起、打开占 200 点的结果表。顺带查出结果表的行号是**六种**换行符的口径，而 `textops` 里已有的扫描器只有三种 | ✅ |
| 8.24 | 结果表多选、高亮与标准字号命令 | DataTable 实体归 `FindPanel`（唯一有 `Context<TableState<_>>` 的地方），delegate 无状态地 live-read Workspace：行、选择集（match range 为稳定身份）、显示序都只有 Workspace 一份。修饰键选择在 cell `on_mouse_down` 读 `MouseDownEvent.modifiers`（组件在行点击处 stop_propagation，外层拿不到）；重叠捕获组按「最细参与组赢」逐字节归属（上游 addAttribute 后写覆盖）；⌘C 与 Copy 菜单、Bigger/Smaller/ResetFont 按 `find_results_focused` 先于编辑器 fallback 分流；Line 列可排序（`range.location` 键），排序原地重排 `find.results` 保持单一显示序。捕获序列基色实测 `controlAccentColor`（genericRGB HSB 0.6085/0.9591/0.9984）α0.4 色相均分 | 完成 |
| 8.25 | 查找面板的历史菜单与替换结果消息 | 上游 `HistoryMenu`：两个字段左上角各一个 icon-only 菜单（放大镜 / 铅笔），读 `UserDefaults` 的 `findHistory` / `replaceHistory`（上限 20、去重后追加尾部、空串不记）；条目 >64 字符显示截断，点击只填字段不触发搜索；尾部 *Clear Recent …* 空历史时禁用。**文字内边距是关键**：上游 `FindPanelTextClipView` 写明 `leadingPadding = 32 // for history button`、`trailingPadding = 24 // for clear button`，SubText 用 `pl(32)/pr(24)` 还原。替换动作（Replace / Replace All）同时记两个历史并在替换字段尾随边缘显示 `"N replaced"`，替换文本一变即清（`onChange(of: replacementString)`）。数据在 `Settings.find_history` / `replace_history` + `FindState.replace_result`，规则抽纯函数 `append_unique_history` | 完成 |
| 8.26 | 正则速查弹层 | 上游 `RegularExpressionReferenceView` 的五组定义（Characters 9 / Anchors 3 / Quantifiers 7 / Extended Groups 2 / Back Reference 1）逐条照搬为数据常量，两列布局 + 1px 分隔线 + ICU 外链说明（`base::Link`，外链用 Link 是设计规范的分界）。触发是选项行 *Regular Expression* 右侧的 ？ 按钮（组件 Popover 非受控：自带点击切换与点外关闭）。**形态差异**：上游是可拖出窗口的 `detachablePopover`，GPUI overlay 无法离开窗口 —— 弹层限高 9rem（窗口最小 150pt 内必完整）内容滚动，缺口表记账。上游尾部的 HelpLink（本地帮助锚点 `about_regex`）省略，SubText 无帮助系统 | 完成 |
| 8.26b | 高级选项弹层 | 上游 `FindSettingsView` 的三节 10 开关照搬为 ？ 按钮旁的 ⋯ 弹层（`circle-ellipsis` 图标）：无标题节（Wrap search around / Search incrementally）、*Textual Search*（Match only whole words / Strict character equivalence / Ignore diacritic marks / Ignore width）、*Regular Expression Search*（Dot matches line separators / Anchors match lines / Unicode word boundaries / Unescape replacement text）。**9 条真实生效**：wrap、incremental、whole word、strict canonical equivalence、diacritic folding、width folding、singleline/multiline、unescape replacement。三种文本匹配用 NFD 与限定的 East Asian width fold 搜索，并把匹配 byte range 映射回原文 grapheme range；替换仍准确落在原文。仅 TR#29 Unicode word boundaries 仍禁用并说明原因。增量搜索不触碰 Find All 表 | 完成 |

**非目标（v0.2 仍不做）**：打印、AppleScript（`Help ▸ AppleScript Dictionary`，
即让别的应用驱动 CotEditor 的 scripting dictionary）、书写方向 RTL、工具栏自定义。
理由：前三者需要平台能力或框架不支持，第四者收益低于成本。Script 菜单里的 `.scpt`
文件**会**列出来并在 macOS 上交给 `osascript` 运行，但脚本里对 CotEditor 自身的
`tell` 无处可去——那是这里说的那个 dictionary。

### 8.0 大纲改用 `Tree` 组件 ✅

阶段 7.7 顺延下来的那条：大纲此前是**自己拿缩进模拟层级**的一列 `ListItem`，
既不能折叠，也没有 CotEditor 的过滤与光标跟随。本轮把它换成 gpui-kit 的
`Tree` / `TreeState`（`uniform_list` 虚拟化），并按上游 `OutlineInspectorView`
补齐整条数据通路。

**上游模型**（`OutlineInspectorView.swift`、`OutlineItem.swift`、
`OutlineExtractor.swift`、`String+Match.swift`）：大纲是一棵 `OutlineItem` 树，
每个条目带一个 `Indent`，而 `Indent` 是**两态**的 —— `.level(n)`（`title` 规则与
`heading.N` 规则）或 `.string(捕获到的空白)`（其余规则）。这个区分不是装饰：
`.string` 会把嵌套层级**清空**并把该条强制为根，所以按缩进排的键值对是一排根
节点，而 Markdown 的 `##` 是 `#` 的子节点。`NSOutlineView` 负责折叠，
`rebuildOutline` 重建、`onChange` 决定哪些新条目**默认展开**，过滤走
`abbreviatedMatchedRanges` —— 是**子序列**匹配而非子串，`gt` 能找到 "Guten Tag"。
内置的 107 条规则里 container 49 / function 33 / value 8 / heading.1–6 各 1 /
heading 2 / title 2 / mark 3 / separator 1 / 无 kind 3。

**三处改动**：

1. **`crates/subtext-app/src/outline.rs`**（1296 行，40 项测试）：从「扁平的
   `level: usize`」重写成「`Indent::{Level, String}` + `kind: Option<OutlineKind>`
   + 稳定 `id`」。新增的全是纯函数，因此都能直接测：

   | 函数 | 对应上游 |
   | --- | --- |
   | `build_tree()` | `OutlineBuildNode.build(from:)`，含 `.string` 清空层级 |
   | `filtered_tree()` | `FilteredItem.filter(_:keyPath:)`，保留通往命中的那条路径 |
   | `expandable_ids()` | `expandableIDs` |
   | `abbreviated_matched_ranges()` | `abbreviatedMatchedRanges(with:)` |
   | `entry_at_line()` | `item(at:)`，取光标所在行**之上最后一个**条目、跳过 separator |
   | `row_map()` / `highlight_segments()` | 绘制用（图标、配色、命中分段） |

   `assign_ids()` 用「kind + 标签」派生身份（上游是存 UUID 再按标签 diff），
   于是重新解析后展开状态还在。

2. **`crates/subtext-app/src/settings.rs`**：`DEFAULT_OUTLINE_FONT_SIZE`（11.0，
   即 macOS 的 `NSFont.smallSystemFontSize`）与 `outline_wraps_lines` /
   `outline_font_size` 两个持久化字段。

3. **`crates/subtext-app/src/workspace.rs`**：`Workspace` 多出一个
   `Entity<TreeState>`、一个过滤框 `Entity<InputState>`、一棵
   `Vec<FilteredNode>`、一份 `HashMap<String, OutlineRow>`（树只把 id 与标签交给
   渲染器，图标与缩进得按 id 反查）、以及展开态镜像 `HashSet<String>`。
   检查器的 body 在大纲页**不再套外层滚动** —— 虚拟化列表自己滚，两层滚动会抢滚轮。

**刷新是怎么被触发的**：上游是「谁改了谁去调 `rebuildOutline`」，SubText 反过来
——渲染时**自查是否过期**。`OutlineSource{document, syntax, 文本哈希, filter}`
记录「当前这棵树是从什么建出来的」，`outline_is_stale()` 拿它和现算的一份比；
`outline_caret_moved()` 比光标所在条目与树当前选中项。任一为真就 `cx.defer_in`
把重建推到效果周期末尾 —— 渲染里不能改 `TreeState`（`set_items` 会 `notify`，
而订阅回调不允许在发射实体的 update 里跑）。于是键入、切标签、从磁盘重读、
换语法、改过滤，五条路径都不必各自记得通知大纲。代价是每次工作区重绘要读一遍
全文（`EditorState::value()` 每次都把整条 rope 物化成 `SharedString`），所以这一遍
读被**共用**给「是否过期」与「光标是否换行」两个判断；而且只在大纲页可见时才发生
——`queue_outline_refresh()` 只从 `render_outline()` 调用。这与文稿检查器现状一致。

**展开策略**（照搬上游 `onChange`）：无过滤时 `retain` 仍存在的 id，并把**新** id
加进展开集（新条目默认展开）；有过滤时整个 `expandable_ids` 展开，否则命中项可能
藏在折叠的父节点里。

**接线**：`TreeEvent::{Expanded, Collapsed}` → 镜像展开态（`set_items` 会清空选中
但不发事件，所以镜像必须自己记）；`cx.observe(tree)` → 行被选中时 `goto_line()`
（上游 `selectItem(id:)`），并用 `outline_selected` 做双向去抖，避免「光标 → 行」
与「行 → 光标」来回弹；过滤框 `InputEvent::Change` → `cx.notify()`。Options 菜单
（`Ellipsis` 按钮 + `DropdownMenu`，锚在右上角）给出 *Text Size* 的
Bigger / Smaller / Reset to Default，字号有下限（不低于默认的 11pt，与上游
`smallerFont` 一致）。

**已知偏差（记账）**：

1. **Options 菜单的 *Wrap Lines* 只显示、不生效**。虚拟化列表的行高必须一致，
   一行折成两行会让 `uniform_list` 的定位算错。菜单项按存下的
   `outline_wraps_lines` 打勾、但禁用 —— 保留是为了让菜单读起来与上游一样，
   同时让那个字段有读取方而不是白存。
2. **点击行内任意位置即折叠/展开**，而非只有折叠控件可点 —— `Tree` 组件的
   `on_entry_click` 行为。折叠控件仍画出来显示状态。
3. **separator 画成整行中间的一根细线**。上游画一个更矮的 `Divider`，但虚拟化
   列表的行高一致，只能把线放进一个整行里。
4. **heading 的图标是 Lucide 近似**。上游用 SF Symbols 的 `N.square.fill`，
   Lucide 没有带编号的方块，所以分级 heading 用 `Hash`，无级别 heading 用
   `SquareMenu`。其余六种 kind 一一对应。
5. **空态保留了 "No outline items"**。上游此时就是一张空列表；SubText 的占位文案
   早于这棵树，留着比空着好读。过滤无结果时用上游的 "No Filter Results"。
6. **光标 → 行同步不会展开祖先**。光标移进折叠节点内部时，那一行没有可选的条目，
   于是不动 —— 上游也不展开。`TreeState::reveal_item()` 能做到，本轮没用，因为
   那会把大纲滚到用户没在看的地方。

### 8.1 分屏编辑器 ✅

上游 *View* 菜单里三条命令此前都只回一句「未实现」：*Split Editor*、*Close Split Editor*、
*Stack Editors Vertically*（三者都无快捷键），外加 *Move Focus to Next / Previous Editor*
（⌃\` / ⇧⌃\`）。

CotEditor 的实现是 `DocumentViewController`（一个 `NSSplitViewController`）：每个窗口最多
**4** 个编辑器，全部共享同一个 `NSTextStorage`，因此一处输入立刻出现在所有分屏里；
每个 `EditorTextView` 各有自己的选区、滚动位置、字体、抗锯齿、连字、主题、tab 宽度与
自动展开开关，新建分屏时从基准视图**复制**一份，并把它已经算好的语法高亮结果也拷过去，
省掉一次重新解析。`openSplitTextView` 把新分屏插在当前分屏**之后**、继承选区、把两边都
滚到该选区、把焦点交给新分屏；`closeSplitTextView` 把焦点交给**前一个**分屏，关掉第一个
时交给**最后一个**（上游用 `textViews[safe: deleteIndex - 1] ?? textViews.last!`，
在删除前的数组上取，所以关掉第 0 个时拿到的是原数组的末位）。`toggleSplitOrientation`
翻转 `splitView.isVertical` 并把结果写进 `UserDefaults.splitViewVertical`（默认 `false`，
即上下堆叠）。

SubText 的模型不同：一个窗口装多个标签页，每个 `OpenDocument` 原本只有**一个**
`Entity<EditorState>`。所以这轮先把「一个文档一个编辑器」改成「一个文档一组编辑器」：

1. **`OpenDocument` 从 `editor` 变成 `panes: Vec<Pane>` + `active_pane: usize`**，
   并给出 `editor()`（当前焦点分屏）、`editors()`（全部，按视觉顺序）、`pane_count()`、
   `active_pane()`、`is_split()`。`Pane` 把编辑器与**它自己的**订阅绑在一起，
   于是关掉一个分屏会精确地释放它那一条订阅，其余不受影响。
   原先的 `_subscriptions: Vec<Subscription>` 随之取消。
2. **文本同步**：GPUI 的每个 `EditorState` 各持一份 `Rope`，没有共享文本存储，
   所以由工作区自己把文本铺开 —— `sync_panes()`。一个分屏的 `Change` 到达订阅后，
   `on_pane_changed()` 先判断这条 `Change` 是不是「同步的回声」：如果该分屏的文本
   已经等于文档模型的文本，就直接返回。这一条判断是**唯一**的终止条件，也是整个
   同步不会来回震荡的原因。真正的改动才写回文档模型、重探行尾、清掉查找结果，
   然后把新文本**延迟**（`window.defer`）写进其余分屏 —— 与其它所有程序化写入同样的
   理由（`replace_all` 会发 `Change`，而这个函数正跑在由源分屏的 `Change` 起头的
   工作区更新里）。
3. **选区与滚动位置**：`replace_all` 会把选区重置到 `0..0` 并把滚动条拉回顶部，
   而 CotEditor 的分屏各有各的选区，不该因为别人打字就跳走。所以写之前记下
   `selected_range()` 与 `scroll_offset()`，写完立刻放回去（`set_selected_range`
   自己会做边界裁剪，文本变短也不会越界）。
4. **渲染**：`render_editor_area()`。单分屏时就是一个编辑器；多分屏时套进
   `v_resizable` / `h_resizable`（按 `split_view_vertical` 选轴），每个分屏是一个
   `resizable_panel()`，分隔条可拖动。分组用 `ElementId::NamedInteger("editor-split", 文档 id)`
   作键，于是每个文档各记各的分隔位置 —— 对应上游每个窗口各自 autosave 的 `NSSplitView`。
   每个分屏外面包一层带 id 的 `div`，挂一个 `on_mouse_down` 把它标成当前分屏并聚焦，
   这就是「点击决定命令作用于哪一半」。
5. **编辑器级设置广播**：`apply_settings()` 与 `set_theme()` 从「每个文档的编辑器」
   改成「每个文档的每个分屏」；`set_line_ending` / `change_encoding` /
   `reinterpret_encoding` / `revert` / `set_syntax` / `rehighlight` 改成遍历**当前文档
   的全部**分屏 —— 与上游那几个 `for textView in self.textViews` 循环一一对应。
   这些走 `set_value`，它不发 `Change`，所以同步通道不会被误触发。
6. **落库**：`Settings::split_view_vertical`（默认 `false`）。上游放在 `UserDefaults`
   且**没有设置界面**，SubText 同样不给开关，只由菜单项与导航栏按钮改。

**接线**：`FocusNextEditor` / `FocusPreviousEditor` / `OpenSplitTextView` /
`CloseSplitTextView` / `ToggleSplitOrientation` 从「提示未实现」改成调用真方法。

**已知偏差（记账）**：

1. **撤销栈按分屏而非按文档**。上游共享一个 `NSTextStorage`，撤销天然是文档级的；
   SubText 每个 `EditorState` 有自己的撤销栈，同步写入经 `replace_all` 记录进目标分屏的
   栈里，所以在任一分屏按 ⌘Z 都会产生一次改动、再同步回其余分屏。行为自洽，但
   「撤销是文档的」这一点不再成立。改用 `set_value` 可以避免栈里多出条目，代价是目标
   分屏的撤销历史被清空（`set_value` 会 `undo_manager.clear()`），那更糟。
2. **光标按绝对偏移保留，而不是按编辑增量平移**。共享文本存储会自动把其它视图的
   插入点往后推；SubText 是整篇替换后恢复原偏移，所以在一处插入字符时，另一分屏里
   位于其后的光标不会跟着 +1。视觉上不可见（另一分屏的光标通常不在视野里），
   但严格说与上游不同。
3. **⌃\` / ⇧⌃\` 在未分屏时退化为切换标签页**。上游此时是空操作（重新聚焦同一个编辑器）。
   SubText 的标签页就是它的窗口，而那两条键原本就是切标签页用的，改成空操作等于
   删掉一个已有功能，所以保留：分屏了就轮换分屏，没分屏就切标签页。
4. **没有 ⌃⇥ 之类的分屏快捷入口**。上游分屏只能从菜单或导航栏按钮发起，SubText 相同；
   导航栏上的 *Split Editor* / *Close Split Editor* / *Stack Editors* 三个按钮本轮未加
   （SubText 的导航栏目前只有面包屑与大纲菜单），菜单项已可用。
5. **分隔条位置不落盘**。上游 `NSSplitView` 用 autosave 记住每个窗口的分隔比例；
   SubText 的 `ResizableState` 活在窗口的 keyed state 里，同一次运行内切换标签页会保留，
   重启后回到等分。
6. **`test-support` 未启用**，分屏的 UI 无法无头驱动。可测的两条规则被抽成纯函数
   （`successor_pane()`、`cycled_pane()`）并各有测试；同步通道用一次临时冒烟验证覆盖：
   启动时强制分屏，向第 0 个分屏写入 `"hello world"`，两秒后读出两个分屏与文档模型 ——
   三者一致且文档被标脏，随后已还原该补丁。

### 8.6 选区扩展命令 ✅

上游 Select 菜单里三条命令，此前全是占位提示。本轮补齐：

1. `subtext-core::textops` 新增 `SymbolPair` 与 `range_of_enclosing_symbol_pair()`，
   用 `PairScanner` 两趟扫描复刻上游 `SymbolPairScanner`：前向找未配对的闭合符，
   后向只在前向选定的那一对上找配对的开符。候选集为 `SymbolPair::ENCLOSING`
   （`()` `{}` `[]` `<>`），与上游 `SymbolPair.braces + [.ltgt]` 一致。
   索引按 **字符** 而非字节计算（上游 `Character` 语义）。
2. 新增 `line_content_ranges()`：按上游 `String.lineContentsRanges(for:)` 的
   「逻辑行内容范围、不含行尾」语义拆分选区，行尾识别覆盖 `\n` / `\r\n` / `\r`。
3. `Workspace` 新增 `select_enclosing_symbols()` / `split_selection_by_lines()` /
   `insert_text()`；后两者用 `set_selected_range` + `add_selection` 落多光标，
   插入走 `window.defer` 以避开 Change 事件重入。
4. 接线 4 个动作：`SelectEnclosingSymbols`、`SplitSelectionByLines`、
   `InputBackSlash`（⌘¥）、`InputYenMark`（⌘Y）。

**明确不做的**：`SelectColumnUp` / `SelectColumnDown`（⇧⌃↑ / ⇧⌃↓）。上游靠 TextKit
的 layout manager 拿**视觉行**（`numberOfWrappedRows` / `lineFragmentRect`），
gpui-kit 编辑器只暴露逻辑行，无法复刻；改为提示而非假装生效。

### 8.4 颜色代码编辑 ✅

上游 `Edit Color Code`（菜单 *Format → Edit Color Code*，无快捷键）打开系统调色板
并挂一个 accessory view：一个等宽文本框放颜色代码、一个十一种记法的下拉菜单、
一个 *Insert* 按钮。选色改写文本框，在文本框里敲代码回写调色板，*Insert* 把代码
插到插入点。

SubText 没有系统调色板可挂，于是面板与 accessory 合成一个对话框：
`crates/subtext-app/src/color_sheet.rs`，用 gpui-kit 的 `ColorPicker` 顶替色轮。

1. **转换逻辑整体移植**：`subtext-core/src/colorcode.rs` 是上游 `WFColorCode`
   （MIT，作者同为 1024jp）的移植，11 种记法的**解析与格式化字符串逐字符对齐**。
   - 分量一律 `0.0..=1.0`，色相是**圈数的分数**而非角度——与 GPUI 的 `Hsla`
     同域，所以送进组件时不发生换算。
   - 识别顺序即 `ColorCodeType::ALL` 的顺序，先匹配先赢：`#ffffff` 是 `Hex`
     而不是 `HexWithAlpha`，只是因为 `Hex` 先试。
   - 148 个 CSS 关键字按上游顺序排列——顺序有语义，`#00ffff` 报 `aqua` 而不是
     靠后的 `cyan`，`#ff00ff` 报 `fuchsia` 而不是 `magenta`。
   - alpha 的写法复刻 `fractionLength(0...2)`：最多两位小数、去掉末尾零、
     **逢半进位**（Rust 的 `{:.2}` 是逢半取偶，所以先自己舍入再格式化）。
2. **面板行为对齐**：文本框用等宽字体；记法下拉分 *Hexadecimal* / *CSS* 两段
   （`SearchableVec<SelectGroup<&'static str>>`）；短十六进制或关键字无法表示该颜色时
   退回 `Hex` 并**同步移动菜单**，不让面板显示一个它没在用的记法。
3. **字母大小写保留**：上游保留打开面板时代码的大小写（`#FF6600` 写回 `#FF6600`）。
   标志位在每次编辑时从文本框内容重算。
4. **落库**：`Settings::color_code_type` 存 CotEditor 的 `colorCodeType` 原值
   （默认 `1` = `Hex`）；上一次的颜色放在 `Workspace::last_color_code_color`，
   对应上游那个会话级的共享调色板状态，不落盘。

**已知偏差（记账）**：上游的调色板是非模态浮动面板，插入时插入点可以移动；
SubText 用对话框，因此面板打开期间无法改动插入点。面板内其余行为一致。

### 8.5 按模式排序 ✅
上游 `Pattern Sort`（⇧⌘S）此前只有「升序排序」一条，且排序引擎是自造的简化版。
本轮按上游 `SortPattern` 模型整体重写：

1. `SortKey` 三变体对齐上游三个 key：
   - `EntireLine` — 整行；
   - `Column { delimiter, column }` — 分隔符 + 1-based 列号，字段做
     `trimmingCharacters(in: .whitespaces)`，字段不存在返回 `None`（排到末尾），
     分隔符经 `finder::unescape()` 展开、空串回退为 `,`；
   - `RegularExpression { pattern, ignore_case, group }` — 可选捕获组，
     `ignore_case` 用 `(?i)` 前缀实现，`validate()` 用 `captures_len() - 1` 校验组号上界。
2. `SortOptions` 四开关对齐上游：`ignores_case` / `numeric` / `keeps_first_line` /
   `descending`（默认值与上游一致：前三者为 `true/true/false`）。
   `numeric` 的 `leading_number()` 复刻 ICU 分组规则（分隔符后须恰好 3 位数字）。
3. `LogicalLine { contents, line_ending }` 保留**每行自己的行尾**，
   `join_logical_lines()` 按上游 `joined(baseLineEnding:includingTrailingLineEnding:)`
   拼回；`sort_lines()` 要求 `lines.count > 1` 且有 base line ending，否则返回空 `Edit`。
4. `span_for()` 为 sheet 的样例预览提供高亮范围。
5. 新建 `crates/subtext-app/src/sort_sheet.rs`（sheet UI）：三 key 单选 +
   各 key 的参数区 + 四个开关 + 一个样例预览（按 `span_for` 高亮三行）+ 底部按钮；
   默认停在 **Column**（与上游一致）。
6. `pattern_sort_dialog()` 用 `window.open_dialog` 挂 `SortSheet`，
   Enter 与底部 Sort 按钮都走 `submit()`。

**已知偏差（记账）**：上游 *Respect language rules* 开关用
`KeyPathComparator(\.contents, comparator: .localized)`，依赖 ICU 的 locale 感知排序；
Rust 标准库无 ICU，该开关在 sheet 里渲染为 **disabled** 并注明原因，不假装生效。

### 8.2 文件夹查找 ✅

上游 *Find ▸ Find in Folder…*（⇧⌘F）把「查找栏」换成「文件夹查找」侧栏：一个搜索框、
一个 *Search method* 下拉（Text / Regular Expression）、一个 *Case Sensitive* 开关、
一个文件范围菜单（隐藏文件、其他文件类型、编辑范围、清除范围、已存范围），
下面是进度行与按文件分组的结果树。点结果在新窗口打开命中位置。

本轮分两层落地。

1. **模型**（`subtext-core/src/folderfind.rs`，约 1830 行含测试，移植自
   `FolderFind.swift` / `Search.swift` / `FileScope.swift` / `FolderFindProgress.swift`
   / `URL+Binary.swift`）：
   - `Query { find_string, mode }`，`Mode { uses_regular_expression, ignores_case }`。
     **默认是大小写敏感**（两个标志都为 `false`），与上游 `FolderFindMode` 一致；
     `Query::searcher()` 是唯一的编译入口，空串报 `EmptyFindString`、
     正则不编译报 `InvalidRegularExpression`。
   - `Options` 七个字段对齐上游 `FolderFindOptions`：默认 `includes_other_file_types
     = false`、`includes_hidden_files = false`、`excluded_names = [".DS_Store", ".git"]`、
     `maximum_file_size = 1_000_000_000`、`maximum_match_count = 500_000`、
     `maximum_match_count_per_file = 5_000`、`file_scope = None`。
   - `Search::run(progress, cancel)` 遍历目录：读目录 → 剔除 `excluded_names`、
     隐藏项与符号链接 → 排序（**目录优先**，同类内用 `natural_compare`，
     所以 `file2` 排在 `file10` 前面）→ 递归。命中数到上限即停并置
     `has_unsearched_files`；`Cancellation` 是 `Arc<AtomicBool>`，在目录、文件、
     每行三个层级各查一次，被取消返回 `Err(Cancelled)`。
   - `Match { range, line, range_in_line }` 的 `range` 是**文档内字节偏移**，
     `range_in_line` 是**行内字节偏移**。行长超过 `MAXIMUM_LINE_LENGTH`（512）时
     以命中为中心裁窗口，命中前保留 `HEAD_PADDING`（64）字节；
     `grapheme_range` 用 `unicode-segmentation` 的 `grapheme_indices(true)` 复刻
     Foundation 的 `rangeOfComposedCharacterSequences`，保证裁剪点落在字素簇边界，
     不会把 emoji 或组合字符劈开。
   - `FileScope { conjunction, rules }` 是本轮唯一新加 `Serialize`/`Deserialize`
     的模型类型（为了落盘）：`Conjunction`（Any / All）、`Rule { target, comparison,
     value }`、`Target`（Filename / FilePath / FileExtension）、
     `Comparison`（七种，含 `MatchesRegularExpression`）。
     `validate()` 拒绝空值与不编译的正则；正则规则编译成
     `\A(?:{值}(?x)\n)\z` —— 包 `(?x)` 让模式里的空白被忽略、再用
     `\A…\z` 锚定整串，从而等价于上游 `NSRegularExpression` 的
     「整串匹配 + `allowCommentsAndWhitespace`」。
   - 二进制识别 `is_binary()` 复刻 `URL+Binary.swift`：读前 8 KiB 找 NUL，
     找不到 NUL 就按 UTF-8 解码率判定；`is_searchable_text()` 是**扩展名表**
     判定（见下面的偏差 3）。
   - 39 项测试逐条对齐上游测试名（`naturalCompare`、行裁剪、范围裁剪、
     字素边界、作用域七种比较、取消、截断、排除项、隐藏项、目录优先排序…）。

2. **面板**（`crates/subtext-app/src/folder_find.rs`，约 2000 行含测试）：
   - `FolderFindPane` 持有 `InputState`、三个开关、`FileScope` 与
     `BTreeMap<String, FileScope>`（已存范围）、`root: Option<PathBuf>`、
     `state: SearchState`、`submitted: String` 与 `generation: u64`。
     `SearchState` 四态 `Idle / Searching { progress, cancel } / Finished(Summary)
     / Failed(String)`。
   - **扫描前把能报的错都报掉**，顺序与上游一致：空串 → 回 `Idle`；
     根目录不存在或不是目录 → `Failed("The folder cannot be found.")`；
     `Query::searcher()` 失败 → 该错误的消息；`scope.validate()` 失败 → 该错误的消息。
     只有全过才起搜索，避免一个注定失败的任务先闪一下 spinner。
   - 搜索跑在 `cx.background_executor()` 上，`generation` 计数丢弃过期结果
     （用户改了查询再回车，旧任务的结果不会覆盖新结果）。进度靠
     `start_progress_ticker` 每 120 ms `cx.notify()` 一次，直到状态不再是
     `Searching` 为止 —— 上游也是定时读 `FolderFindProgress` 的快照。
   - `invalidate()`：取消在跑的任务、`generation += 1`、清结果与折叠/选中状态。
     订阅 `InputEvent::PressEnter` 起搜索，`InputEvent::Change` 且内容与
     `submitted` 不同就 `invalidate` —— 改了查询就立刻撤掉旧结果，
     与上游一致（上游把结果清空但保留搜索框内容）。
   - 结果树：每个文件一行（折叠按钮 + 标签区），标签区可点、可右键
     （*Show in Finder* / *Open in New Tab* / *Copy Path*）；展开后是匹配行，
     命中片段用 `split_display_line()` 切出 head/hit/tail 三段分别着色。
     这个函数把前导空白去掉、把命中前的部分裁到 32 字符并在切点前补 `…`，
     且回退到字节边界 —— 纯函数，所以有 5 项测试盯着它。
   - 末尾一条 `Search Limit Reached`（当 `summary.is_truncated()`），
     文件行内一条 `Only the first N matches were found.`（当 `is_truncated`），
     指标行 `N+ matches in M files`（截断时带 `+`，是下界而不是精确值）。
   - Delete / Backspace 从结果里移除选中的文件（只动 `summary.files`，
     `metrics` 不动 —— 上游如此），所以结果区要 `track_focus`。
   - 两个对话框：`FileScopeSheet`（编辑范围：conjunction 选择 + Name 行 +
     条件行，每行 target / comparison / value + 删除按钮 + *Add Condition* +
     错误行 + Delete / Cancel / Apply）与 `SavedScopesSheet`（已存范围列表，
     行内重命名 / 删除，点击进入编辑）。两者每帧从 pane 重读数据，
     提交后一律 `persist(cx)`。
   - `persist(cx)` 把四个开关 + `folder_find_scope` + `folder_find_saved_scopes`
     写回 `Workspace::settings` 并 `settings.save()`，所以关掉应用再打开，
     范围和已存范围都还在。
   - 10 项测试：5 项盯 `split_display_line()`、1 项盯指标文案、
     1 项盯范围名校验（空名、重名、原名可保留）、2 项是**接缝测试** ——
     `the_panes_options_and_predicate_drive_a_real_search` 与
     `a_scope_narrows_the_walk` 用面板算出的 `Options` 与
     `InclusionPredicate` 去跑一次真实的 `Search`，在自建自删的临时目录上断言结果。
     之所以用这种写法而不是 UI 集成测试，见下面的偏差 6。

3. **接线**：`Settings` 新增 6 个字段（`folder_find_uses_regular_expression` /
   `folder_find_ignores_case` / `folder_find_includes_hidden_files` /
   `folder_find_includes_other_file_types` / `folder_find_scope` /
   `folder_find_saved_scopes`）；`Workspace` 新增 `folder_find: Entity<FolderFindPane>`
   字段，`render_folder_find()` 从占位实现改成渲染这个 entity；
   `Workspace::active_directory()` 给面板提供默认根目录（当前文档所在目录），
   `Workspace::open_and_select(path, range)` 负责「打开文件并选中命中位置」。

**已知偏差（记账）**：

1. **偏移单位**：所有偏移是 **UTF-8 字节**而不是 UTF-16 单元。上游用
   `NSRange`（UTF-16），SubText 的编辑器本身就是字节偏移，两边各自自洽；
   跨层传递时不换算，因为换算需要把整篇文本再走一遍。
2. **编码回退**：用 `DecodedFile` 解码，回退编码（`Detection::Default`）的文件
   直接跳过，另外额外识别**无 BOM** 的 UTF-16 / UTF-32（上游靠 BOM）。
   即：能确定编码的照搜，不能确定的不猜。
3. **文件类型判定**：按**扩展名表**判定而不是 `UTType`。`UTType` 是 Apple 平台
   的机制，跨平台没有对应物。调用方可以传 `InclusionPredicate` 加宽 ——
   面板就是这么做的：它把 `SyntaxManager` 里所有语法的
   `info.file_map.extensions` 收成一个集合，于是「其他文件类型」开关一开，
   所有已知语法覆盖的扩展名都会被搜到，而不是只有硬编码的那几种。
4. **`NSRuleEditor` → 行式规则编辑器**：上游的范围编辑器是 `NSRuleEditor`
   （可嵌套的谓词构建器）。SubText 用「每行一条规则 + *Add Condition*」的平铺列表，
   表达力等价于 Any / All + 单层规则的组合，嵌套结构不支持。
5. **保存 / 管理已存范围**：上游 *Save as Named Scope…* 弹一个输入框、
   *Manage Saved Scopes…* 打开一个管理面板；SubText 把前者做成
   `FileScopeSheet` 里的内联名称字段，把后者做成 `SavedScopesSheet` 对话框。
6. **没有 `test-support`，UI 层不做无头测试**：仓库未启用 gpui-kit 的
   `test-support` feature，也没有 `#[gpui_kit::test]` 用例。与其给面板写一堆
   只能验证「结构没变」的脆弱断言，不如把**可测的部分做成纯函数**
   （`split_display_line` / `metrics_message` / `validate_scope_name`），
   再写两条**接缝测试**：用面板的公开算法算出 `Options` 与谓词，
   喂给真实的 `Search` 跑一遍临时目录。这样测的是「面板 → 核心」这条线，
   而不是「面板长什么样」。
7. ***Reveal in File Browser* 回来了**：上游结果行的右键菜单里有这一项。
   SubText 的 File Browser 重写为真浏览器后，这项重新出现：它把侧栏切到
   File Browser 并选中该文件（`Workspace::reveal_in_file_browser`）。
   之前浏览器只是最近文件列表，无可 reveal 之处，所以当时这一项被去掉。
8. **不支持跨应用拖拽**：上游可以把结果行拖到别的应用。gpui-kit 的拖放
   只在应用内，跨应用拖拽没有通道。
9. **结果开在本窗口新标签页**：上游每次命中开一个新窗口。SubText 统一走
   `Workspace::open_and_select()`，在现有窗口里新开一个标签页并选中命中范围。
   这是 SubText 全局的导航约定，不只这一处。

### 8.3 多重替换 ✅

上游 *Find ▸ Multiple Replace ▸ Manage Multiple Replace…* 打开一个浮动面板：
左边是命名规则集的侧栏，右边是一张规则表（启用勾选、查找、替换为、`RE`、`IC`、
描述六列），表下是 *Highlight All* / *Replace All* / *In Selection* / 结果行 /
高级选项按钮。

本轮把**规则表本身**完整移植，分两层：

1. **模型**（`subtext-core/src/multireplace.rs`，移植自 `MultipleReplace.swift`
   与 `MultipleReplace+TSV.swift`）：
   - `Replacement` 六字段与上游逐一对应，默认值一致（`is_enabled` 默认 `true`，
     `description` 是 `Option<String>` 而不是空串——上游用 `nil` 区分「没有描述」
     与「空描述」，这个区别决定一条规则算不算「有内容」）；
   - `Settings` 保留上游 *Advanced Find Options* 的全部八个开关。其中四个生效
     （`matchesFullWord` / `isSingleLine` / `isMultiline` / `unescapesReplacementString`），
     四个是**引擎已经做出的决定**（严格比较、忽略变音符号、忽略宽度、Unicode 词边界），
     在面板里渲染为 **disabled + 原因**，不假装可切换；
   - `replace()` 按顺序跑启用规则，每条看到上一条的输出；`find()` 则**每条都搜原文**
     再拼接——这个不对称是上游的，也是两个方法并存的原因；
   - 非法规则（查找串为空、正则不编译）**静默跳过**，`validate()` 是另一个问题，
     它连禁用的规则一起检查；
   - `unescaped_template` 覆盖 Swift 字面量的七种转义。**一处表示不同**：`\\` 在
     这里收敛成单个反斜杠，因为 `regex` 的模板引擎不像 ICU 那样消费反斜杠，
     照抄上游的中间表示会输出两个；
   - TSV 导入：每行取前两个 tab 字段、首字段为空或字段不足即丢弃。
2. **面板**（`crates/subtext-app/src/multiple_replace_sheet.rs`）：
   六列表格（表头 `Find` / `Replace With` / `RE` / `IC` / `Description`，启用列
   留空，与 storyboard 一致）、`+` / `−` 增删、`Advanced` 高级选项、
   *Highlight All* / *Replace All* / *In Selection*、结果行（`N matches` /
   `N replaced`）。每行是独立 entity，行的字段**就是**它的 `InputState`，
   所以输入时只有这一行重绘（警示图标随打随变），整表不动。

**接线**：`"ShowMultipleReplace"` → `Workspace::multiple_replace_dialog()`；
`apply_multiple_replace()` 走 `window.defer` 落文本（保留编辑器自己的撤销历史），
`highlight_multiple_replace()` 把命中范围交给查找栏的同一通道，之后
*Find Next* 可以继续在其中步进。

**已知偏差（记账）**：

1. 上游的侧栏（命名规则集、导入导出、重命名）属于 `ReplacementManager` 的职责，
   本轮不做；因此规则不落盘，只活在面板打开期间。
2. 高级选项在面板内**内联展开**（`Collapsible`）而非 popover：popover 锚在面板内的
   控件上，而面板本身是模态对话框，遮罩会吃掉打开它的那一次点击。
3. 非法规则的说明文字放在表下（红色），上游放在警示图标的 tooltip 里——
   gpui-kit 的 `.tooltip()` 只挂在组件上，普通 `div` 没有。
4. 上游的面板是窗口，靠标题栏关闭；SubText 用对话框，因此补了一个 `Done` 页脚按钮。
5. 面板打开时带一条空规则。上游可以为空（侧栏已经建好了一个定义），SubText 没有
   侧栏，空表读起来像坏了。删掉最后一条会补回一条空规则——这是上游自己的行为。
6. *Highlight All* 只报告命中数并把范围交给查找栏，不绘制高亮——与 SubText 的
   *Find All* 现状一致（编辑器目前没有搜索高亮的绘制通道）。

### 8.7 代码片段（Snippets）✅

上游的代码片段有两条独立的通路，本轮两条都做：

1. ***Text ▸ Insert Snippet* 子菜单**（`SnippetManager.swift` + `Snippet.swift`）：
   用户在设置里维护一张表，每行是「名字 / 可选语法范围 / 可选快捷键 / 插入格式」，
   格式里的 `<<<SELECTION>>>` 与 `<<<CURSOR>>>` 由文档在插入时填。
2. **文件拖放**（`FileDropItem.swift`）：另一张表，每行是「语法 / 扩展名 / 描述 /
   格式」，格式里是 11 个令牌之一，把一个拖进来的文件变成一段文本。

分五块落地：

**8.7a 片段模型**（`subtext-core/src/snippets.rs`，1060 行）
- `Snippet`（`id` / `name` / `scope` / `shortcut` / `format`）与上游字段一一对应；
- `Shortcut` 支持上游的三种拼写（`key-spec` / Cocoa 符号串 / 键盘词），
  `parse` **不做 trim**（上游也不做——多一个空格就是另一个组合）；
- `Rejection` 复刻 `Shortcut+Error.swift` 的四种拒绝，文案逐字一致；
  `Shortcut::rejection()` 的检查顺序也是上游的（Tab/Backtab/Shift-Return →
  `unsupported`；Shift+字母 → `shiftOnlyModifier`；`!is_valid` → `singleType`；
  其余交给调用方查「已被占用」）；
- `Sections` 复刻 `SnippetManager.updateMenu`：无范围片段在前、加分隔线，
  然后按范围分节；**无范围片段的快捷键若与某个范围片段相同则不显示**；
- `Variable` 是 `<<<SELECTION>>>` / `<<<CURSOR>>>` 两个令牌的名字与描述。
- **两处顺序上的坑**（都有测试盯着）：先按行首缩进给格式加缩进、再切分行；
  以及**先切分 `<<<CURSOR>>>`、后替换 `<<<SELECTION>>>`**——反过来的话，
  选中文本里恰好含有的 `<<<CURSOR>>>` 会被当成标记，把光标塞进用户选中的内容中间。
- **不移植**：上游 `insertions(for:ranges:)` 的多选区版本。SubText 的编辑器只有一个
  选区，只移植单选区形式 `Snippet::insertion`。

**8.7b 存储与菜单接线**（`crates/subtext-app/src/snippets.rs`）
片段是**用户数据**，而菜单栏与键位表都在打开任何文档之前就建好了，两者都没法预先
指名一个用户还没写出来的条目。所以 `install()` 每次重算：清空键位表、铺回内置绑定、
再加上片段自己的，最后把带子菜单的整张菜单表设回去。之所以敢这么做，是因为 GPUI
的 keymap 没有「只摘掉某几条」的能力，而两张表都不大（72 条绑定、258 个菜单项）。
- 子菜单只显示适用于当前文档语法的片段，所以 `refresh_snippets()` 在文档打开、
  关闭、切换时都会被调一次——**比较范围相等就直接返回**，因此平时是空操作；
- 设置面板改完片段列表后调 `rebuild_snippets()`，那里范围没动但条目动了；
- 手工编辑过的设置文件仍可能塞进一个与菜单冲突的快捷键，`install()` 会把它丢掉：
  片段绝不能抢走 ⌘S、⌘F 已经在应答的键。

**8.7c 插入到编辑器**（`Workspace::insert_snippet`）
按上游 `insertSnippet(_:)` 的顺序：对选中文本与选区起始行的缩进展开片段、替换选区、
把光标留在 `<<<CURSOR>>>` 处。写回走 `window.defer` + `replace`（不是 `set_value`），
所以 **⌘Z 能像撤销一次按键那样撤销一次片段插入**。

**8.7d 设置窗口的 Snippets 面板**（`crates/subtext-app/src/snippet_pane.rs` + `settings_window.rs`）
复刻 `SnippetsSettingsView.swift`：`TabView` 两个页签（Command / File Drop，
固定高 380pt → 23.75rem），各一张三列表格 + 增删按钮 + 表下高 100pt 的插入格式编辑器。
- 每行是独立 entity，行的字段**就是**它的 `InputState`，所以打字只重绘这一行；
- 格式编辑器由面板持有而非行持有（上游也是「表下单独一个编辑器」），
  只在选中行变化时重新载入，避免打字与回写互相打架；
- `SyntaxPicker` → `Button` + 下拉菜单，首项 `All`；
- `AddRemoveButton` → `+` / `−` 幽灵按钮，**`+` 插到最后一个选中行之后**并选中新项，
  `−` 删掉全部选中项，无选中时禁用；新行名字用上游的 `appendingUniqueNumber`
  （`Untitled` → `Untitled 2` → `Untitled 3`…）；
- `Insert Variable` 菜单插入令牌：Command 页签列 `SELECTION` / `CURSOR`，
  File Drop 页签按 *pathTokens* / *Text File* / *Image File* 三组列 11 个令牌；
- 快捷键录制用**可聚焦 `div` + `capture_key_down`**：`capture` 阶段先于 keymap 匹配，
  所以一个已经被菜单占用的组合（例如 ⌘S）仍能录下来，然后按上游的文案报冲突。
  Esc 取消、Delete 清空、有冲突则回滚并留在录制态——与 `ShortcutField.swift` 一致。

**8.7f 文件拖放**（`subtext-core/src/filedrop.rs` + `imagesize.rs`）
- 11 个令牌、替换顺序、匹配规则（扩展名 + 语法）都与上游一致，所以为 CotEditor 写的
  格式在这里插入同样的文本；
- `<<<FILECONTENT>>>` 与 `<<<IMAGEWIDTH>>>`/`<<<IMAGEHEIGHT>>>` **按需读取**：
  `needs_content()` / `needs_image_size()` 说不需要就不碰磁盘，与上游的懒加载一致；
- 尺寸读取是自己解文件头（PNG / GIF / JPEG / BMP / WebP 五种），因为 SubText 没有
  图像库。读不出来的格式返回 `None`，令牌原样留在文本里——上游对 ImageIO 读不了的
  图片也是这个行为。
- 没有任何条目应答的文件，插入它自己的绝对路径——这正是上游的兜底，也是纯文本
  视图本来会插入的东西。

**已知偏差（记账）**：

1. **「Multiple items selected」文案不可达**。上游在选中多行时把格式编辑器整体禁用并
   提示这句；本实现的表格是**单选**（点一行即换选中），所以只剩「未选中 → No item
   selected」这一种禁用态。要复刻多选得给表格加一个多选模型，收益不抵成本。
2. `ShortcutField` 用 `capture_key_down` 而非 `NSEvent.addLocalMonitorForEvents`。
   两者在「先于 keymap 拿到按键」这一点上等价，但前者是 GPUI 的原生机制，跨平台。
3. 片段与文件拖放列表**存进 `Settings.json`**（`snippets` / `file_drop` 两个字段），
   上游存 `UserDefaults`。字段名与形状对齐到可读的 JSON：上游把扩展名存成一个逗号
   分隔的字符串（那是 `UserDefaults` 字典的遗留），这里存字符串数组，面板里仍按
   逗号分隔的输入框呈现——因为那就是用户敲进去的样子。
4. `<<<IMAGEHEIGHT>>>` 等尺寸令牌只覆盖五种格式；上游借 ImageIO 覆盖系统认识的
   全部格式。未覆盖的格式令牌原样保留。
5. 拖放只处理应用内的 `ExternalPaths`；macOS 的 `.textClipping` 没有对应物，不特判；
   拖进来的网址在 GPUI 里就是一个 `PathBuf`，按路径文本处理而非 URL。

### 8.8 快速操作（Quick Actions / ⌘K）✅

上游的 `Command Bar`（`Panels/Command Bar/`）是一个浮在文档窗口上的无边框面板：
上面一个搜索框，下面列出查询命中的菜单命令，回车执行。SubText 保留**面板**与
**行的内容**，列表本身交给 gpui-kit 的命令面板组件——设计指南要求 command palette
自带选择 / 焦点 / 键盘 / 关闭 / 布局契约，手搓一个盒子等于把这些重做一遍。

分四块落地：

**8.8a 匹配算法进 `subtext-core`**（`subtext-core/src/matcher.rs`）
上游 `String+Match.swift` 的 `abbreviatedMatchedRanges` 是**子序列**匹配（逐字符、大小写
不敏感、只向前推进），不是子串匹配——所以 `tw` 能找到 `Tab Width`。它与大纲过滤用的
是同一套算法，阶段 8.0 已经把这套逻辑写进了 `outline.rs`，本轮把它下沉到 core 共用：
- `abbreviated_match` 同时返回命中区间、**未消费的查询余量**与分数
  （上游 `remaining` / `score` 的对应物）；
- 区间**逐字符不合并**，因为 `remaining` 的算法依赖区间条数
  （`searchString.suffix(count - ranges.count)`），合并了就错；
- 顺手把「只向前推进」写进 doctest：`"Guten Tag"` 查 `gt` 命中的是 `Guten` 里的 `t`，
  不是串里第一个 `t` 之后的那个——这不是 bug，是上游的语义。

**8.8b 生成器产出命令表**（`tools/generate_menu.py` → `menu.rs::COMMANDS`）
上游的命令列表是**运行时遍历 `NSApp.mainMenu`** 得到的，SubText 的菜单表在编译期就
生成了，所以直接把 `COMMANDS`（168 项，`path` + `action`）作为命令来源，与 `SHORTCUTS`
同源同拼写。筛选规则复刻 `ActionCommand.match(command:)`：
- 从路径的**第二段**起匹配（第一段是菜单栏自己的标题，丢掉），加上命令自身标题；
- 第一段必须命中，否则整条跳过；之后每段先吃掉前导空白再匹配，全部匹配完
  **余量必须只剩空白**，否则不算命中；
- 每段分数累加，最后按分数稳定排序（同分保留菜单顺序）。

**8.8c 命令面板视图**（`crates/subtext-app/src/command_bar.rs`）
- 面板是 `WindowKind::Floating` + `titlebar: None` + 透明背景的居中窗口，宽 500pt
  （31.25rem），高度按结果条数算——GPUI 窗口没有内容自适应，而上游的 SwiftUI 面板是
  撑开内容，所以这里用 `window.resize` 自己跟着结果走，上限 300pt（18.75rem）；
- 查询用组件自己的输入框，但**过滤关掉**（`filterable(false)`）：组件的本地过滤是
  单标签的大小写不敏感子串，表达不了「跨菜单路径的子序列」；
- 行内容按上游 `ActionCommandView` 画：类型图标 + 命中路径（命中字符加粗、段间
  chevron）+ 面包屑（未命中的路径段）+ 右侧快捷键提示；
- **空查询不匹配任何东西**——上游就是这样，面板打开时只有搜索框，没有列表；
- Esc 用 `capture_key_down` 在捕获阶段接管（组件的 Cancel 是「先清空非空查询、
  第二次才关闭」，而上游的 Esc 一次就关）；回车与点行都先关窗再执行
  （上游注释：so the action is delivered to the correct (first) responder）。

**8.8d 接线**（`workspace.rs` / `dispatch.rs` / `bridge.rs`）
- `Workspace::show_quick_actions` 开窗，已开则激活而不是再开一个；
- **`bridge` 改为按 workspace 记录它所属的文档窗口**。此前命令一律投给
  `cx.active_window()`，而设置窗口和这个面板都会拿到键盘焦点，那样 ⌘S 会投给面板。
  现在每条命令都由「用户正在编辑的那个窗口」应答。

**两处 GPUI 生命周期上的坑（都有注释盯着，别再踩）**：

1. **开窗必须 defer**。`App::open_window` 在返回前就同步跑一遍根视图的 layout 与 draw，
   而打开本面板的命令来自 `Workspace::update` 内部——此时 workspace 已被移出实体表，
   任何 `read_with` 都会 panic（`cannot read Workspace while it is already being updated`）。
   与设置窗口同一个修法：整段开窗动作包进 `cx.defer`。
2. **行的内容构建器在面板渲染过程中运行，绝不能碰面板实体**。组件的
   `CommandItem::child` 会被测量和绘制各调用一次，而两次都在 `CommandState` 的
   `Render` 之内（`measure_rows` → `render_item_with_binding`）；在实体自己的渲染里读它
   就是双重租借，直接 panic（`cannot read CommandState while it is already being
   updated`）。所以「哪一行被选中」是**以普通 `bool` 传进构建器**的，而不是回头去读面板。
   面板的选中态由 `refresh` 这个 observer 维护成一份副本——observer 跑在面板更新**之后**，
   读它是安全的。

**已知偏差（记账）**：

1. **Script 菜单还是运行时占位项**，所以表里每一条都是菜单命令。上游的第二类
   （脚本）要等 `Script` 菜单填起来才有行可画（见阶段 8.9）。
2. **面板不会在失去焦点时关闭**。上游挂在窗口失焦上；GPUI 没有窗口激活事件，
   所以这里只在 Esc、回车、点行时关闭，点面板后面的文档不会关掉它。
3. 行的**外框**（搜索框字号、行内边距与圆角、列表内缩）用组件族的几何，
   行**内容**按上游逐项对齐到加粗的命中字符。

### 8.9 运行时填充的菜单子菜单 ✅

阶段 8.8 把 `COMMANDS` 当成了完整的命令表，于是暴露出一个更早的缺口：
`menu.json` 里有 **11 个占位项**，它们在上游是**运行时**填出来的，SubText 此前只渲染成
一个置灰的死项：

| 占位项 | 上游的填充来源 | 本轮 |
| --- | --- | --- |
| `Format ▸ Line Endings` | `AppDelegate.prepareMainMenu`，`LineEnding.allCases` | ✅ 8.9a |
| `Format ▸ Syntax` | `AppDelegate.prepareMainMenu`，`SyntaxManager.settingNames` | ✅ 8.9a |
| `Format ▸ Theme` | 同上，`ThemeManager.settingNames` | ✅ 8.9a |
| `Format ▸ Text Encoding` | `AppDelegate.updateEncodingMenu`，`EncodingManager.fileEncodings` | ✅ 8.9c |
| `Text ▸ Unicode Normalizations` | `UnicodeNormalizationForm.standardForms + [nil] + modifiedForms` | ✅ 8.9b |
| `CotEditor ▸ Services` | 系统（`SystemMenuType::Services`） | ✅ 8.9a |
| `Script`（顶层） | `ScriptManager`，`~/Library/Application Scripts` | ✅ 8.9d |
| `Font ▸ Font Type`、`Writing Direction ▸ Orientation` / `Direction` | 上游是 `NSMenuItem.sectionHeader`，本表里已是置灰 `NoOp` 叶 | ✅（即上游形态） |
| `Edit ▸ Insert from iPhone or iPad` | 系统（Handoff） | ✅（即上游形态） |

8.9g 又查出**第 12 个**运行时填充点：`File ▸ Open Recent`。它不在上表里，因为它的占位形态
**不是空的**——storyboard 已经给了它一个 `Clear Menu` 子项，看着像做完了，见 §8.9g。

后果不只是「菜单里少几项」：`set_syntax` / `set_theme` / `set_encoding` /
`set_line_ending` 这些**动作已经实现**，却因为菜单里没有可点的条目而**没有入口**——
只能靠快捷键（如果那条命令有）或设置窗口间接达到。

**8.9a 统一菜单重建通道 + 三个子菜单**（`crates/subtext-app/src/menus.rs`，新文件）

- 新增 `menus.rs` 作为**唯一**的菜单重建入口，`snippets::install` 被它吸收：
  `MenuState`（当前文档的语法/换行符/编码 + 主题 + 语法表 + 主题表 + 片段）
  → `build()` → `cx.set_menus()`。`snippets.rs` 退化成「按语法分好组的片段条目 +
  快捷键绑定」两个纯函数（`items` / `bindings`）。
- **生成器不再渲染置灰叶，而是渲染空子菜单**（`tools/generate_menu.py` 的
  `RUNTIME_SUBMENUS` / `SYSTEM_MENUS`）：`MenuItem::submenu(Menu { items: vec![],
  disabled: true })` 与 `MenuItem::os_submenu("Services", SystemMenuType::Services)`。
  运行时按**名字**就地替换（`replace()` 递归找同名子菜单，找到即置 `disabled: false`）。
  名字在全表内唯一，所以不必把路径写进代码——写路径等于把 storyboard 的结构抄第二遍。
- **参数化动作**：`ChangeLineEnding { ending }` / `ChangeSyntax { name }` /
  `ChangeTheme { name }`。`actions!` 宏只能造 unit struct，带值的要手写 derive
  （与既有的 `InsertSnippet { id }` 同形）。载荷是**菜单上已经显示的那个名字**
  （换行符用缩写 `"CRLF"`，语法/主题用名字本身），`bridge.rs` 把它解析回值——用
  **位置**当载荷的话，列表上方一插入条目就会跑错命令。同时删掉 6 个
  `SetLineEnding*` 与 `SetSyntax` / `SetTheme` 这 8 个占位 unit 动作：上游只有
  `changeLineEnding(_:)` 一个选择器，参数从菜单项里读。
- **勾选态**走 `MenuItem::checked`；**没文档时**语法/换行符子菜单整片置灰
  （上游是 responder 链找不到 target，效果相同）。主题属于应用，无文档时仍可切换。
- **换行符顺序修正**：`LineEnding::ALL` 此前是 `LF, CRLF, CR, …`，而上游
  `allCases` 是 `LF, CR, CRLF, …`——菜单顺序是用户可见的，已改成上游顺序，
  并加了断言。标题也改成上游的 `"{平台} ({缩写})"`（`"Windows (CRLF)"`），
  此前 core 里那个「Line Feed」式的 `description()` 两个菜单都没用过。
- 每次文档打开/关闭/切换、以及 `set_line_ending` / `change_encoding` /
  `reinterpret_encoding` / `set_syntax` / `set_theme` 之后都会重建菜单。
  `refresh_menus` 用 `MenuSignature`（文档 + 主题）挡掉无变化的调用——一次重建是
  全表 258 项的 `App::set_menus`，而每次切标签页都会走这条路。

**已知偏差（记账）**：**NEL / LS / PS 一直列出来**。上游只显示 3 个基本换行符，
另外 3 个按住 Option 才出现（`ControlUI.OptionalMenu` 在菜单打开期间盯着修饰键）。
GPUI 的菜单 API 既没有「隐藏项」也没有修饰键状态，所以 6 个恒列——上游能选的这里
都能选，其中 3 个少按一个键。

**8.9b `Text ▸ Unicode Normalizations`**（`textops.rs` / `menus.rs`）

- core 的 `Normalization` 从 4 种补到上游的 **7 种**，并给出三个常量：
  `ALL`（上游 `CaseIterable` 顺序）、`STANDARD`（前 5）、`MODIFIED`（后 2）——
  菜单的「5 项 + 分隔符 + 2 项」直接由这三个常量铺出来，不是硬编码。
- 每个形态带 `name()`（菜单标签）、`identifier()`（动作载荷）、`from_identifier()`、
  `is_supported()`。
- **后 3 种（NFKC Case-Fold / Modified NFD / Modified NFC）当时本构建做不了**，如实标注
  （§11.8 做出了两个 HFS+ 形态，NFKC Case-Fold 由 §16 补上，七个现在全部可用）：
  - `nfkcCaseFold` = 去默认可忽略码点 → NFKC → 全量 case fold → NFC → 再去。
    「默认可忽略码点」是 `Default_Ignorable_Code_Point` 属性，「全量 case fold」是
    `CaseFolding.txt`（`ß → ss` 这种，不是 `str::to_lowercase`）。`unicode-normalization`
    0.1.25 **只有 nfd/nfkd/nfc/nfkc**，既没有 case fold 也没有这个属性。
  - `modifiedNFD` 是 `CFStringGetFileSystemRepresentation`，即 Apple 冻结的 HFS+ 表；
    `modifiedNFC` 走 `\P{Full_Composition_Exclusion}` 逐段重合成。两者都不是 Unicode
    规范化形态，是 Apple 自己的表。
  - 处理方式沿用本仓对「菜单项在、能力不在」的既有约定：**菜单照列、动作照发、
    触发时在状态栏说实话**（`Workspace::normalize_unicode` 先问 `is_supported()`），
    而不是悄悄退回一个「差不多」的结果——半规范化的文档用户分辨不出来。
    `textops::normalize` 对这三种形态返回**原样**，文档注释写明这是拒绝不是兜底。
- 动作 `NormalizeUnicode { form }` 取代 `NormalizeNfc/Nfd/Nfkc/Nfkd` 四个 unit 动作。
- 偏差：上游把每个形态的说明挂在菜单项的 `toolTip` 上（`localizedDescription`），
  GPUI 的菜单项没有 tooltip，所以那 7 段说明目前无处可放。

**8.9c `Format ▸ Text Encoding`**（`encoding.rs` / `menus.rs`）

- **注册表每个条目一个显式标识符。** 此前标识符由 codec 派生（`e.name().to_lowercase()`），
  而这个注册表里有多对条目**共用同一个 codec** —— `encoding_rs` 实现的是 WHATWG
  Encoding Standard，不是 Apple 的 codec 集合：`BIG5` 同时是 "Traditional Chinese (Big 5)"
  与 "Traditional Chinese (Big 5 HKSCS)"，`SHIFT_JIS` 同时是两条日文 Shift JIS，
  `WINDOWS_1252` 同时是 "Western (ISO Latin 1)" 与 "Western (Windows Latin 1)"……
  派生出来的标识符重复，于是菜单项无法区分彼此：两项跑同一条命令，勾选同时落在两项上。
  现在 id 由条目自带，`identifier()` 返回它；`from_identifier()` 先按 id 精确匹配，
  再退回 WHATWG label —— 老设置文件里的拼写仍然解析到**同一个 codec**（不是同一条目，
  重复的那些做不到，也没有必要）。条目名与分组的逐条对齐见 §8.9f。
- **`FileEncoding { encoding, with_utf8_bom }`**，上游的模型。BOM 是**文件**的属性而不是
  UTF-8 的属性，所以它不能做成一条与 codec 并列的注册表条目 —— 那会让注册表声称有两种
  编码而其实只有一种。原先那条 `"Unicode (UTF-8 with BOM)" => UTF_8` 是**死条目**
  （标识符与 UTF-8 相同，`from_identifier` 永远解析不到它），已删除，改由
  `FileEncoding::utf8_with_bom()` 表示。名字按上游的拼法：`"Unicode (UTF-8) with BOM"`
  （上游是 `"\(localizedName) with BOM"`；此前写的是 `"Unicode (UTF-8 with BOM)"`）。
- **`TextEncoding::bom()`**：四种宽 Unicode 形式**带 mark 写出**。此前 `change_encoding`
  一律传 `Bom::None`，选 UTF-16LE 会写出一个字节序无法判定的文件。
- **注册表按上游的分组切。** `MENU_GROUPS` 是表，`ALL` 由它展平（`LazyLock`），两者
  不可能漂移。分组是用户可见的（组间有分隔符），所以照搬上游默认列表的 10 组顺序；
  每组上方注明上游那一组有什么、`encoding_rs` 缺哪几条。
- **子菜单按 `AppDelegate.updateEncodingMenu` 铺**：文档当前编码不在列表里时提到最前 +
  一个分隔符；然后是列表（组间分隔符）；末尾恒为分隔符 + `Customize Encodings List…`。
  "Unicode (UTF-8) with BOM" 紧跟在 UTF-8 之后，因为上游是在
  `EncodingManager.fileEncodings(from:)` 里 `flatMap` 插进去的 —— 这两项永远成对。
- **勾选态是「对」而不是 codec**：带 mark 的 UTF-8 文档勾在 *with BOM* 那一项上，
  与上游 `Document.validateUserInterfaceItem` 比较 `FileEncoding` 一致。`DocumentState`
  与 `MenuSignature` 随之携带 `FileEncoding`。
- 动作 **`ChangeEncoding { identifier }`** 取代 `SetEncoding` / `ReinterpretEncoding`
  两个死占位（storyboard 里没有这两项，它们没有任何入口）。新增 `CustomizeEncodings`
  接上游的 `showEncodingsListEditor`：打开设置窗口的 Format 面板，并在状态栏说明列表是固定的。
- 「当前编码不在列表里则提到最前」这条分支在 SubText **走不到**——列表就是注册表，
  任何文档的编码都在里面。保留它是因为那是上游的行为，且列表一旦可编辑它就得在；
  为此把条目构造拆成 `encoding_items(groups, current)` 纯函数，由测试驱动这条分支。
- 偏差：上游把每个编码的 IANA charset 名等信息挂在菜单项的 `toolTip` 上，GPUI 的菜单项
  没有 tooltip，与 8.9b 同样无处可放。

**当时的偏差（已被 §8.9f 收掉）**：ISO Latin 1–10 这一组当时仍是近似 —— `encoding_rs` 没有
ISO 8859-1、也没有 ISO 8859-9，编码标准把这两个 label 解析到 Windows 代码页，所以
"Western (ISO Latin 1)" 实际以 windows-1252 解、"Turkish (ISO Latin 5)" 实际以 windows-1254 解。
两者都是超集，名字与实现却是两回事。§8.9f 把整张表与上游默认列表逐条对齐时确认了这仍是
**唯一可行的选择**（实现一张自己的 ISO 8859-1/9 表会让可编码字符集变窄），于是保留并记账。

**8.9d `Script` 菜单**（`subtext-core/src/scripts.rs`、`subtext-app/src/scripts.rs`）

- **目录落点**。上游问 `URL(for: .applicationScriptsDirectory, in: .userDomainMask)`，
  即 `~/Library/Application Scripts/<bundle id>`。这个目录由系统为**沙箱应用**建好，
  而 SubText 不是沙箱应用，macOS 之外的平台更没有这个目录，所以 `resources::script_directory()`
  在 macOS 上照抄上游路径（`BUNDLE_ID = "com.subtext.SubText"`，它只用来把一家应用的脚本
  与另一家的分开），其余平台退回 `config_directory()/Scripts`。
- **能力接缝是 `ScriptKind::is_available()`，不是扩展名。** AppleScript 要 Apple event 运行时，
  非 macOS 上为 `false`，`scan` 因此**不把 `.applescript`/`.scpt`/`.scptd` 列进菜单**——
  列出来再点失败，是把平台差异甩给用户。Windows 上还有第二处：它不读 shebang，所以
  `Script::launch()` 按扩展名给解释器（`sh`/`pl`/`php`/`rb`/`py`/`js`/`awk`/`swift`），
  其余平台一律 `Launch::File`，由内核按 shebang 执行。
- **跨平台照搬的部分**：目录扫描规则（跳过 `.` 与 `_` 前缀、按文件名排序、`^\d+\)` 前缀只去前缀
  不去空格、名为 `-` 的文件变分隔符、子目录变子菜单、`.scptd` 先问是不是脚本再问是不是目录）、
  末尾恒为 `[分隔符, "Open Scripts Folder"]`、脚本扩展名里的快捷键（`Clean.@s.sh` → ⌘S）、
  `%%%{CotEditorXInput=…}%%%` / `%%%{CotEditorXOutput=…}%%%` 协议与七种输出目标、
  以及 `applyShortcuts()` 的**语法优先**。
- **`applyShortcuts()` 的优先顺序复刻时踩到过。** 上游先给「与当前文档语法同名的子菜单」里的
  脚本派键，再给其余；但**没有**这个同名子菜单时用的是 `recursively: false`，只先派顶层那批，
  子菜单里的脚本并不因此获得优先。第一版实现写成了「各子菜单各自保留同一键」，
  被 `the_folder_named_after_the_syntax_gets_the_keys_first` 揪出来。
- **`NSFilePresenter` 换成轮询。** 上游盯目录变化重算菜单，GPUI 没有对应的文件观察者。
  `Workspace` 每 2 秒（`SCRIPT_POLL`）`scripts::scan()` 一次，与 `MenuSignature` 比对，
  不同才重建——用户往文件夹里丢一个脚本，菜单两秒内自己长出来。探针实测
  `step 0: 1 scripts` → `step 1: 2 scripts`。
- **脚本在主线程起、进程在后台跑、结果回来再落。** `run_script` 先查脚本列表（命令按路径找脚本，
  路径必须对着同一份列表解析）、读源码、解 token、取输入（选区 / 当前行 / 全文）与文档路径，
  再把进程交给后台执行器——`execute` 会阻塞到子进程退出，界面线程不能等——回来后由
  `finish_script` 落结果。`OutputType::range` 给出七种目标各自的区间：`Pasteboard` 走剪贴板、
  `NewDocument` 建新文档（**空输出不建**，否则一个什么也没干的脚本会留下一个空标签页），
  其余在 `window.defer` 里 `set_selected_range` + `replace` + 把光标停在插入文本之后——
  与代码片段同一条理由，`replace` 会发 `Change`。
- **偏差：没有修饰键行为。** 上游普通点击运行脚本、Option 点击在编辑器里打开、Option+Shift
  在 Finder 里显示。GPUI 的菜单项不带修饰键状态，所以点击**恒为运行**。脚本文件夹本身与
  *Open Scripts Folder* 两条入口不受影响。
- **偏差：没有 tooltip。** 上游给每个脚本项挂 `"Option-click to open script in editor."`，
  GPUI 的菜单项没有 tooltip，与 8.9b、8.9c 同样无处可放。
- **偏差：`tell application "CotEditor"` 无处可去。** AppleScript 在 macOS 上交给 `osascript`
  跑，但上游的示例脚本里有靠 CotEditor 自己的 scripting dictionary 驱动的，那需要 SubText
  反过来暴露一个 dictionary，不在本阶段范围内。
- **未实现：事件脚本。** 上游的 `CotEditorHandlers`（`documentOpened` / `documentSaved`）
  让脚本在文档打开或保存时自动跑。GPUI 侧没有对应钩子，本阶段不做。
- **比上游多说一句**：脚本非零退出但 stderr 为空时，上游看着像成功了（它只看 stderr），
  SubText 在状态栏说明失败。**另有一条实测得来的约束**：两个 token 必须写在脚本的**注释**里
  ——裸写一行 `%%%{CotEditorXInput=AllText}%%%` 会被 `/bin/sh` 当命令执行并报
  `fg: no job control`。上游的示例脚本本来就是注释形式，但文档里没写这件事。
- `Open Scripts Folder` 会先 `create_dir_all`：上游是沙箱应用，系统已把目录建好；SubText 不是，
  非 macOS 上这个目录根本不存在，而它又是唯一能把脚本放进菜单的入口。

**8.9e 让 Quick Actions 看到运行时条目**（`menus.rs` / `command_bar.rs` / `bridge.rs`）

- **上游的列表不是表，是菜单栏。** `CommandBarWindowController.showWindow` 在面板出现前
  取 `NSApp.actionCommands`，那是把**实时主菜单**摊平：子菜单递归进去、把父标题插到每条
  子孙路径前面，叶子只在 `isEnabled && !isHidden` 时入选，另有两个 selector 被列在
  `unsupportedActions` 里排除。所以上游能搜到 `Format ▸ Syntax ▸ Swift`——那条目在那时
  才存在。SubText 此前搜的是 `menu::COMMANDS`，一张编译期从 storyboard 导出的表，
  永远不可能有它。
- **改为读菜单栏**：`menus::commands(&state)` 把 `build(state)` 的结果按上游的规则摊平。
  面板打开时取一次（`show_quick_actions` 里 `menus::commands(&self.menu_state())`），
  与上游在 `showWindow` 里取一次同理。探针实测 316 条，其中 168 条来自表、其余是运行时的。
- **三条上游的入选规则都复刻了**：子菜单标题进路径；`disabled` 的叶子不入选
  （所以没有文档时 `Format ▸ Syntax`、`Line Endings`、`Text Encoding` 一条都不在，
  而 `Customize Encodings List…` 在——它不是改编码的入口；snippet 的分组标题是
  `disabled` 的，作为标签也不入选）；以及 **`View ▸ Show Quick Actions…` 被排除**——
  在搜索框里搜打开搜索框的命令是个环，上游正是为此把它列进 `unsupportedActions`。
  顺带修掉一处既有偏差：此前那条命令是能被 ⌘K 搜到的。
- **`Workspace::perform` 按动作运行，不按名字。** 运行时条目的动作携带它代表的值
  （语法名、主题名、编码标识符、规范化形式、snippet id、脚本路径），没有名字可查。
  `bridge::perform` 是唯一同时懂两套词汇的地方，`Workspace::perform` 先问它，
  不是它才退回按名字分发（名字取 `Action::name()` 的最后一段，即 `menu.json` 里那一个）。
  `bridge.rs` 里原先七个手写的 `cx.on_action` 收成 `bind_runtime_actions!` 一张表 +
  `perform` 一个函数，菜单点击与面板走同一条路。
- **为什么不是 `window.dispatch_action`。** 那会把动作交给全局 handler，而
  `bridge::run` 从注册表里挑 workspace（最旧的先赢）——面板是从哪个窗口开的就是哪个窗口，
  多窗口时两者不是一回事。上游 `ActionCommand.perform()` 走的是**该窗口**的响应链，
  所以命令必须留在它来的那个窗口里，这正是面板已经持有 `WeakEntity<Workspace>` 的原因。
- **两种字形。** 上游命令画 `filemenu.and.selection`、脚本画 AppleScript 字形；
  组件库里最近的一对是 `SquareMenu` 与 `SquareTerminal`，同一个方框，两行文字起点对齐。
  `CommandKind` 由动作是不是 `RunScript` 决定。
- **快捷键统一到上游的写法。** 生成的 `keymap::SHORTCUTS` 第 2 列把和弦写成 `"⌘S"`、
  Control 写成 `⌃`；而上游 `Shortcut.symbol`（`Packages/MacUI/Sources/Shortcut/Shortcut.swift`）
  是 `(modifierSymbols + [keyEquivalentSymbol]).joined(separator: .thinSpace)`，且
  `ModifierKey.symbol` 的 Control 是 `"^"`。也就是说 `Shortcut::symbol()` 才是忠实的，
  那一列不是。同一个列表不能有两种拼法，所以每一行都过 `Shortcut::symbol()`。
  **不读那一列的显示形式**：它把键一律写成大写（菜单就是这么显示的），
  所以大写字母说明不了 Shift，读回来会凭空多一个 ⇧——`Shortcut::parse("⌘S")` 就是这个坑。
  改成读**修饰键列 + 键列**（`row_shortcut`），两者无歧义。
- **偏差（记账）**：面板的宽度、行高、列表内边距仍是组件族的（设计指南要求面板如此），
  行内容照上游，粗体命中位置一致。上游在面板失去 key window 时关闭，GPUI 没有对应的
  窗口激活事件，仍只按 Esc / Enter / 点行关闭。
- **`menu::COMMANDS` 的角色变了。** 它不再是命令的来源，只剩编译期记录 + 测试用
  （`the_live_bar_agrees_with_the_generated_table` 把它和实时菜单栏逐条对起来）。
  生成器里那段「GPUI 读不回菜单，所以面板读这张表」的说明已经过时——面板不是去**读**
  已安装的菜单，而是把同一根菜单栏**重建**一遍再走，不需要平台支持。生成器的注释已改，
  `menu.rs` 重新生成（`keymap.rs` 未变，两次生成 sha256 一致）。

**8.9f 编码注册表与上游默认列表逐条对齐**（`encoding.rs` / `menus.rs` / `settings_window.rs`）

8.9c 只修了会被菜单直接暴露的错（ISO Latin 5–10 的 codec、Latin 2/4 的名字）。这一节把
上游 `DefaultSettings+Encodings.swift` 的默认列表**逐条**过一遍，改掉能改的、合并掉重复的、
把该如实记账的记清楚。

**先把名字的事实拿准，再动手。** 上游那份列表里每一条都挂着一条注释，看起来就是
`String.localizedName(of:)` 的结果；但注释是手抄的，第 109 行把 `UTF32LE` 写成了
「Unicode (UTF-16LE)」。所以没有照抄注释，而是用系统 SDK 写了个小程序把 60 条的
`CFStringConvertEncodingToIANACharSetName` / `localizedNameOfStringEncoding` **实测**了一遍。
实测推翻了两处：

- `GB_18030_2000` 的注释写「Chinese (GB18030)」，Foundation 实际是 **「Chinese (GB 18030)」**
  （带空格）——SubText 原来的名字本来就是对的，不动。
- 反过来，`ISO_2022_JP` 是「Japanese (ISO 2022-JP)」（无连字符）、`EUC_JP` 是
  「Japanese (EUC)」、`EUC_KR` 是「Korean (EUC)」、`dosThai` 是「Thai (Windows, DOS)」、
  `KOI8_U` 是「Ukrainian (KOI8-U)」（不是 Cyrillic）、`windowsLatin5` 是
  「Turkish (Windows Latin 5)」——这些原来都写错了。

**60 条的去向：38 条进菜单，22 条如实缺席，另有 6 条从菜单降级、1 条补进降级层。**

| 上游组 | 上游条目 | 处置 | 说明 |
| --- | --- | --- | --- |
| Unicode | Unicode (UTF-8) | ✅ 照搬 | |
| Japanese | Japanese (Shift JIS) | ≈ 近似 | codec 是 cp932（Windows-31J），JIS X 0208 Shift JIS 的超集 |
| Japanese | Japanese (EUC) | 🔤 改名 | 原「Japanese (EUC-JP)」 |
| Japanese | Japanese (Windows, DOS) | ❌ 缺席 | cp932，就是上一条的 codec；同一 codec 第二个名字只加菜单项、不加能力 |
| Japanese | Japanese (Shift JIS X0213) | ≈ 近似 | 同上 codec，没有 JIS X 0213 plane 2 |
| Japanese | Japanese (Mac OS) | ❌ 缺席 | `encoding_rs` 没有任何 Mac 日文 codec |
| Japanese | Japanese (ISO 2022-JP) | 🔤 改名 | 原「Japanese (ISO-2022-JP)」 |
| Western | Western (Mac OS Roman) | ✅ 照搬 | |
| Western | Western (Windows Latin 1) | ✅ 照搬 | |
| Chinese | Chinese (GB 18030) | ✅ 照搬 | 注释写成 GB18030，实测带空格，SubText 原本就对 |
| Chinese | Traditional Chinese (Big 5 HKSCS) | 🔤 改名 + ≈ | 原「Chinese (Big5-HKSCS)」；WHATWG Big 5 表含 HKSCS，但映射到真实码点而非 PUA |
| Chinese | Traditional Chinese (Big 5-E) | ❌ 缺席 | Big 5-E 的扩展也在 WHATWG Big 5 表里，同上 |
| Chinese | Traditional Chinese (Big 5) | 🔤 改名 | 原「Chinese (Big5)」 |
| Chinese | Traditional Chinese (Mac OS) | ❌ 缺席 | 无 Mac 中文 codec |
| Chinese | Simplified Chinese (Mac OS) | ❌ 缺席 | 同上 |
| Chinese | Traditional Chinese (EUC) | ❌ 缺席 | 无 EUC-TW codec |
| Chinese | Simplified Chinese (GB 2312) | 🔤 改名 + ≈ | 原「Chinese (GB 2312)」；codec 是 GBK（超集） |
| Chinese | Traditional Chinese (Windows, DOS) | ❌ 缺席 | cp950，就是 Big 5 那条的 codec |
| Chinese | Simplified Chinese (Windows, DOS) | ❌ 缺席 | cp936，就是 GB 2312 那条的 codec |
| Korean | Korean (Mac OS) | ❌ 缺席 | 无 Mac 韩文 codec |
| Korean | Korean (EUC) | 🔤 改名 + ≈ | 原「Korean (EUC-KR)」；codec 实为 cp949 |
| Korean | Korean (Windows, DOS) | ❌ 缺席 | cp949，就是上一条的 codec |
| Thai | Thai (Windows, DOS) | 🔤 改名 | 原「Thai (Windows)」 |
| Thai | Thai (ISO 8859-11) | ≈ 近似 | codec 是 windows-874，只差 `0x80`–`0x9F` |
| Arabic | Arabic (Mac OS) | ❌ 缺席 | 无 Mac 阿拉伯文 codec |
| Arabic | Arabic (ISO 8859-6) | ✅ 照搬 | |
| Arabic | Arabic (Windows) | ✅ 照搬 | |
| Greek | Greek (Mac OS) | ❌ 缺席 | 无 Mac 希腊文 codec |
| Greek | Greek (ISO 8859-7) | ✅ 照搬 | |
| Greek | Greek (Windows) | ✅ 照搬 | |
| Hebrew | Hebrew (Mac OS) | ❌ 缺席 | 无 Mac 希伯来文 codec |
| Hebrew | Hebrew (ISO 8859-8) | ✅ 照搬 | |
| Hebrew | Hebrew (Windows) | ✅ 照搬 | |
| Cyrillic | Cyrillic (Mac OS) | ❌ 缺席 | **见下方「Mac Cyrillic 的坑」** |
| Cyrillic | Cyrillic (ISO 8859-5) | ✅ 照搬 | |
| Cyrillic | Cyrillic (Windows) | ✅ 照搬 | |
| Cyrillic | Russian (DOS) | ➕ 新补 | cp866，`encoding_rs` 有 `IBM866`，此前漏了 |
| 杂项组 | Central European (Mac OS) | ❌ 缺席 | 无 Mac 中欧 codec |
| 杂项组 | Turkish (Mac OS) | ❌ 缺席 | 无 Mac 土耳其文 codec |
| 杂项组 | Icelandic (Mac OS) | ❌ 缺席 | 无 Mac 冰岛文 codec |
| ISO Latin | Western (ISO Latin 1) | ≈ 近似 | 编码标准把 label 解析到 windows-1252 |
| ISO Latin | Central European (ISO Latin 2) | ✅ 照搬 | |
| ISO Latin | Western (ISO Latin 3) | ✅ 照搬 | |
| ISO Latin | Central European (ISO Latin 4) | ✅ 照搬 | |
| ISO Latin | Turkish (ISO Latin 5) | ≈ 近似 | label 解析到 windows-1254 |
| ISO Latin | Nordic (ISO Latin 6) | ✅ 照搬 | |
| ISO Latin | Baltic (ISO Latin 7) | ✅ 照搬 | |
| ISO Latin | Celtic (ISO Latin 8) | ✅ 照搬 | |
| ISO Latin | Western (ISO Latin 9) | ✅ 照搬 | |
| ISO Latin | Romanian (ISO Latin 10) | ✅ 照搬 | |
| 中欧 Windows | Latin-US (DOS) | ❌ 缺席 | cp437，`encoding_rs` 没有 |
| 中欧 Windows | Central European (Windows Latin 2) | 🔤 改名 + 合并 | 原「Western (Windows Latin 2)」与「Central European (Windows)」两条同 codec，合并成这一条 |
| 中欧 Windows | Western (NextStep) | ❌ 缺席 | NextStep Latin 无 codec |
| 中欧 Windows | Western (ASCII) | ❌ 缺席 | 无 ASCII codec；`encoding_rs` 的 `ascii` label 解析到 windows-1252，那会接受 ASCII 该拒绝的字节 |
| Unicode | Unicode (UTF-16) | ✅ 照搬（§17） | 「BOM 决定字节序」：写出带本机字节序的标记 |
| Unicode | Unicode (UTF-16BE) | 🔤 改名 | 原「Unicode (UTF-16 Big-Endian)」 |
| Unicode | Unicode (UTF-16LE) | 🔤 改名 | 原「Unicode (UTF-16 Little-Endian)」 |
| Unicode | Unicode (UTF-32) | ✅ 照搬（§17） | 同 UTF-16 |
| Unicode | Unicode (UTF-32BE) | 🔤 改名 | 原「Unicode (UTF-32 Big-Endian)」 |
| Unicode | Unicode (UTF-32LE) | 🔤 改名 | 原「Unicode (UTF-32 Little-Endian)」 |

**Mac Cyrillic 的坑（一条值得单独记的发现）。** 上游列的是 `macCyrillic`，Foundation 给它的
IANA 名就是 `x-mac-cyrillic`，而 `encoding_rs` 的 `X_MAC_CYRILLIC` 正带着这个名字——看起来是
完美对应。但 `encoding_rs` 自己的文档写着「This is the MacUkrainian encoding from Mac OS
Classic... This encoding matches the Windows code page 10017」，而 Apple 的 `macCyrillic`
是 cp10007、`macUkrainian` 是 cp10017（Foundation 名「Cyrillic (Mac OS Ukrainian)」）。
也就是说 WHATWG 的 `x-mac-cyrillic` 用的是**乌克兰文**那张表，却挂着西里尔文的名字。
把这条 codec 命名为「Cyrillic (Mac OS)」会犯「名字说一张表、解码用另一张表」的错，
所以：菜单里**如实缺席**，codec 以 Foundation 给它的真名「Cyrillic (Mac OS Ukrainian)」
放进降级层。这是实测 + 读 crate 文档才发现的，不是能从上游源码推出来的。

**缺的两条宽 Unicode。** 上游的 Unicode 组是 6 条：`UTF-16`、两个字节序、`UTF-32`、两个字节序。
`UTF-16` / `UTF-32` 的意思是「让 BOM 决定字节序」。SubText 的 `FileEncoding` 恰恰相反——
它把字节序做成显式的（`utf-16le` / `utf-16be`），`Bom` 是**文件**的属性。要支持
「未指定字节序」就得先决定写出时用哪个字节序，而上游是从 Foundation 继承的（跟平台原生
字节序走，不跨平台可复现）。所以这两条如实缺席，留给「`FileEncoding` 支持未指定字节序」
这个独立缺口，不在这里猜一个定义。

**降级层 `UNLISTED`：SubText 认得、但菜单不列。** 上游的编码列表是
`String.availableStringEncodings` 的**子集**（设置面板可以从全集里加，默认列表是精选的 60 条）。
SubText 之前把这两层混成一层，于是菜单里多了 6 条上游默认列表没有的。现在拆开：

- `MENU_GROUPS` = 菜单，38 条，与上游默认列表能覆盖的部分逐条对齐；
- `UNLISTED` = 7 条，`AVAILABLE` = 两者相接 = 45 条；
- `from_identifier` 搜 `AVAILABLE`，菜单 / 探测器 / 设置选择器一律用 `MENU`——
  与上游一致（它的 `fileEncodingCandidates` 和编码列表编辑器都基于列表本身）。

降级的 6 条：`Cyrillic (KOI8-R)`、`Ukrainian (KOI8-U)`、`Turkish (Windows Latin 5)`、
`Baltic (Windows)`、`Vietnamese (Windows)`、`Chinese (GBK)`；第 7 条是上面那个
`Cyrillic (Mac OS Ukrainian)`。**不删它们**的理由有两条：老设置文件里的拼写还能解析
（`koi8-r` 这些是 `id`），以及缺口表里那个「列表编辑器」将来要有东西可加。

**合并掉 4 对重复条目。** 上游把 windows-1250 只列一次，SubText 列了两次；ISO 8859-2、
8859-4、8859-9 也各有一条在两组里各出现一次。合并后：`windows-latin-2` 与
`iso-8859-2` / `iso-8859-4` / `iso-8859-9` 这四个旧 id 仍要能解析，前三个是 WHATWG label
（回落就能找到同 codec 的存活条目），只有 `windows-latin-2` 不是 label，进了
`LEGACY_IDENTIFIERS` 别名表。有一个测试专门盯这四个。

**顺带修掉一处自己引入的回退。** 设置窗口的「默认编码」选择器此前用 `ALL`（现在叫 `MENU`）
填选项，降级之后如果用户的设置里存着 `koi8-r`，选择器会显示空白（文档仍能按它解码）。
按编码菜单既有的「当前值不在列表则提到最前」规则补上：不在列表时把当前值插到选项最前。

**验收方式是把对账写成测试。** `UPSTREAM_DEFAULT_LIST`（60 条）与 `UPSTREAM_LISTED`（38 条）
两张常量表进测试模块，断言：60 = 38 + 22、`MENU` 的名字序列**恰好**等于 `UPSTREAM_LISTED`、
`UPSTREAM_LISTED` 是 `UPSTREAM_DEFAULT_LIST` 的子序列、22 条缺席的**不在** `AVAILABLE` 里、
降级层恰好是那 7 条 id。于是任何一次改名、增删、或「把缺席的悄悄加回来」都会让测试红。
命名与上游不一致这件事从「靠人记得」变成了「编译期+运行期都拦得住」。

**残余近似（记账）**：40 条里有 5 条是超集近似 —— 两条 Shift JIS → cp932、
GB 2312 → GBK、Korean (EUC) → cp949、Big 5 HKSCS → WHATWG Big 5（HKSCS 映射到真实码点）。
都是「解码不会漏、只会多接受几个字节序列」的方向，名字与实现不一致这点在缺口表里。
另外三条（ISO Latin 1 / Latin 5 / Thai 8859-11）原本也在这里，§19 用自带的严格表
换掉了它们的 Windows code page 替身。

**8.9g File ▸ Open Recent 的最近文档列表**（`menus.rs` / `bridge.rs` / `workspace.rs` / `actions.rs`）

上面那张表里没有这一条，因为它不属于「空子菜单」：`menu.json` 里 `File ▸ Open Recent`
**有**一个子项——storyboard 写下的 `Clear Menu`。它看着是完整的，所以这轮做「死菜单命令」
审计时才发现真相：上游的 `Open Recent` 子菜单在 storyboard 里标着
`systemMenu="recentDocuments"`，那是 AppKit 的钩子，`NSDocumentController` 会在
`Clear Menu` **之上**逐条插入最近文档。SubText 既没有这个钩子、也没有任何运行时填充，
于是这个子菜单永远只有一项。

审计的产物还有两个**死动作**：`actions::file::OpenRecent` 与 `actions::help::ReleaseNotes`
——声明了动作类型、写了 bridge 映射、写了 dispatch 臂，**却没有任何菜单项、快捷键或命令表
条目能触发它们**。查上游：`openRecent:` / `releaseNotes:` 这两个 selector **不存在**
（Help ▸ Release Notes 用的是 `openHelpAnchor:`，File ▸ Open Recent 是个容器），
所以它们不是「上游有、SubText 缺」，而是凭空声明的。已删除。

顺带把 FEATURE-MATRIX 里两个手抄的数字换成实测的：上游 storyboard 有 **170 个
`<action>` 元素、去重后 155 个 selector**（原记 153），`actions.rs` 里 **176 个类型化动作**
（168 个单元动作 + 8 个带载荷的动作；原记 182）。`actions.rs` 的模块注释也一并改了口径，
并写明「一个 selector 可以对应多个动作、也可以有一个动作不被任何 selector 触及，
但不能有一个动作没人能触发」——这正是这轮审计的判据。

实现：

- 新动作 `file::OpenRecentDocument { path }`，与 `RunScript` / `ChangeLineEnding` 同形：
  GPUI 的菜单项带的是动作而不是 target + tag，所以路径随动作走。用**路径**而不是位置——
  打开一个文档就会重排整个列表，按位置跑会开错文件。
- `menus.rs` 新增 `OPEN_RECENT_MENU` 与 `recent_documents(state)`：最近文档（最多
  `RECENT_DOCUMENT_LIMIT` 条）+ 分隔符 + `Clear Menu`。分隔符只在上面有内容时才加，
  与上游同形（空历史时子菜单就是 `Clear Menu` 一项，没有横线压在上面）。
- `MenuState` / `MenuSignature` 都带上这份列表，于是「打开文档」
  （`open_path` → `note_recent` → `push_document` → `refresh_menus`）与
  「Clear Menu」（`clear_recent` 现在也调 `refresh_menus`）都会重建菜单栏，
  而其余时刻被签名比较挡掉。
- `bridge::perform` 增一条分支（按路径 `open_path`），`bind_runtime_actions!` 增该动作。

两处细节是上游的行为，都是**实测**得来的，不是从源码推的：

| 行为 | 实测方式 | 结果 |
| --- | --- | --- |
| 菜单最多列 10 条 | `clang -framework Cocoa` 探针读 `NSDocumentController.maximumRecentDocumentCount` | `10`；CotEditor 不覆盖它。设置文件仍存 20 条（侧栏是可滚动的列表，菜单不是） |
| 没有最近文档时 `Clear Menu` 置灰 | 同一探针调 `validateUserInterfaceItem:`，自造一个实现 `NSValidatedUserInterfaceItem` 的对象当菜单项 | 空列表时 `clearRecentDocuments:` 返回 `NO`，有文档时返回 `YES` |

置灰这件事有第二个后果，也是上游的：Quick Actions 的列表来自**实时菜单栏**的遍历，
而遍历跳过禁用项——所以空历史时 `File > Open Recent > Clear Menu` 不在 ⌘K 里。
SubText 的 `menus::commands` 里 `walk` 跳过 `disabled` 正是同一条规则。
`the_live_bar_agrees_with_the_generated_table` 因此要给状态一个最近文档才成立
（storyboard 无条件写下 `Clear Menu`，而它在实时菜单里出现与否是个**状态**），
空历史那一侧由 `an_empty_history_leaves_just_the_clear_item_and_greys_it_out` 从反面盯着。

**条目标题用的是文件名**，侧栏的最近文件行用的也是 `file_name()`。AppKit 在那里写什么是
它自己的渲染，这个构建读不到；「最近文档」的名字就是文件名，而路径是菜单放不下的第二行。
这点如实记在缺口表里，没有假装与 AppKit 一致。

验收：6 条新测试（历史在前 + 分隔符 + `Clear Menu` 收尾；空历史只剩置灰的 `Clear Menu`
且不在 ⌘K 里；14 条只列 10 条；每条携带自己的路径；无文件名的路径按路径列出；
签名跟着列表走）。全工作区 **504** 项测试全绿（498 → 504），clippy 零自有警告，
生成器幂等（`menu.rs` `d72a9524` / `keymap.rs` `75c5c9e0`，与 8.9f 时一致），
冒烟：开两个文档存活 5 秒、stderr 0 字节、`Settings.json` 里 `recent_documents` 按最新优先
记录了这两条。

**8.9h `Edit ▸ Substitutions ▸ Straighten Quotes`**（`subtext-core/src/textops.rs` / `dispatch.rs` / `workspace.rs`）

8.9g 的审计顺手把 Substitutions 组这四条重新过了一遍，结论是它们不是一类东西：

| 菜单项 | 上游实现 | 结论 |
| --- | --- | --- |
| `Straighten Quotes` | `straightenQuotesInSelection:` 是 CotEditor **自己的**（`EditorTextView+Transformation.swift` → `String.straighteningQuotes`） | 纯变换，**可照搬** |
| `Replace Quotes` / `Replace Dashes` / `Replace Text` | 三个 selector 都不在 AppKit 公开头文件里；探针实测「`NSTextView` 实例响应、类不响应」 | `NSTextView` 的私有实现（替换面板的系统服务），⚠️ 平台受限 |

所以这一轮把 `Straighten Quotes` 实现掉，另外三条的措辞从「尚未实现」改成「系统替换服务仅
macOS 可用」——与拼写/语音那一组同口径。

实现：

- `subtext-core/src/textops.rs` 新增 `straighten_quotes(text, selection) -> Edit`，与同模块的
  `transform_case` / `transform_width` / `normalize` 同形：只改选区，返回替换后的缓冲区与
  应当跟随的选区，空选区是不做任何事的 `Edit::unchanged`。
- 映射严格照上游那两行：`U+2018..=U+201B`（‘ ’ ‚ ‛）→ `'`，`U+201C..=U+201F`（“ ” „ ‟）→ `"`。
  这**不是** toggle：`«»`、`‹›`、`′″`、全角 `＂` 与直的 `'` / `"` 都不在类里（有测试盯着）。
- `dispatch.rs` 把原来四条共用的一个臂拆开：`StraightenQuotesInSelection` 走真实现，
  另外三条给平台受限的说明。

**一处已知偏差**：上游 `validateUserInterfaceItem` 里 `straightenQuotesInSelection:` 有一条
显式校验——`isEditable && !selectedRange.isEmpty`，注释还写明理由：「虽然它在空选区下也能
工作（会作用在光标所在的词上），仍然禁用它，好让它的状态与 `replaceQuotesInSelection:` 一致」。
GPUI 的菜单项只有一个固定的 `disabled` 标志，没有「按当前选区重新问一次」的钩子；要让这一项
跟着光标动，就得在每次选区变化时重建整条 258 项的菜单栏，这个代价不值得。所以这一项**保持可用**，
空选区时在状态栏说 `Select something first`（与 `Use Selection for Find` 同口径），
**两种情况都不改文本**——可观察到的结果与上游一致。这条记在缺口表里。

验收：4 条新测试（八个码点各归位；`«»`/`‹›`/`′″`/全角/直引号一律不动；只改选区且多字节
偏移正确；空选区是 no-op）。全工作区 **508** 项测试全绿（504 → 508），clippy 零自有警告。

### 8.10 大纲导航命令 ✅

`Find ▸ Select Previous Outline Item`（⌃⌘↑）与 `Select Next Outline Item`（⌃⌘↓）此前是两条
占位臂，状态栏回一句「Outline navigation is not implemented yet」。

上游语义（`OutlineNavigator.swift` 加 `OutlineItem.swift` 的 `BidirectionalCollection` 扩展）：

| 步骤 | 上游 |
| --- | --- |
| 「光标所在的那个条目」 | `indexOfItem(at:)` = `lastIndex { $0.range.location <= location && !$0.isSeparator }` |
| 上一个 | `previousItem(for:)`：先取 `indexOfItem(at: range.lowerBound)`，再在它**之前**找最后一个非分隔项 |
| 下一个 | `nextItem(for:)`：若选区**末端**在第一个条目之前，答案就是第一个条目；否则取 `indexOfItem(at: range.upperBound)` 之后第一个非分隔项 |
| 落点 | `textView.select(range: item.range)` = 设选区 + `scrollRangeToVisible` + 让文本视图成为第一响应者 |

关键的一点是**判据是范围不是行**：`item.range` 是正则**整个匹配**的范围（`OutlineExtractor` 里的
`result.range`），所以像 SVG 的 `id="…"` 那样匹配在行中间的规则，落点也在行中间。

于是这一轮做的其实是「**条目知道自己站在哪**」。8.0 起 `OutlineEntry` 只有 `line`，凡是要位置的地方
都拿行当替身；`range` 一旦有了，四处替身一起换掉：

| 位置 | 之前 | 现在 |
| --- | --- | --- |
| `sort_key` | `(line, indent.level())`，注释写明「用层级代替匹配长度」 | `(range.start, range.len())`，即上游的 `(location, length)` |
| 光标落在哪个条目 | `entry_at_line(entries, line_of_offset(text, caret))` | `entry_at(entries, caret)` |
| `extract` 的去重 | `a.line == b.line && a.title == b.title` | `a.range == b.range && a.title == b.title` |
| 点大纲行 | `goto_line(entry.line)` | `set_selection(entry.range)` |

前两处不换会**互相矛盾**：规则匹配在行中间时，行会认领光标而范围不认，于是大纲高亮第 k 行、
⌃⌘↑ 却从第 k+1 行起步。第 3、4 处是同一个「行是范围的替身」的顺带修正——上游 `selectItem(id:)`
选的就是 `item.range`，点 `fn main` 应该选中 `fn main`，而不是把光标丢到那一行行首。

`line` 字段因此整个删掉：它唯一的**生产**读取就是去重（其余是测试），而它的算法是每命中一次就
扫一遍前缀，代价是 O(命中数 × 文本长度)，每次按键刷新大纲都要付。删掉之后 `OutlineEntry` 与上游
`OutlineItem` 的字段对齐（`id`/`title`/`range`/`indent`/`kind`——上游没有行）。`line_of_offset`
随之无人调用，一并删除（含它的两条测试）。

实现：

- `outline.rs`：新增 `previous_item` / `next_item` / `index_of_item` 三个纯函数，逐例照搬上游；
  `entry_at` 换掉 `entry_at_line`。
- `workspace.rs`：`select_previous_outline_item` / `select_next_outline_item` 走同一个
  `step_outline_item(forward)`——读活动缓冲区与选区、按 `document.syntax` 取该语法的大纲规则、
  重新抽取一次、找条目、把选区设到 `entry.range` 上。
  **重新抽取而不是读 `outline_entries`**：后者只在大纲面板渲染时刷新，而上游是从语法控制器读
  `outlineItems`，面板关着也照样工作。代价是每次按键解析一遍缓冲区，但这是用户手按出来的动作。
- `dispatch.rs`：两条命令从占位臂改成实际调用。

**一处偏差**：上游找不到条目时菜单项是**置灰**的；GPUI 的菜单项只有固定 `disabled`，要跟着光标动
就得每次选区变化重建整条菜单栏（与 §8.9h 同一个理由）。所以保持可用，状态栏说
`No previous outline item` / `No next outline item`，选区不动、文本不动。

> **§22.46 关掉了这一条。** 当时说「不划算」的前提是每问一次都要解析缓冲区；而大纲本来就该有
> 一份缓存 —— 导航栏每帧都在重算它。缓存之后，这个问题只是三个布尔值。

验收：**8 条新测试**——上游 `OutlineCollectionTests` 的 `previousItem()` / `nextItem()` 逐例照搬
（含 `NSRange(40..<61)` 这种跨两个条目的选区）、分隔符在两个方向上都不是答案、多字节条目按字节
偏移、同跨度同标签才合并、同行不同跨度是两个条目；删掉 2 条随 `line_of_offset` 一起走的测试。
全工作区 **514** 项测试全绿（508 → 514），clippy 零自有警告。生成器幂等
（`menu.rs` `d72a9524` / `keymap.rs` `75c5c9e0`，与 8.9f 起一致——这一轮没有碰生成输入）。
死菜单命令探针重跑：165 条菜单命令，**0 条** `dispatch` 不认。
冒烟：开一份含大纲的 Markdown 存活 5 秒、stderr 0 字节。

### 8.11 编码优先级列表编辑 ✅

`Format ▸ Text Encoding ▸ Customize Encodings List…` 与设置窗口 Format 面板的
*Edit List…* 此前一条是占位臂、一条是置灰按钮，两处都说「列表是固定的」。这一轮把
上游的 `EncodingListView` 整个搬过来。

#### 先要弄清上游到底怎么定编码

`about_autodetect_encoding.html` 写的是四步，`String+Encoding.swift` 的
`String.string(data:options:)` 是它的实现，顺序为：

| 步骤 | 条件 |
| --- | --- |
| ① BOM | 且 `options.candidates` 含 `bom.candidateEncodings` 里的那个 |
| ② xattr | `com.apple.TextEncoding`；SubText 不读 |
| ③ 声明 | `options.respectsDeclaration` 且 `candidates` 含声明里那个编码 |
| ④ 列表 | **按 `candidates` 顺序逐个试，取第一个能解出且没有替换字符的** |
| ⑤ 兜底 | 都不行就抛错，由调用方用默认编码 |

关键在④：**上游没有统计探测**。`candidates` 就是用户那份优先级列表，所谓「自动识别」
是「按用户排的顺序试」。SubText 此前是「BOM → UTF-8 有效性 → `chardetng` 统计猜测 →
默认编码」——与上游**根本不同**：`chardetng` 会把一份 Big5 文件猜成 GBK，而上游只会
按用户列表里 GBK 与 Big5 的先后给答案。所以 `chardetng` 依赖整个删掉（core 与
workspace 各一行），`Detection` 的两个变体 `Utf8Valid` / `Guessed` 换成
`Declared` / `Candidate`。

#### `subtext-core`：`EncodingList`

`EncodingList(Vec<Option<TextEncoding>>)`，`None` 是分隔符。上游 `EncodingItem` 用
`kCFStringEncodingInvalidId` 当分隔符，且 `separator` 是**每次访问都新造一个**——
说明分隔符没有身份，只有位置。照搬的方法：

| 上游 | SubText |
| --- | --- |
| `move(fromOffsets:toOffset:)` | `move_up` / `move_down`（返回落点，供 UI 同步行序） |
| `canRemove(ids:)` | `can_remove(index, default_encoding) -> Option<RemovalError>` |
| `remove(ids:)` | `remove(index)`（不自己问 `can_remove`，与上游一致） |
| `restore()` | `restore_defaults()` |
| `save()` | `Serialize`（写成 `Vec<Option<String>>`） |
| `addSeparator(after:)` / `addEncoding(_:after:)` | `insert_after(selection, item) -> usize` |
| `canRestore` | `is_default()` |

**一处设计决定**：`from_identifiers` 对「解析不出的标识符」是**丢弃**而不是变成分隔符。
变成分隔符会让菜单凭空多出空行，且与「用户自己放的分隔符」混淆——上游的 `nil` 只有
一个来源（用户放的），不该被两种含义共用。`a_list_that_resolves_to_nothing_falls_back_to_the_defaults`
与 `an_encoding_this_build_cannot_read_is_dropped` 两条测试盯住这里。

`FileEncoding::menu_groups()` 由无参改成收 `&EncodingList`：按分隔符**切**成组再重新
拼。上游是逐项映射（`fileEncodings(from:)` 一次过），两者对任何列表给出同一序列；
`the_separators_survive_the_cut_and_join` 用 6 种刁钻列表（前导 / 尾随 / 连续分隔符）
证明这一点。

#### `subtext-core`：声明扫描器

`scan_declaration()` 只读**前 1024 字节**（上游 `scanEncodingDeclaration` 的
`NSRange(0..<1024)`），用 `.isoLatin1` 解——不可能失败，且每字节一字符，偏移即文件偏移。
三条规则照搬上游：CSS `^@charset "…";`、注释 `(?:(?:file)?encoding|coding)[:=] *["']? *…`
（**只看前两行**）、HTML `\scharset\s*= *["']…["']`（`.ignoresCase()`，且**匹配点之前
必须全是 ASCII**——否则会在正文里认领 `charset=`）。三者取 `range.lowerBound` 最早的
那个，然后 `from_identifier` 认领；认不出的当没看见。

这里有一个真实的坐标错位 bug 被测试逮到：注释式规则是**按行**匹配的，正则给出的偏移是
相对**行首**的，直接当文件偏移用会让第二行的 `# coding:` 显得比第一行的 `@charset` 更早。
修法是 `first_lines(text, count)` 迭代器同时产出 `(offset, line)`，匹配后加回 `offset`。

#### `subtext-app`：设置、菜单、探测

`Settings` 新增 `encoding_list: EncodingList`（上游的 `encodingList`，`#[serde(default)]`
所以旧设置文件照读）。`Settings::detection_candidates()` 给出 `Vec<TextEncoding>`，
`detection_options(&candidates)` 把它与 `refer_to_encoding_tag` 配成 `DetectionOptions`。
`MenuState` 新增 `encoding_list`，`menus::encodings(state)` 改从它建子菜单。`workspace`
的 `open_path` / `revert` 走新探测；`Document::open` / `revert` 因此多一个
`&DetectionOptions` 参数，`folderfind` 传 `DetectionOptions::defaults()`（它没有设置可读）。
`Workspace::encodings()` 那个「把 `'static` 的 `MENU` 交给调用方」的方法删掉——它正是
「列表固定」这个假设的化身。

设置窗口的 **Default text encoding** 选择器也改从用户列表取（上游用的是
`encodingManager.fileEncodings`，同一份）；列表里没有当前编码时仍把当前编码插到最前，
这样一份早先版本写下的设置文件不会让选择器空着。

#### `subtext-app`：编辑器

`encoding_list_sheet.rs`，1117 行（含 18 条测试）。上游是 SwiftUI 的 `List` + `.sheet`，SubText 是
设置窗口上的一个对话框——上游的 *Customize Encodings List…* 也是「打开 Format 面板，
再请面板呈现它自己的 sheet」，只是它靠 `FormatSettingsView.Presentation` 这个请求对象
跨窗口传话；SubText 两扇窗之间是一次调用，请求对象就不需要了。调用本身要等窗口：`open_settings`
是 `cx.defer` 出去的，所以 `show_encoding_list_editor` 把「请它呈现」也 defer 在同一队列
之后（`App::flush_effects` 是 `VecDeque` 从前取，`defer` 从后放，顺序有保证）。

**编辑的是副本**：不按 OK 什么都不会写进设置，所以 Cancel 与 Escape 都是零成本。
*Restore Defaults* 也是拿它做判据——与上游的 `canRestore` 同一个比较。

**编辑方法全是纯方法**（不接 `cx`），只改 `list` / `rows` / `selection` / `anchor` /
`addable`，由各 click 处理器在调用后调一次 `cx.notify()`。这是为了让全部**数据规则**
（拒绝、插入点、移动的形状）都能在没有窗口的环境里测。`rows` 与 `list` 是两个平行结构，
`assert_in_step()` 是它们的不变量：debug 构建下每次编辑后都断言，测试里也一样。
行的身份来自一个计数器，不能是行号（移动会改），也不能来自编码（分隔符无从派生，手改的
设置文件可以让同一个编码出现两次）。

#### 与上游的偏差（都记账）

| 偏差 | 说明 |
| --- | --- |
| 拖拽排序 → 箭头按钮 | `gpui-component` 0.7.3 没有拖拽重排，也没有能上报 Delete 键的列表（`grep -r on_drag src/` 为空）。能力相同——任何条目都能一次挪一格——手势不同。 |
| Delete 键 → Delete 按钮 | 同上。上游的按钮本来就由 `canRemove` 置灰，SubText 的也是；上游那条**没有**被置灰拦住的是 `.onDeleteCommand`，SubText 没有那条路。 |
| 列表上方那句话 | 上游是 *Drag encodings to change the order*，SubText 是 *Move encodings up or down to change the order*。用户跟不动的指示比换一种说法的指示更糟。 |
| 选择器里没有分隔线 | 上游的选择器把分隔符画成 `Divider()`。SubText 的 `pick_list` 是各面板共用的一列按钮，加分隔线要动那个共用件，不在这一轮。 |
| 对话框标题 | 上游的 sheet 没有标题栏（`presentationSizing(.fitted)`）。GPUI 的 `Dialog` 需要一个，用 *Encoding List*——上游这张表的表名。 |
| 拒绝消息取哪一条 | 选中的既是 UTF-8 又是默认编码时，消息属于**列表里靠上**的那条（上游 `canRemove(ids:)` 是 `items.filter(with: ids)` 取第一个，不跟选区）。已照此实现，`the_first_refusal_in_list_order_is_the_one_reported` 盯住。 |
| UTF-8 那一行画两行 | 上游 `EncodingView` 对 `.utf8` 画「Unicode (UTF-8)」与「Unicode (UTF-8) with BOM」两条，右侧 IANA 名两条都是 `utf-8`。已照此。 |

#### 顺带修掉的一个真 bug：三个副窗口没有 Base `Root`

冒烟探针（临时钩子派发 `CustomizeEncodings`）第一次跑就崩了：

```
panicked at gpui-component-0.7.3/src/root.rs:112:45:
component window state is missing; call gpui_component::init before gpui_kit::open_window
```

原因：`gpui_kit::open_window` 会把 builder 返回的视图包一层 `base::Root`，而
`cx.open_window`（GPUI 自己的）不会。主窗口走的是前者，**设置窗口、关于窗口、快速操作面板
走的都是后者**——所以那三扇窗从来没有组件窗口状态，也就从来没有能力打开任何 overlay。
在 §8.11 之前没人发现，是因为那三扇窗此前都不开对话框：设置窗口的 *Edit List…* 是置灰的，
关于窗口只画字，快速操作面板自绘。

这一轮把三处都改成 `gpui_kit::open_window`。随之而来的一个连带改动：窗口的根视图变成
`Root` 之后，`handle.downcast::<SettingsWindow>()` 不再成立，所以 `Workspace` 多存一个
`settings_view: Option<WeakEntity<SettingsWindow>>`——窗口句柄回答「窗还在不在」，
弱实体回答「还有没有人可以说话」，两者一起清。这也是 `bridge` 对主窗口已经在做的事
（句柄与内容实体分开存）。

**这条值得单独记**：它是「框架的初始化步骤不能省」的一个实例，而且是**静默**的——省掉
`Root` 不会在启动时报错，只会在第一次用到 overlay 时崩。判断办法很简单：
`grep -n 'cx.open_window' crates/` 应该为空。

验收：**40 条新测试**——core 里「优先级列表」11 条 + 「声明」6 条 + 「流水线」5 条，
app 里编辑器 18 条（含两条方向按钮的启用判据）。全工作区 **554** 项测试全绿
（514 → 554），clippy 零自有警告。生成器幂等（`menu.rs` `d72a9524` / `keymap.rs` `75c5c9e0`，
与 8.9f 起一致——这一轮没有碰生成输入）。死菜单命令探针重跑：165 条菜单命令，
**0 条** `dispatch` 不认。
冒烟（临时钩子，提交前已移除，`git diff | grep -c PROBE` = 0）：4 个命令各跑一遍
（`ShowAboutPanel` / `ShowQuickActions` / `ShowSettingsWindow` / `CustomizeEncodings`）
存活 10 秒、stderr 只有探针自己的两行；重复派发同一命令（走「窗口已开」那条分支）
同样存活。

### 8.12 桌面 UI 与布局按设计规范复核 ✅

`gpui-kit` 与 `gpui-kit-design-guides` 两份规范是**要求**，不是参考。这一轮拿它们逐条对账，
只看**能被判据抓住**的东西：规范点名了某个助手、某条规则，就在代码里查它有没有被用对。
结论是布局骨架是对的（壳、列、滚动所有者都有声明），但有一批「能用但没按规范写」的地方，
和**一处算得出来的溢出**。

#### 一处真溢出：查找栏在最小窗口下装不下

窗口最小宽度是 720 px（`lib.rs` / `open_settings` 各写一次）。查找栏最宽时有 9 个子项：
两个**定宽** `w(rems(14.))` 输入框、计数、四个命令按钮、关闭按钮。按默认 16 px 基准字号算：

| 项 | 宽 |
| --- | --- |
| 两个输入框 | 448 px |
| 四个文本按钮 + 关闭 | ~288 px |
| `px_3` 内边距 + 八处 `gap_2` | ~40 px |
| **合计** | **~776 px** |

超出 720 px 约 56 px，而两个输入框定宽、计数那格没有 `truncate()`，所以窄窗下**尾部按钮被裁掉
且无法到达**。规范「Responsive desktop windows」那一条正是问这个：窗口变窄时会发生什么。

改法照规范的两条：**输入框改成有下限的弹性宽度**（`flex_1().min_w(rems(8.)).max_w(rems(20.))`，
既能在窄窗里缩到 8 rem，又不会在宽窗里无限拉长），**计数格加 `min_w_0().truncate()`**
（一条长错误信息现在截断，而不是把 *Replace All* 推出边界）。主任务（输入查询、逐个跳转）
在窗口允许的每个宽度上都在。

#### 规范点名、而代码没用对的地方

| 规范 | 原文 | 之前 | 现在 |
| --- | --- | --- | --- |
| 布局 · 弹性子项 | 「apply `min_w_0()` or `min_h_0()` to the flexible child that is allowed to shrink」 | 13 处写 `min_w(px(0.))` | 全部改 `min_w_0()` |
| 布局 · 行列不对称 | 「Give a full-height column `h_full()`, or give the row `items_start()` / `items_stretch()`」 | 中栏 `h_flex()` 靠三个子列各自 `h_full()` 撑着 | 中栏显式 `.items_stretch()`，子项漏写也不会被裁 |
| 布局 · 滚动所有者 | 「Put content inset inside that scroll owner rather than wrapping the scroll owner in a padded container」 | 设置窗口主面板 `p_4` 与 `overflow_y_scroll` 同一元素；`pick_list`、编码列表同理 | 三处都拆成「外框负责滚动、内层负责内边距」，滚动条贴区域边缘而不是穿在内边距里 |
| 主题 · 令牌优先 | 「Application UI should not contain raw hex, `rgb`/`rgba`, or `hsla` colors」 | 大纲七种 kind 的颜色散在 `icon_color()` 的分支里；匹配高亮的前景是行内字面量 | 收进 `outline::symbol` 常量模块（七个 `NSColor.system*`）与 `MATCH_FOREGROUND`，两处都写明**为什么不是主题角色** |
| 间距 · rem 优先 | 「application layout should use GPUI's rem-based scale helpers」 | 大纲缩进 `pl(px(depth * 12.))`、展开三角槽 `w(px(12.))`、文件夹查找的勾选槽 `w(px(12.))` | 全部改 rem（`OUTLINE_INDENT = 0.75`），三处共用同一格宽 |

**剩下的每一处 `px(` 现在都有理由，且理由写在旁边**：窗口最小尺寸（OS 约束）、
`command_bar::window_height`（`window.resize` 要 `Pixels`）、两条一物理像素的分隔线、
编辑器与大纲的字号（用户设置的数据，不是界面缩放）。应用层已无「裸的」间距或颜色。

#### 对账过但**不改**的（避免为规范而规范）

- 侧栏与检查器的 `h_flex()` 子列都有 `h_full()`，所以 `items_center` 的裁切陷阱本来就没咬到——
  加 `items_stretch()` 是把意图写明，不是修 bug。
- 设置窗口的 `field()` 标签列是**右对齐定宽**，这是上游 `Grid` 的
  `gridColumnAlignment(.trailing)`，不是 SubText 自创的；规范要求「标签与控件对齐」，
  右对齐满足它。
- `primary()` 七处全部是「决策区的默认提交」（Go / Apply / Rename / Sort / Replace All /
  Insert / 编码列表 OK），没有一处是「因为它唯一」或「因为它靠右」。
- 文案已合规：无标签以句号结尾、无三点省略号；打开对话框的命令带 `…`（菜单表里上游本来就带）。

#### 记账的新缺口

侧栏与检查器**不能拖动改宽**：它们有 `min_w` / `w` / `max_w` 三条约束（规范要求的
「最小 / 舒适默认 / 如何吃掉富余」），但没有拖拽手柄。上游是 `NSSplitViewController`，
可以拖。改成 `h_resizable` 需要把中栏做成可调整组，而编辑器区分屏自己已经是一层
`h_resizable`——嵌套之后的视觉结果这一轮无法验证（没有 UI 集成测试，见缺口表），
所以按本仓惯例**如实记账而不猜**。→ **§8.13 已补上，且是量出来的，不是猜的。**

验收：无新增测试（这一轮改的是布局与令牌，判据是编译、clippy、算术与冒烟）。
全工作区 **554** 项测试仍全绿、clippy 零自有警告、生成器幂等、
冒烟开一份 Rust 文件存活 7 秒且 stdout/stderr 各 0 字节。

### 8.13 侧栏与检查器可拖动改宽 ✅

§8.12 记账的那条缺口。上游 `WindowContentViewController` 是一个
`NSSplitViewController`，三个 item（sidebar / content / inspector）的两条分隔线都能拖，
而且 `splitView.autosaveName` 会把位置存下来；它的 inspector item 只给了
`minimumThickness = 200`，sidebar item 的三条约束来自视图自己的约束。

SubText 的中栏从「三个定宽列」改成 `h_resizable` 组：

| 面板 | `size` | `size_range` | flex |
| --- | --- | --- | --- |
| 侧栏 | `sidebar_width`（默认 15 rem） | 11–24 rem | `flex_none()` |
| 编辑器 | 无 | 无 | 默认（吃掉富余） |
| 检查器 | `inspector_width`（默认 16 rem） | 12–26 rem | `flex_none()` |

三个新常量成对放在 `settings.rs`（`SIDEBAR_MIN_WIDTH` / `_DEFAULT_` / `_MAX_WIDTH`），
`WindowOptions` 新增 `sidebar_width` / `inspector_width` 两个字段持久化，
拖动结束时 `on_resize` 把解析出的像素宽度换算回 rem 写回设置（写回前 clamp）。

#### 一个必须先解决的问题：面板宽度是按位置存的

`ResizableState` 按**组 id + 面板位置**存尺寸。四种显隐组合若共用一个 id，
隐藏侧栏时编辑器会挪到 slot 0，把侧栏的宽度继承过来 —— 下次开窗文档区就是 15 rem。
所以组 id 带上显隐状态（`workspace-columns-{sidebar}{inspector}`），每种组合各有各的尺寸，
且都从设置里的宽度起算。

#### 验证：不是「看起来对」，是量出来的

没有 UI 集成测试，但这不代表只能猜 —— `ResizableState::sizes()` 给出**解析后的像素宽度**。
临时用一个 `with_state` 持有状态 + 一个 `SUBTEXT_SMOKE_SPLIT` 钩子每 0.6 秒打印一次，
四种情形各测一遍（探针提交前已移除，`grep -c PROBE` = 0）：

| 情形 | 期望 | 实测 |
| --- | --- | --- |
| 默认宽度，两栏都开（窗口 1536 px） | 15 rem / 富余 / 16 rem | `[240, 1040, 256]` ✅ |
| 存了 20 rem / 22 rem | 320 / 富余 / 352 | `[320, 864, 352]` ✅ |
| 隐藏侧栏（存的是 20 rem） | 编辑器**不得**继承 320 | `[1184, 352]` ✅ |
| 三帧连续采样 | 不抖动 | 三次相同 ✅ |

最后一行才是 §8.12 那条缺口的答案：宽度**是**可以量出来的，
所以「无法验证」这个理由不成立 —— 该做的是造一个量具，不是记一笔账。

#### 顺带逮到的一个真 bug（比这个功能重要）

探针第一次跑只打印出一个面板 `[1536]`，说明**侧栏根本没显示** ——
写进去的 `{"window":{"show_sidebar":true}}` 没有被读出来。原因不在探针：

`Settings` 上有 `#[serde(default)]`，但**嵌套的六个 `*Options` 结构都没有**。
容器级的 `serde(default)` 只覆盖「顶层键缺失」；一个**存在但不完整**的嵌套对象会让整个
`Settings` 反序列化失败，而 `Settings::load()` 是 `unwrap_or_default()` ——
于是**用户设过的每一项设置被静默丢弃**，而那份文件按设计留在磁盘上，用户永远不知道为什么。

这条对**向前兼容**同样致命：给任何一个嵌套结构加字段（比如这一轮的 `sidebar_width`），
磁盘上已有的设置文件就会全部读不出来。也就是说这一轮自己就踩了这个坑。

修法是给六个结构各加 `#[serde(default)]`，并加两条测试：
`a_partial_nested_object_keeps_the_other_settings`（只写一个字段，其余必须留住）
与 `the_defaults_round_trip`（本构建写出的文件必须读得回来）。前者在修之前**是红的**。

验收：**2 条新测试**（556 = 554 + 2）。全工作区 **556** 项测试全绿、
clippy 零自有警告、生成器幂等（`menu.rs` `d72a9524` / `keymap.rs` `75c5c9e0` 未变）、
冒烟开一份 Rust 文件存活 7 秒且 stdout/stderr 各 0 字节。

### 8.14 默认编码是一个「文件编码」，不是一个 codec ✅

§8.12 的缺口表里躺着两条相邻的账：「默认编码设置没有 BOM 选项」与「缺
`Unicode (UTF-16)` / `Unicode (UTF-32)`」。第一条查下去发现问题比记账时更大。

#### 上游的事实

`FormatSettingsView` 的 *Default text encoding* 选择器绑的不是一个 codec，是一个
`FileEncoding`（codec + `withUTF8BOM`），它由两个 `@AppStorage` 合成：

```swift
get: { FileEncoding(encoding: …, withUTF8BOM: self.saveUTF8BOM) }
set: { self.encoding = …; self.saveUTF8BOM = $0.withUTF8BOM }
```

而 `EncodingManager.defaultEncoding` 的 getter 里有一道闸：
`withBOM = (availableEncoding == .utf8) && self.defaults[.saveUTF8BOM]` ——
只有 UTF-8 能有这个 mark。`saveUTF8BOM` **没有任何自己的控件**：全仓只有
`EncodingManager` 与这个选择器读写它。

#### SubText 查出来的三个问题

1. **默认编码只存 codec**，所以选择器里没有 *Unicode (UTF-8) with BOM* 这一条。
2. **`edit.save_utf8_bom` 是个没人读的开关**。设置窗口 Edit 面板里有一个
   *Add a byte-order mark when saving as UTF-8*，而 `Document::untitled` 无论
   默认编码是什么都写 `bom: Bom::None` —— 打开它，新建文档照样没有 mark。
   这正是工作原则第 3 条要防的东西：**一个看起来生效的开关**。
3. 顺带查出**上游 Edit 面板根本没有「Saving」这一段**（它只有 Indentation /
   Whitespace / Comment / Content parse 四节）。那个开关不只是死的，还是**自造的**。

#### 改动

| 位置 | 之前 | 现在 |
| --- | --- | --- |
| `Document::untitled` | 收 `TextEncoding`，恒 `Bom::None` | 收 `FileEncoding`，`bom` 取自它（`FileEncoding::bom()` 顺带给 UTF-16/32 它们的 mark，即上游的 `hasBOM`） |
| `Settings` | 只有 `encoding()` | `default_file_encoding()` / `set_default_file_encoding()`：两半**一个门**写、一个门读，读取时按 codec 收口 |
| Format 选择器 | 列 codec | 列 `FileEncoding::menu_items(&list)`：UTF-8 后面紧跟 *with BOM*，分隔符画成横线 |
| `pick_list` | 只吃 `Vec<SharedString>` | 新增 `pick_list_with_gaps`（`None` 画一条 `divider`），原函数转发 —— §8.12 记的「选择器里没有分隔线」一并关掉 |
| Edit 面板 | 多一个 *Saving* 段 | 删掉，回到上游的四节 |

`FileEncoding::menu_items` 是**唯一**做「UTF-8 之后插 with-BOM」的地方，
`menu_groups` 改成「把 `menu_items` 按分隔符切开」—— 于是菜单与选择器是同一串条目的
两种切法，构造上不可能不一致。`the_separators_survive_the_cut_and_join` 现在同时断言
`menu_items` 与 `menu_groups` 都等于那个独立的、逐项映射的 oracle。

#### 验证：四种设置下的新文档

临时探针在 `new_document` 里打印新文档的 codec 与 mark（已移除，
`git diff | grep -c PROBE` = 0）：

| 设置文件 | 实测 |
| --- | --- |
| `default_encoding: "utf-8"` | `encoding=utf-8 bom=None` ✅ |
| `utf-8` + `edit.save_utf8_bom: true` | `encoding=utf-8 bom=Utf8` ✅ **之前是 None** |
| `default_encoding: "utf-16le"` | `encoding=utf-16le bom=Utf16Le` ✅ **之前是 None** |
| `shift_jis` + `save_utf8_bom: true` | `encoding=shift_jis bom=None` ✅ 闸门生效 |

#### 仍然记账的一条（§17 已关掉）

**缺 `Unicode (UTF-16)` / `Unicode (UTF-32)` 两条菜单项**没在这一轮做，而且理由更清楚了
（§17 把这两条补上了：`FileEncoding` 拿到了「未指定字节序」态，写出规则按 Foundation 实测）：
上游这两条的意思是「让 BOM 决定字节序」，而 SubText 的 `FileEncoding` 把字节序做成显式的
（`utf-16le` / `utf-16be`）—— 要补这两条，先得给 `FileEncoding` 一个「未指定字节序」态
并定义写出规则，是一个独立改动。这一轮做的是**另一半**：让默认编码记住它的 mark。

验收：**5 条新测试**（559 = 556 + 3 core + 2 app）——
core 的 `a_new_document_carries_the_mark_of_its_default_encoding`（三种默认编码）、
`the_default_mark_is_written_to_disk`（字节真写到磁盘、再读回来还是 Utf8），
app 的 `the_default_file_encoding_pairs_the_codec_with_its_mark`（两半同写、换 codec 清 mark、
手改的 flag 被闸门挡掉）；`the_separators_survive_the_cut_and_join` 加了 `menu_items` 的断言。
全工作区 **559** 项测试全绿、clippy 零自有警告、生成器幂等
（`menu.rs` `d72a9524` / `keymap.rs` `75c5c9e0` 未变）、
冒烟开一份 Rust 文件存活 7 秒且 stdout/stderr 各 0 字节。

### 8.15 文档窗口的状态栏与导航栏 ✅

用户要求「优先对齐桌面布局、桌面UI，必须做到完全一致」，于是把上游的窗口层次整个读了一遍。
结果发现 **SubText 的这两条栏都不是上游的东西**。

#### 上游的层次（`WindowContentViewController` + `ContentViewController` + `EditorViewController`）

```
DocumentWindow
└─ WindowContentViewController   （NSSplitViewController，autosaveName "WindowContentSplitView"）
   ├─ sidebarViewItem            （sidebarWithViewController，可折叠）
   ├─ contentViewItem            （ContentViewController）
   │  ├─ DocumentViewController  （NSSplitViewController：分屏编辑器，每屏 minimumThickness 100）
   │  │  └─ EditorViewController ×N
   │  │     ├─ navigationBarItem （NavigationBar，高 24）
   │  │     └─ 文本视图
   │  └─ [bottom accessory] StatusBar   ← 挂在**内容项**上
   └─ inspectorViewItem          （inspectorWithViewController，minimumThickness 200）
```

两条结论：

1. **状态栏属于内容列**，所以它到侧栏边缘为止，侧栏与检查器是整窗高度的。SubText 此前把它
   放在窗口最底部，于是它横跨侧栏与检查器 —— 上游不是这样。
2. **导航栏属于每个编辑分屏**，内容是「关闭分屏 · 分隔线 · 大纲导航器 · 撑开 · 分屏按钮」。
   SubText 此前在窗口底部放了一条显示「语法 — 换行符」的文字，与上游的导航栏毫无关系。

#### 状态栏：上游的项

```
[不可编辑徽标] [Lines: n  Characters: n  Words: n  Location: n  Line: n  Column: n] … [文件大小] │ [编码] │ [换行符]
```

- 六个计数各由一个开关控制（Window 面板的 *Status Bar* 一节）。**此前那六个开关没有任何代码读**，
  是六个改了没反应的开关 —— 与 §8.14 的 BOM 开关同一类缺陷。
- 三个计数在**有选区时**显示 `entire (selected)`（上游 `EditorCounter.Count.formatted`）。
- 三个位置量的**进制各不相同**，这是上游的形状：`Location` 0 基、`Line` 1 基、`Column` **0 基**，
  单位都是 Swift 的 `Character`（扩展字形簇），所以 `\r\n` 算一列、`🐱` 也算一列。
  `textops::line_and_column` 数的是 `\n` 字节与标量，答的是另一个问题（Go to Line 的），
  所以新写了 `textops::status_position`，并把上游 `StringCountingTests.swift` 的三组向量
  逐条搬成测试。**顺带修掉一个真 bug**：原来那个只认 `\n`，用 CR / NEL / LS / PS 写的文档
  行号永远是 1。
- 文件大小与编码/换行符选择器都在这一行；选择器就是 `FileEncoding::menu_items`（与菜单同一份列表）。

#### 导航栏：上游的项

```
[关闭分屏 (xmark)] [分隔线] [上一个] [下一个] [大纲菜单] … [分屏按钮（右键改方向）]
```

- 关闭按钮在只有一个分屏时**不可见**（opacity 0 + disabled + 不接收点击）；分隔线在大纲为空时也不显示。
- 上一个/下一个的箭头随分屏方向换：竖直分屏用左右箭头。判据与命令走同一次 `previous_item` / `next_item`。
- 大纲菜单列出所有条目，选中当前条目。
- 分屏按钮的**右键菜单**切换方向，点击仍然是分屏 —— 与上游一致。
- 上游把方向编码成「一个符号旋转 -90°」；上一轮误以为 GPUI 没有旋转，用了两个符号
  （`SquareSplitVertical` / `SquareSplitHorizontal`）。**§8.16 发现 `Icon::rotate` 一直存在**，
  已改回「一个符号转 -90°」。

#### 编码切换要问「转换还是重解释」

上游 `changeEncoding(_:)` 是**菜单与状态栏选择器共用的一个动作**，而它走
`askChangingEncoding`：文档没有文件或文本为空时直接改，否则弹一个
「Do you want to convert or reinterpret this document using "X"?」带
*Convert* / *Reinterpret* / *Cancel* 三个按钮。SubText 此前**菜单项直接转换、不问**。
现在两处都走 `Workspace::ask_changing_encoding`。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| ~~分屏方向用两个符号而非旋转一个~~ | **§8.16 关掉了。** 当时写的是「GPUI 的 `Styled` 没有 `rotate`，`Icon` 也没有」—— 后半句是错的，`Icon::rotate(impl Into<Radians>)` 一直存在（`gpui-base` 的 Accordion 自己就用它转 chevron）。现在是一个符号转 -90°。 |
| 转换有损时只有一个对话框 | 上游是两步：先问转换/重解释，发现不能无损再弹第二个 sheet（多一个 *Change Encoding* 按钮）。SubText 把警告并进第一个对话框 —— 用户在选之前就看见，且只有一个界面。判断有损用的是 `TextEncoding::encode` 自己的错误标志，也就是写出时真正会碰到的那个。 |
| 换行符菜单项带长名 | 上游的弹窗项只写缩写、长名在 tooltip 里；GPUI 菜单项没有 tooltip，所以写成 `"Windows (CRLF)"`，与 Format ▸ Line Endings 子菜单同形。 |
| 状态消息占用计数那一格 | 上游没有状态消息行（它用 alert）。SubText 自己的「未实现」提示在 4 秒有效期内**替换**计数，而不是新增一条车道 —— 于是没消息时布局与上游完全相同。 |
| ~~文档检查器的 `File Size` 还是文本的编码长度~~ | **§8.16 关掉了。** 检查器按上游重排后，`Size` 读的是 `FileAttributes::read` 的 `metadata.len()`，也就是磁盘上的那个量。 |
| 检查器的行集与上游不同 | 上游是「File（Created / Modified / Size / Tags / Permissions / Owner / Full Path）· Document（Encoding / Line Endings / Mode）· Counts · Character」；SubText 现在给的是另一套。同为检查器面板的账。 |

验收：**3 条新测试**（562 = 559 + 3）——core 的 `the_status_position_has_three_different_bases`、
`the_status_column_counts_graphemes`、`every_line_ending_moves_the_line_number`。
全工作区 **562** 项测试全绿、clippy 零自有警告、生成器幂等、
冒烟（临时探针已移除，`git diff | grep -c PROBE` = 0）：
侧栏 + 检查器 + 导航栏 + 状态栏全开、开一份含大纲的 Rust 文件存活 8 秒、stdout/stderr 各 0 字节；
派发两次 `ChangeEncoding`（第二次时对话框已开）同样存活。

### 8.16 文档检查器按上游重排成四段 ✅

§8.15 把窗口框架读完时，顺手发现检查器的行集是 SubText 自己编的（十二行：
File Name / File Size / Encoding / BOM / Line Endings / Syntax / Lines / Characters /
Words / Paragraphs / UTF-16 Units / UTF-8 Bytes）。上游不是这样，于是这一轮按
`DocumentInspectorView` 重排，并把支撑它的三块数据补真。

#### 上游的四段

```
File            Created · Modified · Size · Tags · Permissions · Owner · Full Path
Text Settings   Encoding · Line Endings · Mode
Count           Lines · Characters · Words · Location · Line · Column
Character       Code Point(s) · Name · Block · Category
```

- 四段都是 `DisclosureGroup`，标签 12pt semibold、次级色，三角在**前**；默认全展开。
  上游用 `InspectorDisclosureGroupStyle` 与 `InspectorLabeledContentStyle` 定制，
  行是 `LabeledContent`：标签在左列、值贴右缘。
- `Count` 的三对计数与状态栏是同一份（`entire (selected)`），三个位置量没有选中半。
  上游的 `EditorCounter.Result.formattedValue` 就是状态栏用的那个方法 —— 两处一个来源。
- `Character` 只在选区**正好是一个字符**（一个扩展字形簇）时给数据：先列 code point
  （单数个时标签用单数 `Code Point`，多个时用复数 `Code Points`），
  **只有单标量**才再给 Name / Block / Category；没有选区时整段写 *Not selected*。
- `Mode` 是当前语法。上游的 `Mode` 是「kind 或语法名」，kind 取它的本地化标签；
  SubText 的语法就是同一批 bundle，名字同名。

#### 顺带查出的三个真 bug（计数）

这三个数是状态栏与检查器**共用**的，所以一直是错的，只是没人量过：

| 量 | SubText 原来 | 上游 | 说明 |
| --- | --- | --- | --- |
| `Characters` | `text.chars().count()`（标量） | 扩展字形簇 | `😀🇯🇵a` 是 3 不是 4；`👍🏻` 是 1 不是 2；`\r\n` 是 1 不是 2 |
| `Lines` | `split_lines(text).len()` | 结尾的换行符**结束**它那一行，不开新的一行 | `"a\nb c\n\n"` 是 3 不是 4；`""` 是 0 |
| `Words` | 按空白与 CJK 标点切 | UAX #29 词边界（上游走 ICU） | `plain-text` 是 2 不是 1 |
| `Unicode Scalars` | **等于 `characters`**（复制） | 标量数 | 这个字段以前就是另一个字段的副本 |

上游 `StringCountingTests.swift` 的向量逐条搬成了测试。**`Words` 有一处真实差异**，
已在缺口表记账并写进测试注释：ICU 的分词带词典，UAX #29 只有规则，
`こんにちは` 在规则下是 5、ICU 下是 1。

#### 补真的三块数据（都是照搬上游的表）

1. **Unicode 区块表**：原来只有 72 条「文本编辑器大致会遇到的」区块，其余一律报
   `No Block` —— 一个自造的值。现在是从上游 `Unicode.UTF32.CodeUnit+BlockName.swift`
   逐条搬来的 **346 条**（Unicode 17.0），未分配返回 `None`，`No Block` 由面板自己画。
2. **General_Category**：原来是靠 `char` 的谓词拼出来的近似（`Ⅻ` 会被算成 `Nd`，
   `½` 也是）。现在用 `unicode-properties` 的真表，30 个类别与上游 `longName` /
   `shortName` 两张表逐条对齐（`Uppercase Letter (Lu)`）。
3. **控制字符名**：Unicode 对 C0/C1 只写 `<control>`，上游自带 ASCII/ISO 6429 的名字表
   （`NULL`、`NEXT LINE`…），照搬 66 条。
4. ~~**Finder 标签**：没做，`Tags` 行因此没有画~~ —— **§11.7 关掉了**：
   `fileattrs::parse_finder_tags` 自带一个只认「根为字符串数组」的 bplist 读取器
   （不加依赖），`Tags` 行按上游画出圆点 + 名字（无色标签是空心圈）。

#### 新增：文件属性

`subtext-core::fileattrs`，按上游 `DocumentFile` 的 `FileAttributes` /
`FilePermissions` 移植：Created / Modified / Size / Permissions（`644 (-rw-r--r--)`，
含 setuid/setgid/sticky 的 `s`/`S`/`t`/`T`）/ Owner。日期用 `jiff` 按本机时区格式化，
形状照上游 `.formatted(date: .abbreviated, time: .shortened)` 的英文结果写死
（`Oct 15, 2026 at 11:04 PM`）—— SubText 没有本地化机制。Owner 走 `getpwuid_r`
（unix；Windows 没有对应调用，返回 `None`）。Full Path 行带 *Show in Finder* 按钮。

#### 顺带关掉的一条旧账

§8.15 记的「分屏方向用两个符号而非旋转一个」**关掉了**：`Icon::rotate` 一直存在
（`gpui-base` 的 Accordion 自己就用它转 chevron），只是上一轮 grep 没找到。
现在是一个符号转 -90°，与上游的 `.rotationEffect(.degrees(isVertical ? -90 : 0))` 同形。
同一个发现也让四段的三角用「右→下」两个位置表达，而不是两个符号。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| ~~没有 `Tags` 行~~ | **§11.7 关掉了**：`getxattr` 读扩展属性 + 自带的 bplist 读取器，`Tags` 行已画。非 macOS 上属性不存在，行显示 `–`（与「没有打标签」同形）。 |
| `Words` 与 ICU 不同 | 见上。规则内的用例全对，差别只在「词之间不写空格」的文字。 |
| `Full Path` 是尾部截断 | 上游 `truncationMode(.middle)` 截中间，还带 `help` tooltip 且文本可选。GPUI 只有尾部截断，`div` 没有 tooltip，`div` 也不可选。 |
| ~~code point 没有描边框~~ | **已做**：每个码位一个 3.5pt 圆角描边方框（`inspector_wrapping_row` + 等宽字体），多标量自动换行。 |
| 四段没有展开动画 | 上游的 `DisclosureGroup` 带 SwiftUI 的默认动画。`Accordion` 的 item 用 `spring` + `MotionReveal` 动画，但它的 chevron 在**后**、标签样式也不对，所以这一轮用的是同一套基元里无样式的那一个（`AccordionTrigger`），动画一并舍去。 |
| 检查器的 `Created` 在部分平台为空 | `std::fs::Metadata::created()` 在 Linux 上没有 birthtime 时报错，那一格就是空的。 |
| 检查器的宽度是固定的 | 上游 `inspectorViewItem.minimumThickness = 200`，SubText 是 12–26 rem 可拖。§8.13 已记账。 |

验收：**17 条新测试**（579 = 562 + 17）——core 的 `fileattrs` 6 条（三种权限渲染、
setuid/setgid/sticky、真文件读回来、不存在的文件、时间戳形状），`charinfo` 11 条
（区块表 346 条且升序不重叠、显示名、控制字符名、无名的标量、谓词会答错的类别、
`CharacterReport` 的单/多标量、`Count::formatted`、三对计数、以及上游
`StringCountingTests.swift` 的四组向量）。
全工作区 **579** 项测试全绿、clippy 零自有警告、生成器幂等、
冒烟（临时探针已移除，`git diff | grep -c PROBE` = 0）：
侧栏 + 检查器 + 导航栏 + 状态栏全开、开一份含中日文与 Rust 代码的文件存活 9 秒、
stdout/stderr 各 0 字节。**并且第一次真正看到了界面**：用 `CGWindowListCopyWindowInfo`
取窗口号 + `screencapture -l` 截了应用窗口，逐段核对了四段的每一行、
折叠态（`File` 收起后行消失、三角转回朝右）与单标量 / 多标量两种 Character 段。

### 8.17 Inspect Character 改成锚定选区的 popover ✅

§8.16 补 `ScalarInfo` 时顺手发现：`Text ▸ Inspect Character`（⌃⌘I）在 SubText 里是一个
**模态对话框**，十行平铺的键值；上游不是窗口，也不长这样。

#### 上游是一个 popover

```swift
// EditorTextViewController.showSelectionInfo
guard self.textView.selectsSingleCharacter,
      let character = self.textView.selectedString.first
else { return assertionFailure() }

let view = NSHostingView(rootView: CharacterInspectorView(character).padding(14))
...
present(popoverController, asPopoverRelativeTo: positioningRect,
        of: textView, preferredEdge: .minY, behavior: .semitransient)
```

四个要点，SubText 现在都有了：

1. **锚在选中字符上**，`preferredEdge: .minY`（在上方，装不下时翻到下方）。
   用 `Positioner::side(range_to_bounds(selection)).placement(Top)`，
   `Align::Center` 是它的默认值 —— 与 `preferredEdge: .minY` 同形。
2. **`.semitransient`**：点外面就关，且那一次点击不落到下面。
   popover 底下铺一层整窗的接收层，它的 mouse-down 关掉 popover。
3. **Escape 关**。popover 故意不抢焦点（上游也不抢，抢了就把正在编辑的会话打断），
   所以 Escape 只能在**捕获阶段**从工作区根上拿 —— 与命令面板同一手法。
4. **选区不是一个字符就什么都不做**（上游是 `assertionFailure()`）。
   SubText 在状态栏说明原因而不是吞掉按键，与 `Straighten Quotes` 同一条理由：
   菜单项只有固定的 `disabled`，跟着选区动就得每次重建 258 项菜单栏。

#### 面板的内容（`CharacterInspectorView`）

```
[大字形 64pt]  <名字>，或 <a letter consisting of N characters>，或 Unknown
               Code Point:  U+0041 ／ U+1F600 (D83D DE00) ／ + deprecated 徽标
               Block:       Basic Latin          ← 按钮，点一下换成 Blocks.txt 的名字
               Category:    Uppercase Letter (Lu)
               Version:     Unicode 1.1          ← 只在 Unicode 给这个标量定了版本时
```

- **多标量**时改成每个标量一个可折叠行（默认收起），展开后给字形 + Block + Category；
  单标量才给 Code Point 与 Version —— 上游的 `items: [.block, .category]`。
- **变体**（两个标量、第二个是变体选择符或肤色修饰符）不算「复杂」：
  名字保留，后面括号里写 `Emoji Style` / `Text Style` / `Skin Tone I-II`…。
- **控制字符**的大字形画的是 Control Picture（`␀`、`␊`、`␡`）并改用次级色，
  因为字符本身看不见。
- **deprecated 徽标**：`Unicode.Scalar.Properties.isDeprecated` 为真时，Code Point 旁边
  一个描边小字。

#### 新表：`unicode_tables.rs`（生成文件）

面板要三个属性，Rust 标准库与树里任何 crate 都没有：`age`（哪个 Unicode 版本收的）、
`isDeprecated`、`isVariationSelector`。**Swift 的标准库三个都有，而它正是上游读的那份
数据**，所以新写 `tools/generate_unicode_tables.swift` 从它生成
`crates/subtext-core/src/unicode_tables.rs`（age 1787 段、deprecated 8 段、
variation selector 4 段，各是「极大同值区间」+ 二分查找）。生成的文件入库，
所以**构建 SubText 不需要 Swift**；生成器自己带测试守卫（区间升序不重叠 + 几个实测值）。

这与 `menu.rs` / `keymap.rs` 是同一条路：**必须一致的东西做成数据，原样复用**。

#### 顺带修掉一个真 bug（探针发现的）

`render_scalar_row` 里按 `index` 取 `inspect_scalar_open[index]`，而 `inspect_selection`
只初始化了 `inspect_block_localized` —— 多标量的字符一选中就
`index out of bounds: the len is 0 but the index is 0`，整个进程 abort。
`inspect_selection` 现在把两个向量一起按标量数建好，取值处也改成
`.get(index).copied().unwrap_or(false)`。**这是这一轮唯一的 panic**，
是截图探针跑多标量用例时抓到的 —— 只看「进程存活」看不出来，因为它崩在交互之后。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| 大字形不是衬线体 | 上游 `.fontDescriptor.withDesign(.serif)`，64pt。主题只有 `font_family` 与 `mono_font_family`，没有衬线一族，所以用界面字体。 |
| 字形没有文本选择的装饰 | 上游把每个 code point 放进描边框、`textSelection(.enabled)`。GPUI 的 `div` 不可选。 |
| 面板宽度不是内容自适应 | 上游 `intrinsicContentSize` 定宽；GPUI 里由内容与 `Positioner` 的视口夹取共同决定。 |
| 没有 `⌘I` 之外的入口 | 上游的 popover 还会 `showFindIndicator` 闪一下选中范围；GPUI 没有那个 API。 |

验收：**9 条新测试**（588 = 579 + 9）——core 的 `unicode_tables` 2 条（区间升序不重叠、
几个实测值）、`charinfo` 7 条（控制字符的 Control Picture、变体不是复杂字符、
复杂字符报标量数、无名角色没有标题、Code Point 行的代理对、Version 行、
deprecated 标志）。
全工作区 **588** 项测试全绿、clippy 零自有警告、生成器幂等（`menu.rs` `d72a9524` /
`keymap.rs` `75c5c9e0` 未变；`unicode_tables.rs` 连跑两次 sha256 不变）、
探针已移除（`git diff | grep -c PROBE` = 0）、冒烟存活 8 秒且 stdout/stderr 各 0 字节。
**五种情形逐一截了应用窗口核对**：ASCII（`A`）、变体（`✔️` → `HEAVY CHECK MARK
(Emoji Style)` + 两行标量）、复杂（`🏴☠️` → `<a letter consisting of 4 characters>`
+ 四行标量）、控制字符（`\0` → 灰的 `␀` + `NULL`）、未分配（`U+34000` → `Unknown`
+ 代理对 `D890 DC00` + `No Block` 禁用按钮 + 没有 Version 行）。
行数 37,284 → 39,741（`unicode_tables.rs` 1903、`charinfo.rs` 1439、`workspace.rs` 5429）。

### 8.18 自定义包围 —— 以及五个内置包围一直包错了对象 ✅

`Text ▸ Surround Selection With ▸ Custom…`（⇧⌘L）是**文本菜单最后一个占位提示**，
触发时在状态栏说「Custom surrounds are not implemented yet」。这一轮把它做出来，
顺手发现**同菜单里那五个内置命令一直在包行，而上游包的是选区**。

#### 上游的 sheet

```swift
@IBAction func surroundSelection(_ sender: Any?) {
    self.window?.beginSheet {
        CustomSurroundView(pair: self.customSurroundPair) { [weak self] pair in
            self?.surroundSelections(begin: pair.begin, end: pair.end)
            self?.customSurroundPair = pair
        }
        .scenePadding()
    }
}
```

`CustomSurroundView` 是三行东西：`Surround with:`（semibold）、
`Begin:` 与 `End:` 两个 48pt 输入框（`End` 的 placeholder 是 `Begin` 的值），
再加一对等宽按钮（Cancel / OK）。提交规则两条：

- **begin 为空不是一对**（上游 `guard !begin.isEmpty else { return NSSound.beep() }`）；
- **end 为空表示「和 begin 一样」**，于是 `"` 打一次就得到 `"…"`。

SubText 的两处有意偏差：begin 为空时**把 OK 置灰**而不是让按钮按下去再响一声
（同一条规则，多一个看得见的理由），`End` 的 placeholder **跟着 `Begin` 走**
（上游是构造时传 `prompt:`，打开后就冻住了）。配对存在
`Settings::custom_surround_begin/end`，对应上游的两个 `UserDefaults` 键。

#### 顺带查出的真 bug：包围的是行，不是选区

SubText 原来调用的是自己写的 `textops::surround_lines` —— 「把选中的**每一行**
用前后缀包起来，空行跳过」。上游的 `surroundSelections(begin:end:)` 走的是
`String.surround(in: selectedRanges, begin:end:)`，包的是**选区本身**。

上游自己的 fixture 把这件事钉死了（`StringEditingTests.surround`）：

```
"foo\nbar\nbaz"  +  ranges [0..<3, 4..<4, 8..<11]  +  "<" ">"
  →  strings         ["<foo>", "<>", "<baz>"]
  →  applying(…)     "<foo>\n<>bar\n<baz>"
```

两个后果，都是用户能看见的：

| 情形 | SubText 原来 | 上游 |
| --- | --- | --- |
| `hello world` 里只选中 `world`，按 ⇧⌘9 | `(hello world)` —— 整行被包 | `hello (world)` |
| 没有选区、只有一个光标，按 ⌘' | 整行被包成 `'…'` | 在光标处插入 `''`，光标落在两半中间 |

第二条尤其重要：`rangesForUserTextChange` 返回的是 `insertionRanges`，
光标就是一个**空 range**，而空 range 和别的 range 一样处理 —— 所以那五个内置命令
本来也是「打一对引号」的快捷键。新函数 `textops::surround` 就是照这个语义写的，
`surround_lines` 与它的测试一并删掉（没有别的调用者，也没有别的上游对应物）。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| 对话框有标题 | 上游的 sheet 没有标题（一个光秃秃的 `beginSheet { … }`）。GPUI 的 `Dialog` 要一个，用了 *Custom Surround* —— 与 §8.11 的 *Encoding List* 同一条。 |
| begin 为空时按钮置灰而不是响一声 | 同一条规则，多一个看得见的理由。Enter 走的是对话框自己的动作而不是那个按钮，所以 `submit()` 里**再查一次**。 |
| 记住的是一对字符串，不是每个文本视图一份 | 上游除了 `UserDefaults` 还在 `EditorTextView` 上留一份 `customSurroundPair`（每个文档窗口一份）。两者在提交时同时写、内容总是一样，所以 SubText 只留了持久化的那一份。 |

验收：**5 条新测试**（593 = 588 + 5）——core 的 `surround_wraps_the_selection_not_the_line`
（上游 fixture 的三种 range）、`surround_keeps_the_delimiters_off_a_multibyte_boundary`、
`a_custom_surround_pair_can_be_anything`；app 的 `an_empty_beginning_is_not_a_pair`、
`an_empty_end_means_the_same_as_the_beginning`。
全工作区 **593** 项测试全绿、clippy 零自有警告、两个生成器都幂等、
探针已移除（`git diff | grep -c PROBE` = 0）、冒烟存活且 stdout/stderr 各 0 字节。
**三种情形截了应用窗口核对**：sheet 打开（`Begin:`/`End:` 两个框、OK 因为 begin 为空而置灰）、
提交后正文变成 `hello **world**`（**只包选区**，行模式的旧实现会得到 `**hello world**`）、
重开 sheet（两个框带上次的 `**`，OK 可用），并核对了 `Settings.json` 里
`custom_surround_begin/end` 都写成了 `**`。
行数 39,741 → 40,087。

### 8.19 高级计数按上游重做成「选项 + 胶囊」 ✅

`Text ▸ Advanced Character Count…` 在 SubText 里原来是一个**静态对话框**（标题
*Document Statistics*，九行固定的数字），而它上游是一个**带选项的活计数器**。
这一轮把它整个换掉。

#### 上游的三个部件

1. **一个 sheet**（`CharacterCountOptionsSheetView`）：一份选项面板 + 一对按钮，
   确认按钮写的是 **Start**。
2. **一颗胶囊**（`AdvancedCharacterCounterView`）：浮在正文右上角，
   左边是计数、右边一个齿轮；齿轮打开 **popover**，里面是**同一份选项面板** ——
   一边看数字一边调选项。右键菜单两项：*Copy*（复制那个数字）与 *Stop Count*。
3. **一份选项面板**（`CharacterCountOptionsView`），三个 whitespace 复选框 +
   *Unit* 菜单 +（选到 Byte 时）*Encoding* 菜单 +（不是字形簇时）*Normalization* 开关与菜单。

计数本身是**派生的**：有选区数选区，没有就数整篇（上游 `counter.count`），
所以打字时它自己就跟着走，不需要谁去通知它。

#### 算法：`CharacterCountOptions::count`

上游的 `String.count(options:)`，顺序就是面板上复选框的顺序：

```
空串 → 0（先于任何变换，所以空文档是 0 字节而不是「失败」）
忽略换行 → 去掉 \R（\r\n | \n | \v | \f | \r | NEL | LS | PS）
忽略空白 → 去掉 [\t\p{Zs}]（**不含换行**，这正是两个开关能分开的原因）
连续空白算一个 → 把 [\t\n\f\r\p{Z}]{2,} 折成一个空格（两个忽略都开时这个开关是禁用的）
规范化 → 按所选形式
再按单位数：字形簇 / 标量 / UTF-16 / 字节（字节是唯一会失败的：编不出来就是 nil）
```

两个容易抄错的点：**ICU 的 `\s` 是 `[\t\n\f\r\p{Z}]`，不是 Rust 的 `\p{White_Space}`**
（后者多算垂直制表与 NEL），以及 `\R` **比编辑器认得的六种换行符更宽**（多出 `\v` 与 `\f`）。
两处都写成显式的字符类，并各有一条测试盯着。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| ~~规范化菜单只有 4 项，上游 7 项~~ | **§16 关掉了**：case fold 表与 `Default_Ignorable_Code_Point` 由 `tools/generate_unicode_tables.swift` 从 Foundation 生成，七种形态全部可用，计数面板与菜单都列全七项。 |
| ~~胶囊不能拖动~~ | **§13.7 关掉了**：拖动已做（纯函数 `drag_capsule_offset` + 指针位置差累加）；拖到窗口外仍未做，现由编辑区裁剪。 |
| 没有 macOS 26 的玻璃效果 | 上游 `.glassEffect(in: .capsule)`。用主题的 `popover` 底色 + 描边 + 阴影，读起来是同一颗胶囊。 |

验收：**9 条新测试**（602 = 593 + 9）——core 的
`the_whitespace_options_narrow_the_count`（上游 `AdvancedCountingTests` 的六个期望）、
`the_unit_changes_what_is_counted`、`normalization_is_applied_before_the_unit_is_read`、
`the_byte_unit_can_fail`、`the_line_endings_the_count_drops_are_icurs_r_not_the_editors_six`；
app 的 `the_byte_unit_is_spelled_out_and_the_rest_are_characters`、
`the_count_is_grouped_like_the_platform_groups_it`、
`the_normalization_menu_offers_only_the_forms_this_build_can_apply`、
`every_unit_and_every_encoding_is_offered`。
全工作区 **602** 项测试全绿、clippy 零自有警告、两个生成器都幂等、
探针已移除（`git diff | grep -c PROBE` = 0）、冒烟存活且 stdout/stderr 各 0 字节。
**五种情形截了应用窗口核对**：Start sheet（三个复选框 + Unit 菜单 + 说明 + Cancel/Start）、
胶囊数选区（`5 character(s)`）、切成 Byte（`5 bytes`）、选到 ASCII 编不出的日文
（红三角 + `failed`）、齿轮 popover（同一份选项面板）。
行数 40,087 → 41,117（`count_panel.rs` 508）。

### 8.20 补全 —— 以及三个被 base64 吃掉的快捷键 ✅

`Edit ▸ Complete`（⌥⎋）此前在状态栏说「That selection command is not implemented yet」，
Mode 面板里那三个补全开关（*Standard words* / *Words in document* / *Words defined in
syntax*）**没有任何代码读** —— 与 BOM 开关、状态栏六开关同一类缺陷。这一轮把补全做出来，
三个开关里的两个真的生效了。

#### 上游的候选算法

`EditorTextView.completions(forPartialWordRange:indexOfSelectedItem:)`，两个来源：

```
partialWord = 光标处的词
文档里的词   ← 正则 \b<转义的 partial>\w+\b 扫全文（**大小写敏感**）
语法定义的词 ← 语法 Completion.json 里以 partial 开头（**大小写不敏感**）
去重 → 只剩一个候选且它就是输入本身时不显示
```

**要补全的那一段**（`rangeForUserCompletion`）是两段叠出来的，两段都**实测**过
（`clang`/`swiftc` 起一个真的 `NSTextView` 问它）：

1. **AppKit 自己的**：光标前那串字母、数字、`_`、**`.`**。实测 `a.b` 给整串、
   `@inter` 给 `inter`、组合附标跟着它附着的字母走。
2. **上游再往左扩**，条件是「补全还接得下去」：字母数字、`_`、以及**语法补全词的
   首字符**。它的集合里**没有 `.`**，所以这一段其实是**缩短** AppKit 的答案 ——
   `a.b` 只补 `b`。实测也确认了：`@inter` 即使语法里有 `@interface` 也只补 `inter`，
   因为「没有该停的字符」时它原样返回 AppKit 的答案。

插入后：**词里有括号就选中括号里面**（`foo()` → 光标停在括号中间），
上游 `insertCompletion` 的贪心正则语义。

#### 顺带查出：三个快捷键被 base64 吃掉了

Storyboard 里凡是**控制字符**做键位的地方，Interface Builder 不能写成 XML 属性，
就存成 `<string key="keyEquivalent" base64-UTF8="YES">`。当初提取 `menu.json` 时没解这层，
于是三条键位读成了空串，`keymap.rs` 里一直少三条：

| 菜单项 | 上游 | 之前 | 现在 |
| --- | --- | --- | --- |
| Edit ▸ Delete | ⌘⌫（`CA` = 0x08） | 无 | ✅ |
| Edit ▸ Delete Line | ⇧⌘⌫（`CA`） | 无 | ✅ |
| Edit ▸ Complete | ⌥⎋（`Gw` = 0x1B） | 无 | ✅ |

**`Delete Line` 那条最刺眼**：命令本身早就能用，只是快捷键丢了。
生成器的 `NAMED_KEYS` 现在多两个控制字符（`backspace` / `escape`），
快捷键表从 72 条变成 **75 条**。

`Edit ▸ Delete` 也顺手做实了：它此前在状态栏说「Handled by the text engine」，
而 AppKit 的文本视图**并不**绑定 ⌘⌫ —— 绑上它反而会把按键变成一句提示。
上游的 `delete:` 就是「删选区，否则删光标前一个字符」，所以 SubText 现在真的删
（`textops::delete_backward`，单位是**扩展字形簇**：⌘⌫ 在 `👍🏻` 后面一次删掉整个）。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| 候选列表没有虚拟化 | 上游是 AppKit 的弹出列表；SubText 用一列普通行放进 `max_h` + 滚动。行的数量由共享前缀的词数决定，通常很小。 |
| 没有 IME 合成态的判断 | 上游 `performCompletion` 会先问 `hasMarkedText()`，正在拼字时不弹。GPUI 的编辑器不暴露这个状态。 |
| `Standard words` 依旧是关的 | AppKit 的系统词表在系统文本引擎里，Rust 侧够不着 —— Mode 面板早就把它禁用并写了理由，这一轮没有改变这一点。 |
| 查找指示器没有淡出 | 上游 `showFindIndicator` 的黄色标记会淡出；SubText 用文字装饰（`TextDecoration`）画背景，只能整块出现与消失 —— 淡出要逐帧重绘整行，装饰做不到。 |
| 增量搜索不把全部匹配涂灰 | 上游增量搜索会把所有匹配涂成 `.unemphasizedSelectedTextBackgroundColor`，并在窗口失焦或面板关闭时取消；SubText 只移动光标 + 闪当前匹配，全部匹配只在 *Find All* 表里体现。 |
| ~~括号配对闪烁未做~~ | **§13.4 关掉了**：`textops::matching_symbol_pair` + `on_pane_changed` 的闪烁；差别是只在编辑后闪、不在纯光标移动时闪（编辑器不报后者）。 |
| 菜单项不能按状态置灰 | 上游用 `NSMenuItem` 的 `validateUserInterfaceItem` 让 *Straighten Quotes*（选区为空时）与大纲导航（无条目时）变灰；GPUI 的 `MenuItem` 是**构造时**决定 `disabled`，且 `Action` 变体的字段私有、没有 action 访问器 —— 构造完就再也认不出哪一条是哪个命令。所以 SubText 只能让命令**照常可点**、由 dispatch 在状态栏说明为什么不动（与「未实现的命令在状态栏说明原因」同一条规则）。真要置灰得改 `tools/generate_menu.py`，让生成表接收运行期状态 |
| 警告检查器不高亮编辑器里的全部问题字符 | 上游扫描完会把所有不兼容范围涂成 `.unemphasizedSelectedTextBackgroundColor`；SubText 只在表里列出来，编辑器里没有任何标记（`TextDecorationCollection` 已具备这个能力，尚未接） |
| 粘贴也可能弹出自动补全 | 上游从 `insertText` 触发，粘贴走的是另一条路；SubText 只看缓冲区是否**变长**（编辑器的 `Change` 事件不带编辑来源），所以粘贴到词尾时列表也会在 250ms 后弹出。撤销与删除不会（缓冲区变短）。 |

验收：**12 条新测试**（614 = 602 + 12）——core 的 `completion` 10 条
（词范围的两段与四个实测向量、语法首字符决定停在哪里、文档词与语法词、一字符符号
不搜全文、去重与顺序、单候选等于输入、无来源、括号内定位、自动补全的守卫）与
`textops` 的 2 条（删选区/删前一个字符、按字形簇删）。
全工作区 **614** 项测试全绿、clippy 零自有警告、生成器幂等、
探针已移除（`git diff | grep -c PROBE` = 0）、冒烟存活且 stdout/stderr 各 0 字节。
**截了应用窗口核对**：在 `foo fooBar food` 的光标后按 ⌥⎋，弹出三行候选、
首行高亮、贴在光标下方。
行数 41,117 → 41,805（`completion.rs` 361）。

### 8.21 警告检查器按上游重排成两栏 —— 以及一个会写坏文件的保存路径 ✅

`Inspector ▸ Warnings` 在 SubText 里是**一列自己编的提示文字**（混用换行符、U+FFFD、
行尾空白、编不出来的 BOM）。上游不是一列文字，是 **`VSplitView` 的两个面板**，
各带标题、一句状态和一个**表格**。

#### 上游的两个面板

```
Incompatible Characters     Line │ Character │ Converted
  Found N incompatible characters. / No issues found.
Inconsistent Line Endings   Line │ Line Ending
  Found N line endings other than LF. / No issues found.
```

- 标题 12pt semibold 次级色；状态行在**没有问题时**才用次级色。
- 表格：`.tableStyle(.bordered)`、圆角 8、`controlSize(.small)`，行号列**右对齐**且用
  tabular 数字；点一行把编辑器选区放到那个位置并居中。
- 「不兼容字符」只在**编码不是 Unicode** 且文本非空时才有内容 —— 这是上游自己的守卫。

#### 「不兼容」的判定：有损往返 + 二分

`String.charactersIncompatible(with:)`：把一段文字**有损编码**再**按同一编码解码**，
两者严格不等就是有问题；一段里如果不止一个字符，就**对半切开递归**，直到把出问题的
字符单独隔离出来。两种问题一条规则一起抓：编码装不下的字符，以及编码装得下但**写出去
会变成另一个字符**的（Shift-JIS 的 `\` → `＼`）。

二分是必须的：往返是编解码器调用，逐字符试在大文件上慢得不能接受，而绝大多数文档几乎
全是兼容字符。SubText 的扫描结果**按内容哈希记忆**（键是缓冲区哈希 + 编码），
所以每帧渲染不会重扫。

#### 顺带查出一个会写坏文件的 bug

`Document::save` → `FileEncoding::encode()` **丢掉了 `had_errors` 标志**。于是把一份带
emoji 的文档按 Shift-JIS 保存，磁盘上会**静默**出现 `&#65533;`（encoding_rs 对有损替换
写的是数字字符引用），而文件看起来保存成功了。上游的 `LossyEncodingError` 会拦住它。

现在保存路径会拒绝并报出上游那句话（*The document contains characters incompatible
with "Japanese (Shift JIS)"*）。上游给的是三个选择（*Save Available Text* / *Change
Encoding* / *Cancel*），SubText 做的是「取消」那一个，并把「改编码」指到状态栏的编码
选择器上 —— 记账里写明了「照原样保存」没做。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| `Converted` 列显示的是 WHATWG 的替换 | encoding_rs 对有损替换写 `&#65533;`，Foundation 写 `?` / `＼`。**判定哪些字符不兼容两边的规则一样**，只是替换物不同 —— 与编码注册表里那 5 条 WHATWG 超集近似同源（§19 之前是 8 条）。 |
| 表格不能按列排序 | 上游的表头可点排序。这里用组件库里无状态的 `Table`（行数是「正在用遗留编码写的文档里的几个出问题的字符」，不需要虚拟化）。 |
| 表格横向滚动而不是压缩列 | `Table` 的单元格有最小宽度，三列塞不进窄检查器。上游的 SwiftUI `Table` 会压缩并截断。 |
| 点一行是滚入可见而不是居中 | 与大纲导航同一条：`EditorState` 没有居中接口。 |

验收：**9 条新测试**（623 = 614 + 9）——core 的 `warnings` 8 条（Unicode 编码与空文本
没有内容、编码装得下的文本没有内容、装不下的字符逐个列出、**连着的两个不会互相藏住**、
范围是字节偏移、不一致换行符的上游向量、CRLF 算一个、六种换行符都认）与 `document`
的 1 条（编不出来的文档不写盘、且磁盘上什么都没留下）。
全工作区 **623** 项测试全绿、clippy 零自有警告、生成器幂等、
探针已移除（`git diff | grep -c PROBE` = 0）、冒烟存活且 stdout/stderr 各 0 字节。
**截了应用窗口核对**：两个面板各带标题与状态行、两张表按列排好、
「Found 5 incompatible characters.」与「Found 1 line endings other than LF.」都对。
行数 41,805 → 42,382（`warnings.rs` 265）。

### 8.22 查找面板改成一个独立的浮动窗口 ✅

SubText 的查找栏是**窗口内的一条横条**（一行：查找框、替换框、计数、Previous / Next /
Replace / Replace All / 关闭）。上游不是横条 —— `FindPanelController` 是一个
**`NSPanel`**：

```swift
let window = NSPanel(contentViewController: FindPanelContentViewController())
window.styleMask = [.titled, .closable, .resizable, .utilityWindow]
window.level = .floating
window.title = "Find & Replace"
self.windowFrameAutosaveName = "Find Panel"
```

是**独立的浮动工具窗口**，标题 *Find & Replace*。它的内容也因此是一个纵向三段的
`NSSplitViewController` —— 两个字段、结果列表（默认收起）、按钮行 ——
窗口内的横条根本没有这些的位置。

#### 现在的面板

```
┌ alpha                        1/4 ⊗ ┐   44pt，圆角 7，描边
└────────────────────────────────────┘   （聚焦时描边变 ring 色）
┌ Replace with ──────────────────────┐   同上
└────────────────────────────────────┘
[Regular Expression] [Ignore Case] [In Selection]
[Find All] [Replace All]        …        [Replace] [◀] [▶]
```

- 两个字段 **44pt 高、圆角 7、描边**（上游 `.frame(minHeight: 44)` 与
  `RoundedRectangle(cornerRadius: 7).strokeBorder`）。
- 结果消息**在查找字段的尾随边缘上**，和清空按钮在一起（`[1/4] [⊗]`）——
  上游的 `FindPanelFieldAccessoryView` 就叠在字段上，而且
  **`if !self.text.isEmpty`：字段为空时什么都不画**。位置用 `index/count`
  （`1/4`），不是 `1 of 4` —— `positionMessage` 的 `defaultValue` 是
  `"\(index)/\(self.count)"`。没有当前匹配时是 `count matches`。
- 选项行是三个复选框，按钮行：`[Find All] [Replace All]` 靠左、`[Replace]` 与
  一对图标按钮靠右（上游的 `ControlGroup`，70pt 宽）。
- 窗口 520×190 居中打开，最小 420×150，标题 *Find & Replace*，用的是窗口自己的关闭键。

#### 三个「照抄注释会写错」的地方

这一轮把面板画出来之后，逐项与上游对齐时抓到三处 —— 都是**看起来对、其实不对**：

1. **消息格式是 `index/count`，不是 `index of count`。** 原来写的是
   `"{current} of {count}"`。上游 `FindResult.positionMessage` 的
   `defaultValue` 是 `"\(index)/\(self.count)"`（`FindResult+Localization.swift:57`）。
   这两个字符串在同一个位置上，但不是一回事。已加 4 条测试钉住
   （`1/4` / `4 matches` / 空 / 错误）。
2. **消息是字段的尾随附件，不是独立一行。** 原来在字段下面加了一行
   `h(rems(1.25))` 的文本 —— 上游没有这一行，它把附件叠在字段**里面**。
   改成 `Input::suffix()`：gpui-kit 的 `Input` 在挂了 suffix 时会同时给输入区
   加 `pr()`，正好是上游那个 `trailingInset`（`FindTextField` 用它把文本的
   尾随内边距撑开，免得查询被消息压住）。
3. **焦点必须给在面板自己的窗口里。** 原来 `show_find` 在**文档窗口**上调
   `focus_handle(cx).focus(window, cx)` —— 而 GPUI 的 `Window::focus` 是
   **按窗口存的**（`window.focus = Some(handle)`，`gpui-pre` `window.rs:509`）。
   于是文档窗口拿着一个它根本不画的句柄，面板的字段反而没有光标：⌘F 打开面板
   后键盘输入不会进查找框。改成在面板的窗口里给（新建路径在 `open_window`
   的 build 闭包里给，复用路径经 `AnyWindowHandle::update` 拿面板的 `Window`）。
   用探针读回来验证：`PROBE focus-in-panel: true`。

顺带发现字段是**双层边框**：上游只有一层（`strokeBorder(.separator)` 叠在
裁圆角的字段上），而 SubText 在外层 `div` 描边之外，`Input` 自己又画了一层
（`appearance` 默认开）。改成 `.appearance(false)`，由外层那层负责描边，
并按 `focus_handle().is_focused(window)` 把描边色在 `border` / `ring` 之间切换
—— 等价于上游的「分隔色描边 + exterior 焦点环」，而且只有一层。

#### 顺带补上 `In Selection`

上游那三个复选框的第三个是 **In Selection**（只在选区里找），SubText 没有这个设置 ——
它只有 *Whole Word*，而上游的 *Whole Word* 在高级选项弹层里。这一轮加了
`find_in_selection`：`refresh_matches` 的 scope 从 `0..text.len()` 换成选区
（**一行**），匹配仍然是整篇的偏移量，所以编辑器选它们时不需要换算。
`⌘E` / `⇧⌘E`（Use Selection for Find / Replace）也改成**顺带把面板带出来**。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| 没有结果列表 | 上游中间那一段是「Find All 之后列出所有匹配」的表格，默认收起。SubText 的 `find.matches` 已经在手，但没有渲染成列表；面板因此比上游矮。 |
| `Find All` 没有下拉 | 上游是一个「点击即查找、下拉给 *Highlight All* / *Select All*」的菜单。SubText 的编辑器没有多选，「Select All」无处可去，所以按钮是单动作的。 |
| 没有 `(?)` 正则速查与 `(…)` 高级选项弹层 | 上游字段行两端各有一个：`RegularExpressionReferenceView`（174 行）与 `FindSettingsView`（205 行，10 个开关）。SubText 的三个复选框已经覆盖其中三个，其余（忽略变音符、忽略宽度、正则单行/多行/Unicode 边界）没有对应实现。 |
| 没有 Recent Searches / Recent Replacements 历史菜单 | 上游两个字段的附件行左边各有一个 `HistoryMenu`（`⌘⌥F` 之类的 `defaultKey: .findHistory`，最多 64 字符截断 + *Clear Recent…*）。SubText 没有「最近查找」的持久化存储，所以附件行只有消息与清空按钮。 |
| 替换字段没有自己的结果消息 | 上游替换字段的附件显示 `.replace` 动作的结果（`"\(count) replaced"`）。SubText 的 `FindState` 只记查找结果，不记「刚才替换了几个」。 |
| 面板不记住窗口位置 | 上游 `windowFrameAutosaveName = "Find Panel"`。SubText 每次居中打开。 |

验收：**5 条新测试**（628 = 623 + 5）——core 的
`a_bounded_scope_still_reports_offsets_into_the_whole_text`（有界 scope 下匹配仍是
整篇的偏移，这正是 *In Selection* 成立的前提），加上 `find_panel` 里 4 条钉住消息
格式的 `result_message` 测试（`1/4` 不是 `1 of 4`）。
全工作区 **628** 项测试全绿、clippy 零自有警告、生成器幂等
（`menu.rs d72a9524` / `keymap.rs 36ecd219` 连跑两次不变）、
探针已移除（`git diff | grep -c PROBE` = 0）、冒烟存活且 stdout/stderr 各 0 字节。
**截了应用窗口核对**（临时探针在启动时打开面板，核对完即删）：`/tmp/winlist` 列出
`1536x971 sample.txt` 与 **`520x222 Find & Replace`**，后者画的是 44pt 的两个字段、
查找字段里的 `alpha` 与尾随的 `1/4` + ⊗、`Replace with` 占位、
三个复选框、以及 `[Find All] [Replace All] … [Replace] [◀] [▶]`；
查找字段的描边是 ring 色（有焦点）、替换字段是分隔色。
同一轮探针读出 `PROBE focus-in-panel: true`。
行数 42,688 → 42,819（`find_panel.rs` 282 → 379；口径同 FEATURE-MATRIX：
`find crates -name '*.rs'` 去掉生成的 `menu.rs` / `keymap.rs`）。

### 8.23 *Find All* 的结果列表 ✅

§8.22 把面板改成了独立窗口，但窗口中间那一段一直空着 —— 上游的
`FindPanelContentViewController` 是一个**三段**纵向 `NSSplitViewController`：

```swift
self.splitViewItems = [fieldViewItem, resultViewItem, buttonViewItem]
```

中间那段 `FindPanelResultView`（211 行）默认 `isCollapsed = true`，
只有 `Find All` 找到东西时才 `setResultShown(true)`，而且一开就是 200 点高
（`defaultResultViewHeight`）。这一段此前**没有画**，所以面板比上游矮 200 点。

#### 现在的中间那一段

```
[⌃]  Found 5 matches in “sample.txt.”
Find text: alpha
┌────────────────────────────────────────────┐
│     Line   Matched Text                    │
├────────────────────────────────────────────┤
│        1   alpha one                       │
│        2   beta alpha two                  │
│        4   alpha alpha three               │
│        4   alpha alpha three               │
│        6   long line alpha xxxxxxxxxxxx…   │
└────────────────────────────────────────────┘
```

- 表头行是 `[⌃] **Found N matches in “文件名.”**` —— `⌃` 是上游那个
  `chevron.up` 的折叠按钮（tooltip *Close find result.*），文件名取自活动文档。
- 第二行 `Find text: <查询>`。
- 表格两列：`Line`（1 基行号，**右对齐的窄栏**）与 `Matched Text`（尾截断）。
- 行高与字号跟 `findResultViewFontSize` 走（默认 11 点），右键出
  *Text Size ▸ Bigger / Smaller / Reset to Default*，与上游的表右键菜单同形。
- 点一行把编辑器选区放到那个匹配上。

#### 三个数字，和它们各自的口径

上游的 `FindAllMatch` 带四个字段，这一轮逐条搬了过来：

| 字段 | 上游来源 | 这里的实现 |
| --- | --- | --- |
| `range` | 匹配本身 | 同一批 `find.matches` |
| `lineNumber` | `LineCounter.lineNumber(at:)` | `textops::LineIndex`（**六种换行符**） |
| `inlineLocation` | `match.start - fragment.start` | 同一算式，注意它是**行内**偏移不是文档偏移 |
| `attributedLineString` | 行的内容，`clamped(around:maxLength:1024)` | `findresult::match_lines` |

两个容易抄错的地方，都用测试钉住了：

1. **行号是六种换行符的口径。** 上游 `LineCounter` 数的是
   `enumerateSubstrings(.byLines)` 给的，即 Foundation 的六种（LF / CR / CRLF /
   NEL / LS / PS）。`textops` 里已有的 `line_bounds` 只认三种 —— 那是
   `line_content_ranges`（⌃L 拆行）与各条行操作的口径，上游那几处也是 NSString 的
   三种。**两个问题、两个扫描器**：混用会让用 `\u{2028}` 写的文档里，结果表的行号
   与状态栏的行号对不上。新加的 `LineIndex` 是六种的那一个。
2. **表头的行内偏移是相对行的，不是相对文档的。** 上游 `inlineLocation`
   是 `matchedRange.location - lineFragmentRange.location`；单元格的头部截断
   （`truncatedHead(until:offset:)`，offset 16）只读这一个量。

`truncate_head` 按**字形簇**回退 16 个，不是按标量 —— 上游走
`enumerateSubstrings(.byComposedCharacterSequences)`，所以十个家庭 emoji
（每个 5 个标量）退 16 个簇是退掉 4 个 emoji，不是退到某个 emoji 中间。
测试 `head_truncation_counts_grapheme_clusters_not_scalars` 钉住这一条。

#### 顺带：窗口要跟着长高

上游的结果视图是一个 split item，打开就占 200 点，面板因此变高（而且可以拖）。
这里的窗口自己管自己的尺寸，所以 `find_all` 打开这一段时把面板长高
`FIND_PANEL_RESULT_HEIGHT`（200），折叠时收回。**两个方向都实测过**：
不折叠时窗口列表读到 `520x422`，折叠后 `520x222`（190 内容 + 200 + 33 标题栏）。

一处顺序陷阱：`⌘E` 之后紧接 `Find All` 时，结果先于面板窗口存在 ——
窗口是在 `show_find` 的 `defer` 里建的。所以「按结果调高度」这件事同时放在
建窗口之后那一步，而不只放在结果变化的地方。

#### 记账的偏差

| 偏差 | 说明 |
| --- | --- |
| 表格不支持多选 | 上游 `Table` 是 `Set<Match.ID>` 多选，且 `.copyable(...)` 让 ⌘C 复制选中行。SubText 用组件库里无状态的 `Table`（与警告检查器同一个），单选即「把编辑器选区放到那个匹配上」，没有多选与「复制选中行」。 |
| 表格不能按列排序 | 上游 `sortOrder` 可点表头排序。两列里行号本来就与文档顺序同序，所以排序唯一能改变的是「按匹配文本排」，而这里的 `Table` 没有排序。 |
| 单元格里没有匹配高亮 | 上游 `attributedLineString` 给每个捕获组背景着色（`highlightColors` 按捕获组数分解）。SubText 的 `line` 是纯文本，没有按组着色。 |
| 没有 `Text Size` 的标准菜单项通路 | 上游那三个命令同时挂在 View 菜单的 *Bigger Font* / *Smaller Font* / *Reset Font* 上（`onCommand`）。这里只有表格的右键菜单 —— 那三个菜单项作用于编辑器字号，不是结果表字号。 |

验收：**10 条新测试**（638 = 628 + 10）—— `findresult` 的十条：行号与行内偏移、
LS 也计入行号、CRLF 算一行、CRLF 中间的位置算上一行、1024 上限保留 64 字前导、
短行不动、头部截断的边界（正好 16 不动）、超过 16 才加省略号、
按字形簇而不是标量、行太短就整体保留。
全工作区 **638** 项测试全绿、clippy 零自有警告、生成器幂等、探针已移除、
冒烟存活且 stdout/stderr 各 0 字节。**截了应用窗口核对**（临时探针，核对完即删）：
结果表的表头与表体列宽对齐、行号右对齐在窄栏里、长行尾截断；
探针另读出 `PROBE row-click selection=31..36`（第三行是第 4 行的第一个 `alpha`）。
行数 42,819 → 43,493（`findresult.rs` 262）。

## 阶段 9 — 验证与发布 v0.2.0 ✅

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 9.1 | 全量测试 + clippy 零警告 | ✅（655 项 / 零警告） |
| 9.2 | 冒烟运行 + 打包 | ✅ 调试与 release 二进制各存活 7 秒、stdout/stderr 各 0 字节；`tools/package-macos.sh` 产出 `dist/SubText.app`（70 语法 / 14 主题 / plist ok / ad-hoc 签名）与 `dist/SubText-0.2.0-arm64.zip`，打包后的 bundle 再冒烟一次也存活。**§8.15 / §8.16 / §8.17 之后各重跑一遍**，同形（调试二进制存活 8–9 秒、输出为空）。**Windows / Linux 交叉检查未完成**，停在依赖的构建脚本上（缺 `llvm-rc` / `x86_64-linux-gnu-gcc`），见缺口表 |
| 9.3 | 更新 CHANGELOG、README、FEATURE-MATRIX | ✅ CHANGELOG 新增 `[0.2.0]`；README 的保真度表与测试数同步；FEATURE-MATRIX 的行数、编码三行、导航栏 / 状态栏 / 文稿检查器三行、统计同步 |
| 9.4 | 提交、打 `v0.2.0` 标签、重新打包 | ✅ 提交 `3795da1` 打标签后，§8.12–§8.22 依次落在其后。因为标签只在本地、尚未推送，每次都把它移到最新提交并按新源码重新打包，使标签、CHANGELOG 与 `dist/` 三者一致。**§8.15 落在 `26ac4df`、§8.16 落在 `b452c12`、§8.17 落在 `0466b04`、§8.18 落在 `dd2e2ba`、§8.19 落在 `e5b4a89`、§8.20 落在 `6c12abf`、§8.21 落在 `1ecca7e`、§8.22 落在 `a9bc177`、§8.23 落在 `73071fb`**，标签已移过去，release 二进制与 `dist/SubText.app` + `dist/SubText-0.2.0-arm64.zip` 都按它重建过。**§8.24 落在 `f3ef4e3`（实现）与 `2150f38`（发布文档同步：CHANGELOG 扩写 Find All 条目、测试数 651、缺口表清理三条已解决项），标签移到 `2150f38`**，release 二进制与 `dist/SubText.app` + `dist/SubText-0.2.0-arm64.zip` 按它重建，打包后的 bundle 再冒烟一次（存活 6 秒、stderr 0 字节）。**推送前不要移动已发布的标签** —— 这里只是因为还没有远端 |

---

## 阶段 10 — v0.3 重估后的文档安全网 ✅

上游 HEAD（2026-10-13）与 v0.2.0 的全面对照（评估于 2026-10-17）发现的最大缺口不在
面板，而在**文档生命周期**：关闭有未保存改动的文档没有任何确认（上游 `canClose`
会问 Save / Don't Save / Cancel），有损保存只有「取消」一条路（上游给
*Save Available Text* / *Review Incompatible Characters* / *Cancel* 三选）。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 10.1 | 关闭确认：`close_document` 在 `is_dirty` 时弹上游 `DocumentClosingAlert` 文案的对话框（Save / Don't Save / Cancel，Don't Save 为 destructive）；有损时 Save 变 *Save Available Text* 并在正文说明。命名文档保存成功即关；未命名文档打开保存面板，其结果异步到达、标签保持打开（再次点击关闭时文档已干净，直接关）——与上游「面板确认即关」的一步差异记缺口表。空文档与干净文档不打扰 | ✅ |
| 10.2 | 有损保存三选：core `Document` 加会话级 `allows_lossy_saving`（上游 `allowsLossySaving`），`save` 在有损且未允许时拒绝；`write_to` 的 `LossyEncoding` 分支弹上游 `DocumentSavingError` 文案的三选对话框，*Save Available Text* 置位后重试写盘，*Review Incompatible Characters* 打开 Warnings 检查器 | ✅ |
| 10.3 | core 测试：允许有损后写入替换物、第二次保存不再询问 | ✅ |

## 阶段 11 — v0.3 待排（重估清单，按价值排序）

**阶段收束（2026-10-18）**：11.1–11.8 全部落地（11.6 的置灰半与 11.8 的 NFKC Case-Fold 按各自理由记账），11.9 的两项经实测判为不做。清单已清空，下一步由缺口表驱动。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 11.1 | 自动补全 *Suggest completions while typing*：`on_pane_changed` 在缓冲区**变长**时重启 250ms 定时器（`Task` 丢弃即取消 = 上游 `Debouncer`），到点后重跑同一组守卫再开列表；守卫是 core 的 `should_complete_automatically`，按上游 `performCompletion` 的四条（选区为空、词长 ≥ 3、光标前非空白、光标后非字母数字），且长度改为量**词**而不是整段前缀（此前把 `a bc` 判成可补全）。接受补全后取消待触发的定时器（上游 `insertCompletion` 不重新装弹），Esc 同样取消。Mode 面板的 *Suggest completions while typing* 开关解除禁用，*Standard words* 补上禁用 + 理由 | ✅ |
| 11.2 | Find All 按钮的下拉：`DropdownButton`（上游 SwiftUI `Menu(primaryAction:)` 的等价物）——主体点击查找，caret 菜单给 *Highlight All*（`highlight_all`）与 *Select All*（§13.8 起可用：把每个匹配放进编辑器的多重选择） | ✅ |
| 11.3 | 查找面板记住窗口位置与大小：`Settings.find_panel_frame`（x/y/w/h），`show_find` 新建路径以 `WindowBounds::Windowed` 恢复、激活与 `resize_find_panel` 时记录（上游由 macOS 自动存，SubText 在 workspace 触碰面板的时刻存）。探针实测：存储帧 [700,422,520,222] 重启后 origin/size 逐一恢复 | ✅ |
| 11.4 | 警告检查器按列排序与窄窗布局：两张表各自记 `sort`（上游两个 `@State sortOrder`，互不影响），点表头同列反向、换列从升序开始；活动列带 ▲/▼；排序是**稳定排序 + 反转**（等于上游的 `KeyPathComparator` 降序，平局也一致），Line 按**数字**比较（`2` 在 `10` 前，字符串比会反）；*Character* 列对不可见类别（控制/空白/行段分隔）显示 `U+XXXX`（上游按 Unicode general category，Rust 侧用 `is_control/is_whitespace` 覆盖同样四类）；点行高亮并选中编辑器（上游 `Table(selection:)`）。**窄窗**：表格改为在面板剩余高度内双向滚动，行不再溢出到下一节 | ✅ |
| 11.5 | 查找指示器（上游 `showFindIndicator`）：每处编辑器一个 `TextDecorationCollection`，闪一下就是把匹配范围设成 `theme().yellow` α0.55 的**文字背景**（在字形之后，文字保持本色），700 ms 后清掉；每次闪带一个编号，旧计时器不会抹掉新标记。接在上游的四条路径上：查找下一个/上一个、点 *Find All* 结果行（都经 `select_match`）、文件夹查找跳转（`open_and_select`）、Inspect Character（先闪再弹 popover）。**顺带补上增量搜索漏掉的一半**：上游 `find(forward:isIncremental:)` 会选中匹配并闪，SubText 之前只更新计数；现在停止输入 200 ms 后跑一遍（上游 `Task.sleep(0.2)` 去抖）、把光标移到光标处或之后的匹配（`includingSelection`）并在无匹配时按 wrap 设置回到第一个，`find.current` 仍不设（上游增量传 `matchedRange = nil`） | ✅ |
| 11.6 | **命令覆盖门禁**（`menu_contract.rs`，随 `cargo test` 常设）：把三段链条读成文本并两两比对 —— 生成表点名的 action ⊆ bridge 的绑定表 ⊆ dispatch 的分支名。四条断言：① 解析器读到的东西有下限（解析器改形态时**响亮失败**而不是空差分）② 每个菜单 action 都有绑定 ③ 每个绑定名都有分支 ④ 只作例外的清单**不得变成化石**（第一次运行它就判定我为引擎命令写的例外表是多余的 —— 那些名字在 dispatch 里确有分支）。注入验证两向：改掉一个分支名 ⇒ ③ 红；删一条绑定 ⇒ ② 红。**置灰这半未做**：GPUI 的 `MenuItem::Action` 字段私有、也没有 action 访问器，构造后的条目无法按命令定位，`disabled(bool)` 只能在构造时给 —— 要按选区状态置灰，只能让生成表接收状态（改生成器），属设计决定，见缺口表 | ✅ |
| 11.7 | 文档检查器 `Tags` 行：core 新增 `FinderTag` / `FinderColor` 与 `parse_finder_tags` —— 读 `com.apple.metadata:_kMDItemUserTags` 扩展属性（`getxattr` 两次：先问长度再取值），值是 **binary plist** 的字符串数组，每条 `"名字"` 或 `"名字\n颜色序号"`；自带一个只认「根为字符串数组」的 bplist 读取器（`bplist00` 头 + trailer 四个数 + 偏移表 + `0x5n`/`0x6n` 两种字符串），**不加依赖**。颜色序号 1..7 对应灰绿紫蓝黄红橙，越界一律无色（上游同）。UI：File 段在 Size 与 Permissions 之间，右侧右对齐**可换行**的「圆点 + 名字」，圆点 = 82% 不透明填充 + 同色描边，无色标签画空心圈；无标签画 tertiary 色的 `–`（上游 `Text.none`）。标签颜色是 Finder 调色板而非主题色，记为第 4 处颜色字面量例外 | ✅ |
| 11.8 | Unicode 规范化的 Apple 形态：**Modified NFD** 与 **Modified NFC** 已做 —— 前者 = 逐字符 NFD **但跳过** HFS+ 保留原样的三段（U+2000–2FFF / U+F900–FAFF / U+2F800–2FA1F），再规范排序；后者 = 上游 `precomposedStringWithHFSPlusMapping` 的规则本身：把「非 Full_Composition_Exclusion」的**极大连续段**各做一次 NFC，排除字符原样穿过。两个算法都先用 swift 探针实测 `CFStringGetFileSystemRepresentation` 与上游那段正则的输出来对齐（Ω/K/Å/CJK 兼容汉字不分解、排除字符是屏障、`a U+0301 U+0316` 要重排）。`Full_Composition_Exclusion` 不查表而是**推**：无分解 → 不算；单例分解 / 首字符非起始符 / 分解后组合不回自己 → 算。**NFKC Case-Fold 当时拒做**（全量 case fold 是 `CaseFolding.txt` 那张表，`to_lowercase` 是另一个映射 —— `ß` 不会变成 `ss`）；**§16 用生成的表补上了** | ✅（3/3） |
| 11.9 | 补全候选列表虚拟化与 IME 合成态：**两项都判定不做，调查结论入账（工作树无残留）**。IME：编辑器内部确有 `ime_marked_range`，但字段是 `pub(super)`、没有任何访问器，`InputEvent` 也只有 `Change` / `PressEnter` / `Focus` / `Blur` —— 应用侧无从询问是否正在拼字。虚拟化：改用 `uniform_list` 后，它按首个条目的**测量高度**布局，而在弹窗里测到的是内边距高度（4px、内容高度 0），行全部重叠；显式给行 `.h(1.25rem)` 与让内容自然测量两版都试过，表现相同，已回退到原来的普通列。共享前缀的候选通常只有几十条，不值得为它改造布局 | 不做（记账） |

---

## 阶段 12 — 验证与发布 v0.3.0

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 12.1 | 全量测试 + clippy 零警告（655 项） | ✅ |
| 12.2 | CHANGELOG / README / FEATURE-MATRIX 同步 | ✅ |
| 12.3 | 打包 `dist/SubText.app` + zip，打包后 bundle 冒烟 | ✅ |
| 12.4 | 提交、打 `v0.3.0` 标签 | ✅ |

---

## 阶段 13 — 重估后的「临时标记」与缺口表对齐

**重估（2026-10-18）**：阶段 11 清空后重新逐条对照上游，抓到两类问题。

1. **缺口表里有 6 条早已做掉却没销账**：自动补全、警告表排序、文档检查器 `Tags` 行、
   Inspect Character 的闪一下、规范化菜单项数、查找面板帧记忆。一份说谎的缺口表比没有
   缺口表更糟 —— 它会让人重做已经做过的事，也会把真正剩下的问题埋在过时条目里。
2. **上游的「临时标记」只做了一半**。§11.5 做的是**一次性**的黄闪（`showFindIndicator`）；
   上游还有一族**持续到某个事件为止的灰底**（`.unemphasizedSelectedTextBackgroundColor`）：
   增量搜索时每个匹配的灰底、警告检查器列出的每个问题字符的灰底。两者是不同的东西，
   前者是动画，后者是状态。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 13.1 | 缺口表对齐：删 6 条过时行、改写 1 条（警告表滚动）、补 3 条（括号配对闪烁 / 指示器无淡出 / 菜单置灰） | ✅ |
| 13.2 | 增量搜索把**全部匹配**涂灰：`Pane` 加第二个 `TextDecorationCollection`（`marks`，与一次性的 `indicator` 分开，因为寿命不同），`run_incremental_search` 跑完就设；查询清空时清、查找面板窗口关闭时清（`App::on_window_closed` 比对 `WindowId`，这正是上游在面板关闭时调 `unhighlight(nil)` 的那一步） | ✅ |
| 13.3 | 警告检查器把**每个问题字符**涂灰：`show_inspector(Warnings)` 时按扫描结果设标记，切到别的面板时清除（上游在 `onDisappear` 清除） | ✅ |

**颜色**：上游是 `.unemphasizedSelectedTextBackgroundColor`。先用 `theme().tokens.selection`，
在浅色主题下几乎看不见（该令牌的 alpha 太低）；换成 `theme().muted` 后与 macOS 那块灰
一致。两次都截了图比较，不是猜的。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 13.4 | 括号配对闪烁：core 新增 `matching_symbol_pair`（给定括号的字节偏移，返回配对括号的**一字符范围**；按对计数嵌套，`()` `{}` `[]` 三对，与上游 `indexOfSymbolPair` 在本题上的分支一致），3 条测试（嵌套、不配对、多字节）。应用侧在 `on_pane_changed` 里、光标为空且紧跟在括号后面时，用 §11.5 的指示器闪出配对那个。**与上游的一处差别**：上游在每次选区变化时都跑（`didChangeSelection`），编辑器只报**编辑**不报光标移动，所以只在改动后闪 —— 打字 `(` 后 `)` 会亮，用箭头键移到括号旁不会 | ✅ |
| 13.5 | 菜单项按状态置灰（*Straighten Quotes*）：`MenuItem` 没有名称访问器，构造后认不出条目，所以由**生成器**把条件烘进去 —— `tools/generate_menu.py` 的 `GATED_ACTIONS` 表把 action 名映射到条件表达式，生成 `app_menus(state: &MenuGates)` 与 `.disabled(state.selection_empty)`。工作区用 `menu_selection_empty` 这一个布尔跟踪，`sync_menu_gates` 每帧只比较、**翻转时才重建菜单栏**（重建会重读脚本目录）。**关键发现**：编辑器只在 `InputEvent` 里报 Change/PressEnter/Focus/Blur，不报选区移动，但它在重绘时会 notify —— 于是 `cx.observe(editor, …)` 能看到光标与选区变化。**踩坑**：observe 是在我们**正在更新**编辑器时同步触发的，直接 `weak.update` 会撞 GPUI 的重入保护（探针一跑就 panic）；改成「排队 + 合并」（`cx.defer` + `Rc<Cell<bool>>`），一串重绘只比较一次。静态契约测试锁住「生成表里恰好一处按状态置灰、且是这条命令、且测的是工作区维护的字段」，注入验证过会红。**未做**：大纲导航两项的置灰 —— 它要判断「大纲有没有条目」，而每次 refresh 都解析一遍缓冲区不划算 | ✅（一条） |
| 13.6 | 查找指示器淡出：文字装饰不能逐帧动画（编辑器按状态重绘、不按时钟），所以做成**分步**淡出 —— `paint_find_indicator(range, factor)` 在 1 / 0.75 / 0.5 / 0.25 / 0 五档上重设同一个装饰，每档 175 ms，总时长仍是 700 ms（与原来「亮 700ms 后消失」一致）；每次闪仍带编号，旧计时器不会把新标记淡掉。探针把每档 factor 打到 stderr，实测序列 `1 → 0.75 → 0.5 → 0.25 → 0` | ✅ |
| 13.7 | 高级计数的胶囊可拖动：上游 `DraggableHostingView` 让读者把它拖到正文任何位置。胶囊锚在**右上角**，所以拖动的两个轴方向相反（右移减小右内边距、下移增大上偏移），算术抽成纯函数 `drag_capsule_offset` 并测试；位移按**指针在窗口里的前后位置差**累加，不做坐标系换算。停止计数后回到默认角落（上游也是新建一颗）。未做：拖出窗口边缘（上游可拖到窗口边），现由编辑区裁剪 | ✅ |
| 13.8 | `Find All ▸ Select All`：上游 `selectAllMatches` 把每个匹配范围赋给 `selectedRanges`。编辑器的 `add_selection` 一直存在，缺的只是填它的命令 —— 现在 `select_all_find_matches` 先重跑搜索，再把第一个匹配设为选区、其余逐个 *添加*，状态栏报 `N match(es) selected`，并把查询记入历史（与上游一致）。下拉里那项从禁用改为可点 | ✅ |

---

## 阶段 14 — 持续集成 ✅

仓库公开之后，两个门禁（`cargo test --workspace` 与 clippy 零警告）只在本机跑过。
这一阶段把它们搬上 GitHub Actions。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 14.1 | `.github/workflows/ci.yml`：push 到 `main` 与 PR 时，在 **macos-14** 上跑 `cargo test --workspace --locked` 与 `cargo clippy --workspace --all-targets --locked -- -D warnings`，带 `Swatinem/rust-cache` | ✅ |
| 14.2 | 只挂 macOS：那是唯一验证过的平台。Linux / Windows 的 GPUI 后端没跑过，挂一个必然红的 job 只会教人忽略红叉。这一条要等真做过交叉验证再改 | ✅（有意为之） |
| 14.3 | README 顶部加 CI 徽章；`Cargo.toml` 里占位的 `repository` 地址改成真实仓库 | ✅ |
| 14.4 | 跨目标类型检查：三个纯 Rust crate（core / syntax / theme）不依赖 GPUI，而 `cargo check` 不链接，所以在同一个 macos-14 job 里为 `x86_64-unknown-linux-gnu` 与 `x86_64-pc-windows-msvc` 各做一次检查 —— 覆盖它们里面的 `cfg(unix)` / `cfg(macos)` 与回退分支（例如 Finder 标签的 macOS 专属读取与非 macOS 的空返回）。**明确不覆盖 `subtext-app`**：那需要 Linux/Windows 的 C 工具链，Mac runner 给不了 | ✅ |

**第一次跑就抓到一个本地看不见的问题**：runner 的 `stable` 比本机的 1.96.1 新，clippy 报了
`chunks_exact` 的常量块宽（`subtext-core` 三处：UTF-16 两处、UTF-32 一处）。改用
`as_chunks::<N>()` —— 常量宽度时它同时给出余数，正好替掉调用方自己算的 `is_multiple_of`；
编码测试全过，行为未变。**这正是 CI 的价值**：本地工具链的 lint 集合不是全部。

---

## 阶段 15 — 关闭流程的保存，与三行说谎的记账

**重估（2026-10-19）**：阶段 14 之后又逐条核对缺口表，抓到两类问题。

1. **一条真 bug**：关闭一个有未保存改动的文档时选 *Save*，对**未命名**文档什么都不写 ——
   处理器调的是 `write_to(None)`，而 `Document::save(None)` 对没有路径的文档返回
   `Write { path: "Untitled", "no path" }`，只在状态栏留一句错误。对**有名**文档它会写，
   但写的是 `self.active` 那一个，而被关闭的标签不一定是前台那个。
2. **四行假缺口**：自动补全（§11.1 已做，开关也已接上）、*Straighten Quotes* 置灰
   （§13.5 已做）、大纲 `title` 层级（~~上游那段 `normalize` 生产代码根本不调用~~ —
   **这条判断是错的**，见下）、「生成表里每个命令都要有人在 `dispatch` 里认领」没有常设门禁
   （`menu_contract.rs` 早就是那道门禁：menu → bridge → dispatch 三段按名字比，还带解析器地板值）。

**更正（§20）**：`OutlinePolicy.normalize` **确实在生产路径上**。当时的核查只看了
`OutlineInspectorView`（它直接吃 `syntaxController.outlineItems`），而归一化发生在**上一层**：
`Syntax.outlineParser` → `RegexOutlineParser.parseOutline` → `policy.normalize(items)` →
`normalizedLevels`。教训与同节末尾那条一样，只是方向相反：**没查到调用点，可能是因为只看了
一层**。`title` 的层级、跳级标题的压缩，都由那段代码决定，SubText 到 §20 才补上。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 15.1 | 保存与关闭按**文档身份**走：`save_document(id, as_new_path, close_after)` / `write_document(id, target, close_after)`，`save()` 只是「对前台那个调用它」。关闭弹窗的 *Save* 现在调 `save_document(id, false, true)`：有名文档同步写完即关，未命名文档把 `close_after` 一路带进保存面板的回调，面板给出路径后才写、才关；面板被取消就什么都不发生（意图不落盘、不留状态，所以之后的 ⌘S 不会被「顺手关掉」） | ✅ |
| 15.2 | lossy 弹窗同样接 `id` 与 `close_after`：*Save Available Text* 写的是那个文档而不是前台那个，写完仍会完成关闭 | ✅ |
| 15.3 | 缺口表假账改真：删四条已过时的，`title` 那条改成带证据的「不是缺口」 | ✅ |

**验证**：探针开了两个文件、把前台切到第一个、弄脏第二个，再走 `save_document(id, false, true)`。
日志 `docs=4 → 3`、`disk="two changed\n"`、`still_open=false` —— 写的是**被关闭的那个**（按位置保存会写错文档），
写盘与关闭都发生。未命名分支要真的弹系统保存面板，本机无法自动应答，只做了「取消即无动作」的代码路径核对。
另加一条 core 测试 `an_untitled_document_refuses_to_save_without_a_path`：把一个未命名文档
交给 `save(None)` 必须被拒绝且仍是脏的 —— 这正是旧代码静默失败的那条不变量。

---

## 阶段 16 — 第七种规范化形态（NFKC Case-Fold）

上游的 `Text ▸ Unicode Normalizations` 有七项，SubText 的菜单也列七项，但最后一项
自 §11.8 起是**空壳**：点了只在状态栏说明「需要 CaseFolding.txt」。这一阶段把它做实。

**数据从哪来。** 全量 case fold 是表不是算法（`ß → ss`，`to_lowercase` 给的是 `ß`），
`Default_Ignorable_Code_Point` 是属性表。两者 Foundation 都有，而 Foundation 正是上游用的那一个：
`tools/generate_unicode_tables.swift` 现在额外产出

- `CASE_FOLD`：**1552 条**，逐标量测 `String.folding(options: .caseInsensitive)`（0.4 s）；
- `DEFAULT_IGNORABLE`：**17 段**，逐标量测 `\p{Default_Ignorable_Code_Point}`（0.5 s）。

**算法照上游的步骤，一步不省**：去默认可忽略 → NFKC → case fold → NFC → 再去。
两次去除不是冗余：NFKC 会把藏在一个簇里的默认可忽略码点组合出来。

**一个必须踩到的坑**：`\p{Default_Ignorable_Code_Point}` 的**默认语义按字素簇匹配**，
而 ZWJ 会粘在前一个字符上 —— 于是 `a ZWJ b` 里的 ZWJ 不会被删。上游写的是
`.matchingSemantics(.unicodeScalar)`，这里也必须按标量删，否则 emoji 序列会与上游不一致。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 16.1 | 生成器补两张表，重新生成 `unicode_tables.rs`（1903 → 3539 行），带 run 顺序与折叠表严格递增的自检 | ✅ |
| 16.2 | core 实现 `nfkc_case_fold`（`normalize` 的一个分支），删掉 `Normalization::is_supported` 与两处调用点 —— 没有「列了但不能用」的形态了 | ✅ |
| 16.3 | `tools/generate_nfkc_fixture.swift` + `tests/fixtures/nfkc-case-fold.tsv`（401 条，输入是十六进制码点，期望值由 Foundation 算出），测试逐行比对；工具可重复运行，重跑后文件逐字节相同 | ✅ |
| 16.4 | 计数面板的形态列表去掉过滤，模块文档里那段「只列四项」的过时说明改写 | ✅ |

**验证**：400 条随机语料（折叠对、兼容字符、默认可忽略、组合符号、谚文字母、emoji）
与 Foundation 逐条一致；应用侧探针走完整链路
`Straße ﬁ ① ＡＢＣ a<U+00AD>b` → `strasse fi 1 abc ab`。

---

## 阶段 17 — 两条宽 Unicode 编码，与它们真正带不带标记

上游的编码列表有六条宽 Unicode：`UTF-16`、`UTF-16BE`、`UTF-16LE`、`UTF-32`、`UTF-32BE`、
`UTF-32LE`。SubText 只有后四条，前两条一直记在缺口表里，理由是「未指定字节序」需要一个新的
状态。这一阶段补上，顺带查出一个更实际的问题。

**实测（Swift，本机 LE）**：

| 写出 | 字节 |
| --- | --- |
| `"aé".data(using: .utf16)` | `FF FE 61 00 E9 00` — 标记 + **本机**字节序 |
| `"aé".data(using: .utf16LittleEndian)` | `61 00 E9 00` — **没有标记** |
| `"aé".data(using: .utf32)` | `FF FE 00 00 …` |
| 读 `61 00` 用 `.utf16` | `愀`（**大**端假设），不是 `a` |
| 读 `61 00` 用 `.utf32` | `nil`（失败） |

于是上游的三条事实：**只有「未指定字节序」的两条带标记**（它的 `FileEncoding.hasBOM` 也只对
`.utf16`/`.utf32` 为真）；标记存在时读它，不存在时 UTF-16 按大端猜、UTF-32 直接失败；
一个带 BE 标记的文件重新保存会变成 LE——因为文档的编码是 `.utf16`，而它按本机字节序写。

**SubText 此前把四条都当「带标记」写**，也就是说一份「Unicode (UTF-16LE)」文件比上游多两个字节。
这是这一轮真正修掉的东西；两条菜单项只是它的表面。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 17.1 | `Kind` 增 `Utf16` / `Utf32`：写出本机字节序 + 自己的标记；读入时标记决定字节序，没有标记时按 Foundation 的实测规则（UTF-16 大端、UTF-32 失败） | ✅ |
| 17.2 | 四条端序明确的形态改成**不带标记**（`TextEncoding::bom()` 返回 `Bom::None`），与 Foundation 写出的字节一致 | ✅ |
| 17.3 | `Bom::encoding()` 把两种端序都映射到「未指定」形态 —— 上游 `Unicode.BOM.encoding` 与它的检测测试（`unicodeBOMWithEndianSpecificCandidate` 期望 `.utf16`）就是这么定的 | ✅ |
| 17.4 | 两个写出器（`encode` / `encode_checked`）原本各写了一遍「用哪个标记」，现在收成 `written_mark()` 一处 —— 它们已经因此产生过一次 BE 标记配 LE 正文的坏文件 | ✅ |
| 17.5 | 注册表补两条，菜单 40 条；`DecodedFile` 与 `Document::set_encoding` 对「未指定字节序」的形态整段交付，不先剥标记 | ✅ |

**验证**：新增 4 条测试 —— 六种形态的磁盘字节（`FF FE 61 00` / `61 00` / `00 61`）、
BE 文件重存成本机字节序（并注明这是上游行为）、无标记正文的两种 Foundation 规则、
端序明确形态不带标记。全量 **686** 项测试全绿。

---

## 阶段 18 — 清账：格式化门禁，与一份「剩下为什么不做」的清单

**盘点（2026-10-19）**：缺口表当时 31 行。逐条过了一遍，能做完的只有一条，其余分成
三类：平台不提供的能力、框架没有的接口、以及需要真机手势/UI 测试才能验证的东西。
这一阶段把能做完的做完，把其余的理由写实。

### 18.1 `cargo fmt` 接入

全仓 49 个文件与 rustfmt 默认风格不一致（912 处）。一次性格式化后 `cargo fmt --check`
归零，并加进 CI 作为第一道门禁（它最便宜，失败得最快）。

两个必须一起改的地方，否则门禁第二天就会被人关掉：

* **生成器自己格式化输出**。`menu.rs` / `keymap.rs` 是 `tools/generate_menu.py` 写的，
  如果生成器不跑 rustfmt，重新生成一次就让整棵树回到未格式化状态。现在 `main()`
  写完两个文件后调 `rustfmt --edition 2024`，**幂等**（连跑两次逐字节相同）。
* **契约测试不能按行读**。`menu_contract` 里那条「恰好一处按状态置灰」原先按**单行**
  找 `MenuItem::action(...).disabled(...)`；格式化把它拆成五行，测试立刻误报。
  现在从 `.disabled(` 往回找到最近的 `MenuItem::action(`，把这一段拼起来再看 ——
  它测的是门禁，不是换行方式。

### 18.2 试过又退回来的：编码列表的 Delete 键

上游是 `.onDeleteCommand { model.remove(ids: selection) }`，SubText 只有删除按钮。
这一轮实现了按键处理并做探针验证，结论是**验证不了**：

* `Window::dispatch_keystroke` 与 `PlatformInput` 全公开，按键**可以**程序化注入
  （这条以后有用，见下）；
* 但 GPUI 沿**焦点路径**派发按键。编码列表是设置窗口里的对话框，对话框自己拿走了
  焦点；给列表加 `track_focus` 并在首次渲染时 `focus()` 也没用 —— 探针里
  `dispatch_keystroke("delete")` 返回 `false`，处理器一次都没进。
* 也就是说：用户点一行再按 Delete 大概率能用，但**这一点无法在本机证明**。
  按项目纪律，未经验证的交互不写进「完成」，改动已整体回退（工作树无残留）。

结论记在这里：**键盘交互原则上可注入验证，但只对拥有焦点的视图成立**；对话框里的
子视图要验，得先有能驱动焦点的手段，而 `gpui-kit` 0.7.3 的 `test-support` 打不开。

### 18.3 剩下的，逐条写清为什么不做

| 缺口 | 卡在哪 |
| --- | --- |
| 编码列表拖拽、分栏拖动、编码列表 Delete | 手势/焦点，本机无法验证（见 18.2） |
| `Words` 计数、NFKC 之外的 ICU 能力 | 平台不提供 ICU |
| 系统强调色、macOS 26 玻璃效果、SF Symbols 字形 | 框架不暴露 |
| `Full Path` 无中截断/不可选、历史条目无 tooltip | 框架没有该接口（tooltip 只有部分组件自带） |
| 检查器展开动画 | 元素级动画要自己驱动 `Animation` + `MotionReveal`，且本机无法验证动画帧 |
| 正则弹层限高、补全列表虚拟化 | overlay/布局的既有取舍，试过并回退 |
| 最近文档标题、`Created`/`Owner` 的平台差异 | 平台 API 缺失 |
| `subtext-app` 的 Linux/Windows 编译 | 缺交叉 C 工具链 |
| 一次性的 `did_finish_launching` SIGABRT | 3 次复现未出现，无法定位 |

**验证**：686 项测试全绿、clippy `-D warnings`、`cargo fmt --all --check` 零差异、
生成器幂等、冒烟 stderr 0。

---

## 阶段 19 — 三条编码从「近似」变成「精确」

§8.9f 记账时说，菜单里 40 条有 8 条用的是超集 codec。其中三条不是超集问题，而是
**Encoding Standard 把标签解析到了另一个标准**：

| 我们的名字 | 之前用的 codec | 差在哪 |
| --- | --- | --- |
| Western (ISO Latin 1) | windows-1252 | `0x80`–`0x9F` 变成标点（€‚ƒ…），标准里是 C1 控制符 |
| Turkish (ISO Latin 5) | windows-1254 | 同上，另加六个土耳其字母（这一点两边一致） |
| Thai (ISO 8859-11) | windows-874 | `0x80`–`0x9F` 之外，还填了 TIS-620 在 `0xDB`–`0xDE` / `0xFC`–`0xFF` 留的空洞 |

也就是说：一份真正的 Latin-1 文件里出现 `0x80`，SubText 会显示 `€`，CotEditor 显示
U+0080。这不是「多接受几个字节序列」，是**解码结果不同**。

**做法**：三条改成自带的严格表，数据照旧从 Foundation 实测（逐字节 `String(data:encoding:)`，
256 个字节跑一遍）。Latin-1 是恒等映射，Latin-5 是恒等 + 六个字母，Thai 是三段区间加两处空洞 ——
都不需要大表。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 19.1 | `Kind` 增 `Latin1` / `Latin5` / `Thai`，`strict_scalar` / `strict_byte` 是互为逆的两张映射，解码遇到未定义字节给 U+FFFD 并置 lossy，编码遇到写不出的字符给 `?`（Foundation 的替身） | ✅ |
| 19.2 | 注册表三条换成 `TextEncoding::strict(...)`；`iso-8859-9` 这个标签单独接一条别名（它的 id 是 `iso-latin-5`） | ✅ |
| 19.3 | 测试：三条的边界字节（`0x80`、`0xA0`、`0xDA`、`0xDF`、`0xE0`、`0xFB`、八个空洞）、Latin-5 的六个字母、以及**每个已定义字节的往返** | ✅ |

**验证**：新增 2 条测试（688 全绿）。缺口表那行从「8 条超集近似」改成「5 条」，
剩下的五条（两条 Shift JIS、GB 2312、EUC-KR、Big 5 HKSCS）确实是超集，没有严格表可换。

---

## 阶段 20 — 二十一种语言的大纲，来自它们自己的查询

**发现（2026-10-29）**：核对「`extract` 的去重是 SubText 自己的」这条记账时翻到
`resources/queries/`，才注意到一件更大的事 —— **70 个语法里有 22 个的大纲根本不是正则规则**，
它们的 `.cotsyntax` 里没有 `Regex/Outlines.json`，大纲写在 `queries/<Name>/outline.scm`。
SubText 只读前者，于是 Markdown、Python、JavaScript、TypeScript、Rust、HTML、CSS、C、C++、
Java、Go、Ruby、PHP、Swift、Kotlin、Scala、Lua、Bash、SQL、Makefile、C# 这些语言的
大纲面板**一直是空的**，而缺口表里没有这一条。

**做法**：`subtext-syntax` 新增 `ts_outline` 模块，带 21 个 tree-sitter 语法；查询本身照用
CotEditor 的那份，不翻译、不重写。分工与上游一致 —— **查询**决定哪些节点是条目、有多深，
**格式器**决定这一行写什么。后者不是装饰：`main` 与 `main(int argc, char **argv)` 是同一条。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 20.1 | `ts_outline`：跑查询、按 capture 名取 kind 与层级（`outline.heading.N` 取 N，其余按节点祖先数），`outline.signature.parameters` 拼进函数行；无标题的条目不出现 | ✅ |
| 20.2 | 21 个语法按 CotEditor `Package.swift` 的版本对齐（bash 0.25 / go 0.25 / php 0.25 / scala 0.26 / css 0.25 / javascript 0.25 / python 0.25 等），不按缓存里的旧版本将就 | ✅ |
| 20.3 | 格式器移植：Markdown（去 `#`）、CSS（截到 `{`/`;`）、HTML（取文本节点、跨标签的空隙算空格）、Bash（补 `()`）、C/C++（从声明子里挖出名字与参数表）、Python（只认类体里的赋值，函数带参数） | ✅ |
| 20.4 | 层级归一化 `normalize_levels`：**两条路径都跑**（正则与 tree-sitter），跳级标题压缩、`title` 排在标题下一层、分隔符用临时栈不打断嵌套 | ✅ |
| 20.5 | 去掉 SubText 自己的「同跨度同标签合并」——上游不去重 | ✅ |
| 20.6 | 常设门禁 `every_bundled_query_parses_against_its_grammar`：逐个跑 22 份查询，解析失败即测试失败；门禁先断言语法存在，缺语法不再算「通过」（§22.64）。历史上的唯一例外 SQL 已随语法版本消失，`NOT_YET` 是空数组 | ✅ |

**顺手抓到的一条真 bug**：`SyntaxKind` 被写成 `code` / `markup` / `none`，而上游只有
`general` / `code`。七个说 `"kind": "general"` 的语法（Markdown、LaTeX、BibTeX、BBCode、
Plain Text …）因此**整份 `Info.json` 反序列化失败**，而 `read_json` 把解析失败当成「文件不存在」——
于是这些语法没有 fileMap：**`.md` 文件一直以 Plain Text 打开**。现在 `SyntaxKind` 按上游取值，
未知值落回 `general` 而不是让整个文件作废。

**验证**：探针打开 `/tmp/probe/notes.md`，工作区路径（不是测试替身）给出
`syntax="Markdown"`、`entries=4`、`titles=["One", "Two", "", "Three"]`。新增 14 条测试
（688 → 702 全绿），覆盖 Markdown 的 ATX / setext / 分隔符、Python 的类属性与模块变量之别、
Rust / TypeScript 的参数表、C 的声明子、HTML 的文本提取、CSS 的 at-rule、
以及「有查询走查询、有规则走规则」这两条分支。

**还没做的**（下表的「tree-sitter 格式器」一行）：Go 与 Ruby 的接收者前缀、Go / Java / C# 的
类型参数、C# 的析构函数与显式接口、Swift 的 `name(label:)` 签名与 `MARK` 折叠、SQL 的语句头。

---

## 阶段 21 — 剩下的二十一个格式器

§20 把大纲接上了，但只搬了七个格式器，其余走「名字 + 参数表」的通用规则。这一阶段把
CotEditor 剩下的十四个全部搬完，于是每一行都按它自己语言的规矩写：

| 语言 | 这一行现在长什么样 | 之前 |
| --- | --- | --- |
| Go | `(*T).M(a int)`、`F[T any](v T)` | `M(a int)`、`F(v T)` |
| Ruby | `self.m(a, b)`、`n()` | `m(a, b)`、`n` |
| Scala | `f(a, b)`、`g(using c)` | `f(a: Int, b: String)` |
| Swift | `m(a:b:)`、`init?(x:)`、`deinit`、`MARK: - X` 折叠成 `X` | `m`、`init`、`deinit` |
| C# | `~A()`、`IFoo.M()`、`G<T>(T a)` | `A()`、`M()`、`G(T a)` |
| TypeScript | `m<T>(a: T)`、`namespace N` 显示 `N` | `m(a: T)`、`N`（碰巧对） |
| Java / Kotlin / Lua / PHP | 名字 + 参数表（本来就是通用规则，但补上了没有参数时的 `()`） | 名字 + 参数表 |

三处不是「拼字符串」而是**要读树**的：

* **Scala 的参数名**：`(using c: C)` 里 `using` 不是参数，是修饰符。按文本切 `:` 会得到
  `using c`，第一版就错了（`g(using using c)`）；改成走 `parameter` 节点的 `name` 字段。
* **Swift 的签名**：查询不用参数表，而是 `outline.signature.begin/parameter/end` 三个
  capture，行是 `name(label:label:)` —— 参数**标签**，不是类型。
* **C# 的析构函数**：`~` 在名字前面，而 capture 从名字开始，所以范围要往前挪一个字节。

**空白归一化**也重写了一次。CotEditor 的 `normalizedClause` 是一串正则替换，按顺序做；
第一版我写成了「看下一个字符」，结果 `( a , b )` 出来是 `( a, b)` —— 上游是 `(a, b)`。
现在是「开括号后不吃空格、闭括号前不留空格、逗号后恰好一个空格」，`tidy_signature` 再叠上
`<` `>` `.` 三条。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 21.1 | `Item` 收成一份上下文：主 capture、整条 match 的范围、全部 `signature.parameters`（范围 + 节点）、`signature.parameter` 节点、`outline.name` | ✅ |
| 21.2 | Go / Ruby / Scala / Swift / C# / TypeScript / JavaScript 七个专属格式器，加上 Java / Kotlin / Lua / PHP 的 `()` 兜底 | ✅ |
| 21.3 | `tidy` / `tidy_signature` 重写：括号、方括号、尖括号、点、逗号的空白规则 | ✅ |
| 21.4 | 8 条新测试，每条断言一整段代码的 `(kind, title)` 序列 | ✅ |

**验证**：710 项测试全绿（702 → 710）。测试里的期望值是**先跑出来再写下的**，其中两条
一开始就写错了，而且错得有用：

* TypeScript 的 `const g = (x) => x` 在 level 4 而不是 3 —— 它比函数声明多一层语句；
* Swift 的 `// MARK:` 会**同时**产出 separator 与 mark 两条（查询里两个 pattern 都匹配），
  也就是大纲上一条细线加一行文字。这是上游查询本来的意思，不是重复。

---

## 阶段 22 — 二十一种语言的着色，与「着色从来没画出来」这件事

§20 接上 tree-sitter 时只做了一半：查 `resources/queries/` 是为了大纲，但同一个目录里还有
`highlights.scm`。核对之后才看清一件事 —— **70 个语法里有 23 个根本没有 `Highlights.json`**（其中 21 个有 tree-sitter 查询；Plain Text 与 Git Ignore 两种本来就不需要。Shell Script 当时被误算进「不需要」，见 §22.64）。
SubText 的 `Syntax::load` 在这种情况下只剩 `Edit.json` 里的注释与字面量分隔符，于是
Rust、Python、JavaScript、TypeScript、C、C++、Java、Go、Ruby、PHP、Swift、Kotlin、Scala、
Lua、Bash、SQL、Makefile、C#、HTML、CSS 这些语言的缓冲区里，**关键字、类型、数字、函数名
全都是正文色** —— 只有注释和字符串是有颜色的。

**做法**：`subtext-syntax` 新增 `ts_highlight`，与 `ts_outline` 共用语法表与解析器。
CotEditor 的两步照搬：

1. **冲突消解** —— 两个 pattern 匹配同一个节点会给出同一个范围，取**后声明**的那个
   （查询里越靠后的规则越具体，`(#eq? …)` 守卫的规则因此赢过它上面的通配规则）；
2. **上色** —— 按文档顺序把 capture 刷到缓冲区上，后刷的盖住先刷的，所以嵌套里的内层
   （开始得更晚）赢。最后把连续同色的字节合并成 span，交给渲染器时互不重叠。

capture 名不用翻译：`highlights.scm` 用的就是 CotEditor 的十个 token 名
（`@keywords`、`@types`、`@commands.method` …），一级名即 token；不是这十个的名字
（`@name`、`@pkg` 这类给 `#eq?` 用的）不着色。

| 任务 | 内容 | 状态 |
| --- | --- | --- |
| 22.1 | `ts_highlight::highlights(syntax, text, query)`：跑查询、按一级名取 token、消解同范围冲突、按文档序上色、合并成不重叠的 span | ✅ |
| 22.2 | `Highlighter` 变成两种来源：`Source::Rules`（正则）与 `Source::Query`（tree-sitter），`rehighlight` 各走各的；两种来源的冲突规则相反，注释里写清了为什么 | ✅ |
| 22.3 | `Syntax::highlight_query()`，与 `outline_query()` 共用 `query_file()` | ✅ |
| 22.4 | `CotHighlighter::new` 按 `has_highlight_file` 选择来源；没有规则文件的语法走查询 | ✅ |
| 22.5 | 常设门禁 `every_bundled_highlight_query_parses`：21 份 highlight 查询逐个跑；SQL 与 Kotlin 曾经是具名例外，当前钉住的语法版本下两者都能解析（§22.64 复核） | ✅ |

**语法版本又换了一次**：Lua 从 0.4.1 升到 0.5.0 —— 0.4.1 的节点表里没有 `global`，高亮查询
解析不了；0.5.0 有，而大纲查询在两个版本下都通过。Kotlin 没有这个运气：上游用
`fwcd/tree-sitter-kotlin` 0.3.8，crates.io 上只发布到 0.3.5（依赖 tree-sitter 0.20 的 API，
与本仓的 0.26 不是同一个类型）；`-sg` 与 `-ng` 两个替代品都把查询要的节点名改了
（`type_identifier`、`break`）。所以 Kotlin 的**大纲**能用（`-sg` 解析得动 outline 查询），
**高亮**用不了，仍只有注释与字面量 —— 写进了缺口表。（§22.64 复核时这条已经不成立：
当前 `tree-sitter-kotlin-sg` 0.4 两套查询都能解析，`fun` / `val` 都有颜色。）

### 22.6 顺带发现：编辑器**从来没画过**任何着色

把上面这些接上之后跑起来截图，发现**一个字都没变色** —— 连 YAML 的注释都是黑的。
一路查下来是框架层的一处约定：

* 文档面板渲染的是 `gpui-component` 的 `Editor`，而 `Editor::render` 只是
  `Input::from_state(...)`；
* `Input` 是 `RenderOnce`，它的 `render` **每一帧**都调
  `state.set_editor_style(InputEditorStyle { foreground: cx.theme().foreground,
  highlight_styles: cx.theme().highlight_theme, .. })`；
* 于是应用在 `new_editor` 里设的样式（`CotStyleResolver`、主题的前景/背景）在**被读到之前
  就被覆盖**了。`set_editor_style` 本身没问题 —— 延时 1.2 秒再设一次就能生效，下一帧又被盖掉。

也就是说：SubText 至今没有任何语法着色，正则那 47 个语法也一样。这条从来不在缺口表里，
因为它看起来"做了"—— 有 `Highlighter`、有规则、有测试，只是画不出来。

**修法**：颜色必须放进组件看的那一格。`highlight::project_theme` 把 CotEditor 主题投影到
全局组件主题上：

* `colors.foreground` / `colors.background` / `highlight_theme.style.editor_*` 来自
  `.cottheme` 的正文色与背景色；
* `highlight_theme.style.syntax` 是十个 token 的颜色 —— 但组件那套词汇是 Zed 的
  （`keyword`、`string.special`、`type`），不是 CotEditor 的复数名。所以
  `HighlightToken` 现在有两个名字：`key()` 仍是 `Highlights.json` 与 tree-sitter 查询里
  写的那个（`keywords`），`style_name()` 是画的时候用的那个（`keyword`）。映射只有这一处。

`SyntaxColors` 没有公开构造函数（字段是私有的），所以投影走它自己的反序列化 —— 构造一份
Zed 主题里 `syntax` 块那样的 JSON 再解析。`set_theme` 与启动路径都调一次（启动时若用户没有
保存过主题，也要用默认主题投影，否则就是黑字白底）。

**验证**：718 项测试全绿（710 → 718）。21 种语言里有 19 种真的画得出来（SQL 与 Kotlin 的查询与公开语法对不上，见缺口表；§22.64 复核时两者都已能着色）。新增 7 条：Rust 的关键字/类型/字符串/注释/数字各就各位、
span 互不重叠且字符串里的 `//` 不变成注释、点号后缀取一级名、同节点取后声明的 pattern、
21 份查询的解析门禁、两个词汇表各就各位、以及投影出来的调色板能在组件的名字下取到颜色。
**截图确认**（这是本轮唯一能证明它真的画出来的方式）：

```
pub fn main() {          // fn 蓝、main 橙、() 黑
    let x: u32 = 1;      // let 蓝、u32 暗红、1 蓝
    let s = "hi // not a comment";   // 整串绿，里面的 // 不变成注释
    // real comment      // 灰蓝
}
```

**代价**：整篇重算。158 KB 的 Rust 文件在 release 下约 30 ms（19,500 个 span），与正则那条
路径同量级 —— 上游用增量解析，这里没有，和 `Highlighter` 原来的取舍一致。

### 22.11 控制台：脚本报错原来只能占一行

`Script ▸ Show Console` 一直是「未实现」：状态栏说一句 `The console is not implemented yet`。
但控制台不是装饰 —— 它是**脚本报错唯一的去处**。上游把 `ScriptError` 交给
`NSApp.presentError`，而那一支对脚本错误的意思是「追加到控制台，并把窗口提到前面」，不是模态
弹窗。SubText 此前把标准错误塞进状态栏：一行、四个字的高度，多行的 traceback 从第二行起就丢了。

**做法**：`console.rs` 里三件东西。

* `Log { title, message, at }` —— 上游的 `Console.Log`，`heading()` 拼出
  `[2026-10-29 19:11:01] fail`（时间戳取机器的时区，没标题就只有时间）；
* `Console` —— 条目列表，`append` / `clear`；
* `ConsoleHandle(Entity<Console>)` 是一个 `Global`。**不是**字段：脚本在文档窗口里跑，窗口是独立
  窗口的视图，两者通过 `App` 找对方。这也是「关掉窗口再打开，日志还在」的原因 —— 窗口只是视图。

界面照上游的 `NSPanel`：360×200（OS 窗口尺寸，不是设计度量）、等宽正文、时间戳用 muted 色、
正文缩进一级、右上 `Clear`（空日志时置灰）、`Escape` 无关（它不是 overlay）。空态写一行
说明什么会出现在这里，而不是留白。

**接线**：

* `finish_script` 的失败分支从 `notice(failure)` 改成「写控制台 + 打开窗口 + 状态栏一句话
  `The script "fail" failed — see the console`」——状态栏回到它该做的事（说发生了什么），
  完整文本在控制台；
* `ShowConsolePanel` 命令从「未实现」改成真的打开（已开则前置）；
* 启动时 `ConsoleHandle::init`，这样脚本在窗口打开之前报错也有地方去。

**验证**（端到端探针 + 截图）：写一个 `echo boom >&2; echo second line >&2; exit 1` 的脚本并
运行 ——

```
PROBE console entries=1
PROBE heading="[2026-10-29 19:11:01] fail"
PROBE message="boom: line 3 failed\nsecond line"
```

两行都在（原来是丢第二行的那种）。窗口列表里有 `360x233 subtext Console`。截图确认：标题栏、
右上 Clear、灰蓝时间戳、等宽两行正文。面板冒烟加了一步，19 → 20，退出码 0。

**没做的**：AppleScript 的 `write to console` 命令（SubText 没有 AppleScript 桥，已记账）；
上游控制台的字号 +/−/重置（那是一个工具栏菜单，窗口很小时不值得占位）。

### 22.14 带样式拷贝：把 RTF 自己拼出来

`Edit ▸ Copy as Rich Text` 一直是「提示由文本引擎处理」。核对上游才发现它不是提示：`copyWithStyle(_:)`
把选区做成 `NSAttributedString`（纯文本 + 语法高亮给出的前景色），交给
`NSPasteboard.writeObjects`，AppKit 于是发布 **RTF** —— 粘到邮件或 Pages 里颜色还在。

GPUI 的 `ClipboardEntry` 只有三种变体（字符串、图片、文件路径），没有富文本。所以这件事分两半：

**生成**（`subtext-core/src/richtext.rs`，纯函数）：`Run { text, color }` 的序列 → RTF。要点：

* 颜色表按颜色**首次出现的顺序**排，同样的输入永远产出同样的字节 —— 这是它能被测试的原因；
* 索引从 1 开始（0 是 RTF 的"自动颜色"）；
* 非 ASCII 走 `\uN?`，N 是**有符号** 16 位码元（`龙` U+9F99 = 40857 写成 `\u-24679?`），
  代理对拆成两个；换行是 `\par`，制表是 `\tab`，`\ { }` 转义；
* 字号按半点写（13pt → `\fs26`）。

8 条单元测试盯这些：无颜色时颜色表为空、两个同色只占一项、分隔符转义、换行/制表、
`中`/`龙` 的正负号、emoji 拆成两段、字体名缺失时退回 Courier。

**写剪贴板**（应用层）：GPUI 写不了这个类型，于是 RTF 落到临时文件，再由
`osascript -e 'set the clipboard to (read (POSIX file …) as «class RTF »)'` 设进 pasteboard。
第一版只写了 RTF，`clipboard info` 里就只有 `«class RTF »` 一项 —— 粘到只收纯文本的地方什么也
拿不到。改成 **record 形式**后 StandardAdditions 一次写全：

```
«class RTF », 323, Unicode text, 76, string, 38, «class utf8», 38, «class ut16», 78
```

与上游 `writeObjects` 给出的类型集合一致。没有 `osascript` 的平台退回纯文本，状态栏**明说**
是纯文本 —— 悄悄少给一点，正是这个项目记缺口的那种差异。

**验证**（探针 + `pbpaste`）：一个 38 字节的 Rust 片段，选中全部后调用命令 ——

```
{\rtf1\ansi\ansicpg1252\deff0\uc1
{\fonttbl{\f0\fnil\fcharset0 Menlo;}}
{\colortbl;\red27\green85\blue107;\red49\green49\blue49;\red128\green97\blue38;...}
\f0\fs26
\cf1 pub\cf2  \cf1 fn\cf2  \cf3 main\cf2 () \{\par
    \cf1 let\cf2  x: \cf4 u32\cf2  = \cf5 1\cf2 ;\par
\}\par
}
```

`pub`/`fn` 与 `let` 同色、`main` 是函数色、`u32` 是类型色、`1` 是数字色、花括号被转义 —— 与
编辑器里看到的一致。`pbpaste` 拿回的是纯文本。

### 22.37 保存通了，撤销不通（这一轮只修前一半）

> **§22.38 更正**：这一节的「⌘Z 不生效」是**误判**。真实原因是测试里的按键路径根本不会解析键位表，
> 与撤销无关 —— 连 ⌘S 都"不生效"。详见 §22.38，缺口表里那条已删除。

顺着 §22.36 的「读路径 ≠ 写路径」，继续验写路径的下一段。

**保存：通的。** 打字后 `workspace.save(false, …)`，读回文件是 `xabc` —— 缓冲到磁盘这一段没问题，
现在是第 15 条 UI 测试（`typing_then_saving_writes_the_file`）。

**撤销：不通。** 打完字按 `cmd-z`，缓冲仍是 `xabc`；换 `ctrl-z` 也一样。三条证据说明这不是测试的问题：

1. gpui-base 确实绑了：`KeyBinding::new("cmd-z", Undo, Some("Input"))`（`input/base/state.rs:273`），
   而 input 的渲染也设了 `.key_context("Input")`（同文件 `:4624`）；
2. input 确实实现了撤销：`fn undo(&mut self, _: &Undo, …)`，内部走 `undo_manager.undo()`
   （`state.rs:2985`）；
3. 本仓的 `dispatch` 对 `Undo` 只做一件事：`self.notice("Handled by the text engine", cx)` —— 也就是
   **把这条命令当成「文本引擎会处理」而什么也不做**。

所以要么动作没到 input 的 `on_action`（`gpui_component::input::Editor` 的 key context 与 `"Input"` 不一致
最可能），要么到了但没生效。**这一轮没有继续猜下去**，把它记成缺口，理由写成可执行的下一步：
先确认 `Editor` 的 key context；不一致就在 Editor 上补绑定。

**为什么不再往下修**：修错方向的代价比记一条精确的缺口高。这条已经写清了「查了哪个文件、哪一行、
还剩哪一步」，下一次接着做的人不用从头再来。

### 22.41 点 Find All 之后，结果区没有高度

上一轮把「结果表的行点击测不了」记成了一条待办，理由是**行没有可寻址的 id**。这一轮先补 id：

```rust
.id(ElementId::Name(format!("find-result-{row_ix}-text").into()))
```

然后写测试 —— 它红了，但不是因为 id：`find-result-1-text` **根本不在元素树里**。报错里的
registered paths 只有表头，而表格本体的 `table` 元素高度是 **0px**。

**顺着高度查下去，找到一个真的缺陷。**

面板打开时窗口是 520×190；结果区展开后应该是 `FIND_PANEL_HEIGHT + FIND_PANEL_RESULT_HEIGHT`
= 390。点完 *Find All* 之后窗口**仍然是 190**，所以结果区拿到 0 高度，表格一行都画不出来。
用户看到的是：只有那句「Found N matches in …」，表格不见了。

**为什么没长高**：`resize_find_panel` 走的是

```rust
self.find_window.update(cx, |_, window, _| window.resize(...))
```

而 *Find All* 的点击处理器**就在这个窗口自己的 update 里**跑。窗口在更新期间不能被再进入 ——
`update_window_id` 直接返回 `window not found`（`app.rs:2201`），外层一个 `.ok()` 把它吞掉了，
既不生效也不报错。

对照实验坐实了这一点：同一个 `find_all`，**从文档窗口调用**时窗口正常长到 390；从面板的按钮
（面板窗口）调用就停在 190。探针也印证了：打开面板那次（文档窗口发起）闭包执行了，点击那次没有。

**改法**：把「该多高」从「谁来调」里拆开。

* `Workspace::find_panel_height()` —— 唯一的公式（`resize_find_panel` 也改用它，不再两处硬写）；
* `FindPanel::reconcile_panel_height(window, cx)` —— 面板拿这个数对一下自己的窗口，不一样就
  `window.resize`。挂在**开/关结果区的两个处理器**上（*Find All* 与 `⌃`），那里 `window` 正是
  自己要改的那个窗口，resize 合法。

顺带清掉一处提示：*Find All* 的处理器里原本有一句 `let _ = window;` —— 它拿到了窗口又扔掉，
正是这个 bug 的痕迹。

**没验到的部分，如实记**：修完之后窗口在测试里确实变成 390，但**布局没有跟着重排** ——
`table` 仍是 0px，`find-result-close` 的 y 也停在 142。也就是说这套 harness 在「窗口更新期间发出的
resize」之后不会重排。沙箱里也没有鼠标可点：写了个调试钩子，在面板窗口里派发 `MouseDown`/`MouseUp`
到按钮中心，`find_results()` 仍是 `(0, false)` —— 合成点击没能点到按钮。

所以**行点击这条测试仍然没写成**，而且 §22.40 的诊断只对了一半：行确实没有 id（现在有了），
但更要紧的是**表格在 harness 里从来没拿到过高度**。这一轮把它改成了「该长高的时候长高」，
剩下的一半要靠真机确认。

> **§22.42 更正**：上面两段「没验到」的原因都找到了 —— 布局不重排是因为测试没调
> `Window::bounds_changed`，而点击本来就能在 harness 里走到按钮。行点击测试已经写成，
> 而且它把这一节的修复变成了**红/绿对照**：删掉 `reconcile_panel_height` 那句，测试立刻红在
> 190 vs 390。修复是真的，只是上一轮没找到量具。

### 22.40 查找的两条主路径：Find All 与 Replace All

§22.30–§22.35 一直在修查找条的**键盘**。这一轮回头验它的**按钮** —— 结果表和批量替换从来没被断言过。

| 测试 | 断言 |
| --- | --- |
| `find_all_lists_every_match` | 查询 `alpha`（文档里两处）后点 *Find All*，`find_results()` 是 2 行，且结果表打开 |
| `replace_all_rewrites_every_match` | 查询 `alpha` + 替换 `X` 后点 *Replace All*，缓冲变成 `X beta X` |

两条都通过 —— 说明这两条路径是好的，缺的只是守护。加上它们，查找功能现在有四条断言
（焦点、Esc/Enter、Find All、Replace All），是这套 UI 测试里覆盖最完整的一块。

**没有测到的**：结果表的**行点击**（跳到对应匹配）。表的行由 delegate 渲染，没有可寻址的
`ElementId`，`window.click` 点不到 —— 与 §22.28 的分隔线是同一类限制。要闭它得先给行一个 id。

> **§22.42 补**：「行没有 id」只是三件事里的一件 —— 行还得有高度（§22.41），单元格还得
> `.test_support()`，测试还得在 `resize` 之后 `bounds_changed`。三件补齐后这条测试已经写成了。

**这一轮没有改产品代码**：两条断言都是"本来就对"。连着三轮的收益都不是修复，而是**把"应该没问题"
变成"验证过没问题"** —— 对一个已经能用的编辑器来说，这是这一阶段最该做的事。

### 22.42 行点击终于测到了：差的是 `bounds_changed` 与 `test_support`

上一轮结尾留了两句「没验到」：布局不重排、合成点击点不到。这一轮都解开了，而且是同一次实验里一起解开的。

**第一块：`window.resize` 不等于重排。** 布局读的是 `Window::viewport_size`，而 `resize` 只改平台窗口。
把平台尺寸搬进 `viewport_size` 的是 `Window::bounds_changed(cx)` —— 源码注释写着
「Normally called automatically by the platform's resize callback, but **exposed publicly for test
infrastructure**」（`window.rs:2787`）。测试里 `resize` 之后不调它，之后每一帧都还按旧高度排：
窗口 390、`table` 仍是 0px、`find-result-close` 的 y 停在 142。补一句 `window.bounds_changed(cx)`，
`table` 立刻 117.5px。

**第二块：delegate 画的行不在元素树里。** 上一轮补了 id 仍然 `find` 不到。原因：observation 只记录
**主动声明**过的元素 —— `TestSupportExt::test_support()`（`observe.rs:20`，没有该特性时原样返回、
零成本）。组件自己的 `table` / `header` / `col-header` 都是这么来的。给两个单元格加上
`.test_support()`，`find-result-1-text` 才出现。

**于是 §22.41 的修复有了对照组。** `clicking_a_result_row_selects_that_match` 先断言窗口高度等于
`find_panel_height()`（190 → 390），再点**第二行**、断言选中的正是第二个匹配。把
`reconcile_panel_height` 那句临时删掉，测试立刻红在 `left: 190px right: 390px` —— 上一轮只能靠推理
的那个缺陷，现在是一条会红的断言。

**纠正上一轮的两句话**（写在这里，免得下次又沿着错的结论走）：§22.41 末尾说「harness 不重排」
「合成点击点不到」。前者是缺了 `bounds_changed`；后者根本不需要 —— 面板窗口自己的 `click` 就能走到
按钮，`find_all` 那条路一直是通的。

**两条新经验**（都进了备忘）：

* 测试里改过窗口尺寸，之后必须 `window.bounds_changed(cx)`，否则布局还按旧尺寸；
* 要 `find` 自绘的行或自定义元素，得给它 `.test_support()` —— 有 id 不等于可观测。

### 22.39 两条边界与一条新断言

顺着 §22.38 的「测试验不了绑定」，这一轮试了「退一步验动作」：`bridge::install` 给每个命令注册
`on_action`，那把动作直接派发出去，不就绕过了键位表？

**不行，而且原因和上一条一样。** 在测试里装上 `bridge::install` + `bridge::register` 之后：

* `window.dispatch_action(SaveDocument)` —— 文件没变；
* 换一个更好观察的 `NewDocument` —— **文档数也没变**（2 → 2）。

也就是说 `dispatch_action` 同样到不了应用级的 `on_action`。所以在这套 harness 里，
**命令层（绑定、动作、bridge）整体不可达**；能验的只有「元素自己的处理器」和「捕获阶段的键盘」。
这两条边界现在写在测试文件的注释里，省得下一个人再来一遍。

**顺带补了一条真断言**：`closing_a_sheet_gives_the_keyboard_back_to_the_editor` —— 打开包围面板、
按 Esc 关掉、**不点任何东西**直接打字，字落在文档里。这条验的是设计指南那条规则（「浮层关闭后把焦点还给
它的触发器」）。结果是**本来就对**：对话框层还焦点给编辑器。以前没人验过，现在是第 16 条。

**这一轮没有改产品代码**，两条都是边界与断言。上一轮把一条假缺口撤了，这一轮证明另一条路也走不通 ——
两次都是"先确认量具，再谈功能"。

### 22.38 更正：⌘Z 没有坏，是测试的按键不查键位表

§22.37 把「打字后 ⌘Z 没反应」记成了一条缺口，理由是 gpui-base 有绑定、有实现，而本仓 `dispatch` 只发一句提示。
当时**没有验证最后一环**：这条链路在测试里到底走不走得通。

这一轮补上验证，结论是**误判**：

| 试验 | 结果 |
| --- | --- |
| 普通输入框（查找条）里打字后 `cmd-z` | 没反应 |
| 同处 `backspace` | **没反应** |
| 同处 `cmd-a` | 没反应 |
| 编辑器里 `cmd-s`（本仓自己的绑定） | **文件没变** |

`backspace` 和 `cmd-s` 在真实应用里显然是好用的 —— 它们也"不生效"，说明问题不在撤销，在量具：

* `Window::dispatch_keystroke`（`window.press` 走的这条路）先派发 `PlatformInput::KeyDown`，
  然后只处理 `key_char` 的文本输入，**全程不查键位表**（`window.rs:5551`）；
* 本仓的 `default_bindings()` 绑定的是动作，而应用里没有任何 `on_action` 注册它们 ——
  真实应用里快捷键走的是 **macOS 原生菜单的 key equivalent**，那条路在 headless 测试里不存在。

所以：**键位绑定在这套 UI 测试里无法被验证**，`window.press` 只能验证「捕获阶段的 key_down 处理器」
（§22.30 以来的 Esc/Enter 正是这一类，它们能过是因为写在 `capture_key_down` 里，不是绑定）。

**修正后**：缺口表里那条删除（26 → 25）；§22.37 顶部加了更正块。
**留下的教训**：一条「没反应」的观察，要先问「这条路在测试里通不通」，再问「功能有没有坏」。
这一轮之所以发现，是因为把 `cmd-s` 也试了一遍 —— **拿一个已知可用的操作做对照**，比继续深挖坏掉的那个快得多。

### 22.36 打开文档后不能打字

前八轮验的都是「某个键没被接住」。这一轮写了一条基础的测试：**打开文档，直接打字**，断言缓冲变成
`xabc`。它红了 —— 缓冲还是 `abc`。

原因是**没有人把焦点给编辑器**。`focus_pane` 只在切换分栏/点分栏时被调用；`open_path` →`push_document`
建好文档就结束了，光标停在窗口上，按键到窗口为止。用户在真实应用里得先用鼠标点一下正文才能打字 ——
对一个文本编辑器来说，这是最基础的一条路径。

**改法**：`push_document` 末尾与 `open_path` 的「已打开」分支都调 `focus_active_editor`
（取 `active_pane` 再走 `focus_pane`，所以分栏里也落在正确的窗格）。

**顺带发现同一家族的第二处**：`next_tab` 切文档时不动焦点。也就是说 ⌃⇥ 之后继续打字，字会进**上一个
文档**的编辑器 —— 用户看不见的那一个。编辑器里这是最糟的一类 bug。`next_tab` 现在也接 `window` 并调
`focus_active_editor`。

**两条测试**：

* `typing_lands_in_the_editor_without_a_click` —— 打开即打字，断言 `xabc`；
* `switching_documents_moves_the_caret_with_the_document` —— 开两个文档、切回第一个、打字，
  断言字落在**第一个**文档里。

**为什么现在才发现**：前面所有测试都只读缓冲，从没写过。**读和写是两条路径** —— 读走
`active_text`，写要靠焦点。这也是为什么这一轮的两条测试都先失败。

### 22.35 替换字段的回车：同一处，另一半

§22.34 把查询字段的 Return 接成了 *find next*，当时特意只在查询字段有焦点时接管，好让替换字段保留自己的含义。
这一轮把那一半写出来，才发现它**从来没被接住过** —— 跟查询字段此前一样。

改法就是同一段 `match` 里多一个分支：替换字段有焦点时按 Return，走 `replace_and_find_next`（与旁边的按钮
同一个函数）。

**写这条测试时踩到一个前提错误，值得记**：`show_find(true)` 会把焦点放在**替换字段**，而不是查询字段
（`focus_find_field` 就是这么写的，⌥⌘F 的语义如此）。第一版测试用 `show_find(true)` 打开、直接输入
`alpha` —— 那段字跑进了替换框，于是查询是空的、匹配是 0，测试报「没替换成功」，看起来像功能坏了。
读一次输入框的值（`Some("alphabeta")`）就立刻明白：不是功能，是测试把字打错了地方。

**测试**：`enter_in_the_replacement_field_replaces_and_finds_next` —— 用普通方式打开（焦点在查询）、
输入 `alpha`，再点进替换框输入 `beta`、按 Return，断言缓冲从 `alpha beta alpha` 变成
`beta beta alpha`。

### 22.34 查找字段的回车：什么都没发生

写测试才发现的一条：在查找字段里输入查询、按 **Return**，什么都不会发生。上游的查找字段把 Return 当作
*find next*，而这里连一次匹配都不跳。

**怎么查出来的**，过程值得记：测试先读 `find_status()`，输入 `alpha` 后是 `(0, 0, None)` —— 一个匹配
都没有，看着像搜索坏了。手动调 `workspace.find_step(true, cx)` 再读，变成 `(2, 1, None)`：**搜索是好的**，
只是回车没有触发它。两次读数一对照，问题就定位在「键没接住」而不是「搜索坏了」。

（顺带确认了测试环境的一个事实：输入后那段**防抖的增量搜索**在 harness 里不会跑 —— 它挂在
`cx.spawn` 的定时器上。所以测试不指望它，而是两次按 Return 比 `current` 的变化。）

**改法**：回车在面板根上接管，但**只在查询字段有焦点时**：

```rust
"enter" if query.read(cx).focus_handle(cx).is_focused(window) => {
    workspace.update(cx, |workspace, cx| workspace.find_step(true, cx));
}
```

放在字段上会更简单，但那样替换字段的回车也会被吃掉 —— 它有自己的含义（替换并找下一个）。

**测试**：`enter_in_the_find_field_goes_to_the_next_match` —— 输入 `alpha`（文档里有两处），按两次
Return，断言匹配数始终是 2、而 `current` 变了。**第一次按只验「搜索跑起来了」，第二次才验「步进」**，
这样断言的是行为而不是某次偶然的定位。

### 22.33 查找条：焦点本来就对，Escape 不对

§22.30–§22.32 把「带输入框的面板要拿走键盘，并接管 Esc/Enter」这条规则立起来之后，最该检查的是使用频率
最高的那个：查找条（⌘F）。它和前几个不同 —— **是一个独立的窗口**，不是对话框。

两个问题分开验：

**焦点：本来就对。** `Workspace::focus_find_field` 里那句 `defer` + `focus_handle(cx).focus(...)`
在窗口层是有效的（§22.31 里失效的是**对话框层**）。写测试一验就过：⌘F 之后直接打字，字落在
`find-query` 里。这条不需要改，但现在是**有断言**的。

**Escape：不对。** 光标在查询框里时按 Esc，查找条不动。同一机制（输入框先吃键），同一改法：在面板的
根元素上 `capture_key_down` → `remove_window()`（标题栏那个关闭按钮走的是同一条路）。

**这条没法写成断言，原因记在这里**：`remove_window` 在测试环境里既不解散元素树，也不从
`cx.windows()` 里消失 —— 临时探针证实处理器**跑到了**（打印了一行），而窗口数仍是 2。所以测试里只断言
焦点那次，Escape 这条注明「无法观察」，而不是写一个假装通过的空断言。**看不见效果的测试比没有更糟。**

顺带把两个输入框补了 id（`find-query` / `find-replacement`），测试才点得进去。

### 22.32 排序面板补上同一套：键盘属于面板，不属于编辑器

§22.30 / §22.31 修的是「包围」与「颜色码」两个面板。做完之后扫了一遍同类的面板：

| 面板 | 输入框 | Esc | 打开时拿键盘 |
| --- | --- | --- | --- |
| Custom Surround | 2 | ✅ | ✅ |
| Edit Color Code | 1 | ✅ | ✅ |
| Sort Lines by Pattern | 4 | ❌ | ❌ |
| Saved Scopes | 0（除重命名时） | 不需要 | — |

`Sort Lines by Pattern` 有四个输入框，按同一套补上了：`dismiss_on_escape` + 捕获 Enter（Enter 走
`submit`，`sort_key` 不合法时不提交、也不关闭）。

**焦点这一步用了一个更细的判断**：排序面板一打开默认停在 *Column*，那一屏的第一个字段是 **delimiter**
（分隔符），所以焦点给它 —— 而不是重新发明一个「面板自己的 FocusHandle」。这一点和包围面板（`Begin:`）、
颜色码（色值框）一致：**抢的永远是这一屏里第一个要打字的框**。

`Saved Scopes` 没有加：它只有列表，没有输入框；点进列表之后 Esc 本来就能冒泡到 `Dialog`。加了也只是
在没人聚焦时用不上的死代码。

**测试**：`the_sort_sheet_answers_enter_and_escape` —— 打开后不点任何东西，Esc 关；重新打开，
Enter 关（排序执行）。九条 UI 测试全绿。

### 22.31 对话框打开时拿了键盘：先打字的那个问题

§22.30 末尾留了一句「对话框打开时不抢焦点」。它比听上去严重：焦点还在编辑器里，意味着用户打开
`Custom Surround` 后**直接打字会打进文档**，按 Esc 也不会有反应 —— 除非先用鼠标点一下输入框。

上游的 sheet 是 `beginSheet`，系统把焦点移进第一个字段。这里要自己做，而做法试了三次：

| 做法 | 结果 |
| --- | --- |
| 在 `new()` 里 `window.defer(… focus …)` | 无效 —— 那时字段还没进渲染树 |
| 在**首次 render** 里 `window.defer(… focus …)` | 仍然无效 |
| 在**首次 render** 里 `window.focus(&handle, cx)` | **生效**：不点任何东西就能打字，Esc 直接关 |

区别在 `defer`：它排到本次效果周期末尾，而对话框这一帧的布局/焦点处理还没结束，排进去的那次聚焦
既不生效也不报错。`Window::focus` 是同步的，落在这帧的焦点处理之内。

**连带的一个坑**：字段拿到焦点之后，**Enter 不再确认对话框了** —— 键先到 `Input`，`Dialog` 的
`on_ok` 收不到（和 Escape 是同一个机制，§22.30）。所以两个 sheet 的根元素也**接管 Enter**：
`Custom Surround` 走 `submit` + 关闭，`Edit Color Code` 走 `submit`（插入）+ 关闭。

**四条断言**（都在 `the_surround_sheet_opens_with_the_caret_in_begin` 与
`the_color_code_sheet_answers_enter_and_escape` 里）：

* 打开后**不点任何东西**输入 `«`，落在 `Begin:` 里；
* 再接 Enter，窗口确认关闭；
* 颜色码面板：Enter 插入并关闭；
* 同一面板：Esc 取消并关闭。

**没做的**：Multiple Replace 的表格没有接管 Enter（那里 Enter 属于单元格编辑），框里也没有一个
「第一个字段」值得抢焦点 —— 打开时它仍然不拿键盘，这一条留在缺口之外，记在这里。

### 22.30 Escape 关不掉对话框（输入框把它吃掉了）

写 §22.29 时顺手想给对话框加一条「Escape 关闭」的测试 —— 设计指南把它写成规则（「Escape dismisses
the topmost surface」），而 §22.24 改按钮时从没验过键盘这条路。

**测试立刻红了**，而且两种情形都红：不点输入框、点进去之后，`Escape` 都没关掉 `Custom Surround`。
在对话框上装一个只在取消时打印的 `on_cancel` 探针，Escape 按下后**一行都没打** —— 说明按键根本没到
对话框那一层。

原因在 `Dialog` 的实现里读得到：它靠 `close_on_escape` 收键（默认开），但那是**冒泡阶段**的处理；
焦点在 `Input` 里时，输入框先把 Escape 吃掉（清空/取消编辑），对话框永远收不到。用户正在 `Begin:`
里打字时按 Esc —— 一点反应都没有。

**改法**：在 sheet 的**根元素**上，用 `capture_key_down` 在**捕获阶段**先接住 Escape。抽成一个
扩展 trait，三个带输入框的 sheet 共用：

```rust
pub trait DismissOnEscape: InteractiveElement + Sized {
    fn dismiss_on_escape(self) -> Self { /* capture_key_down: escape → close_dialog */ }
}
```

`Custom Surround`、`Edit Color Code`、`Multiple Replace` 的根都已挂上。顺带把颜色码面板的输入框加了
`id("color-code-field")`，测试才点得进去。

**两条回归测试**（`escape_dismisses_the_custom_surround_sheet` / `…_color_code_sheet`）：先点进输入框，
再按 Escape，断言 sheet 消失。前面的对照就是它们自己 —— 修之前这两条都是红的。

顺带记一笔「对话框打开时不抢焦点」：不点任何东西就按 Escape 同样无效，因为焦点还在编辑器里。
上游的 sheet 是 `beginSheet`，系统会把焦点移过去。这是另一件事，没有在本轮改。

### 22.29 分栏拖拽的第二次尝试：hover 也不是缺的那一环

§22.28 记下的下一步是「补 `ElementId` + `test_support()`，再用 `drag_to`」。先不动代码，把假设验一遍：

**假设一：缺 hover。** GPUI 的 `on_drag` 需要元素先被指到。改成「先把指针移到分隔线上、渲染一帧、
再按下」，然后分四步（10 / 20 / 40 / 80 px）移动，每步都渲染一帧。结果与第一次一模一样：
基准元素的左边缘 **716px → 716px**，六个偏移量全不动。

**假设二：`drag_to` 能绕过去。** 读了它的实现 ——
`drag_targets` 先解析两个元素的位置，再调 `window.drag(from, to, cx)`。两个障碍：

* `drag_to` 要两个**可查到**的元素，而手柄没有 id、面板没注册（§22.28 已查）；
* `window.drag` 在 `gpui-pre` 的公开 API 里找不到 —— 它只出现在 gpui-kit 自己的 `test.rs` 调用处。

所以「补个 id 就能测」这句话也不够：`drag_to` 从面板拖到面板，拖的不是分隔线；从手柄拖，手柄查不到。
真正缺的是**框架层**的两样之一 —— 让 `ResizablePanelGroup` 给手柄一个可查的 id，或者公开按坐标的
拖拽模拟。

**这一轮的收获是一条排除**：不是 hover、不是偏移量、不是事件顺序。剩下的只有「手柄不可寻址」。
缺口表里的理由已经按这个改写。

### 22.54 收尾：多光标列选择、LaTeX 大纲、捐赠面板，以及三条平台受限

这一轮把缺口表里剩下的五条逐条处理：两条能做的做了，三条确认是 GPUI 没有接口。

**列选择是真多光标，不是画一个矩形。** 上游 `selectColumnUp:` / `selectColumnDown:` 调
`addSelectedColumn(affinity:)`，在第一个 / 最后一个插入点上方 / 下方加一个插入点。此前矩阵
写的是「`EditorState` 只有一个选区」——这句话查错了：`EditorState::add_selection(range, cx)`
是公开的，`Split Selection by Lines` 一直在用。缺的只是「读出全部选区」的接口，所以
`select_column` 自己记一次连续操作的行程：

* `ColumnWalk { document, column, top, bottom, top_offset, bottom_offset }` 记下列号、
  已经到达的首尾行和两个端点的字节偏移；
* 下一次按下时，若光标仍停在两个端点上就继续向同方向长一行；否则视为新的一轮，从当前光标
  重新取列；
* 文档一有编辑就清空（所有光标会随编辑移动，旧偏移不再描述任何东西）。

**取列按逻辑行，不按视觉行。** 上游问 `NSLayoutManager` 要同一 wrapped row 上的 glyph 列；
GPUI 只公开 `visible_row_range`，没有「某偏移在第几个显示行」的查询，display map 是私有的。
于是 `column_target` 走逻辑行，用**显示列**取位置：制表符展开到下一个 Tab 停靠点，东亚宽字符
记 2 列，组合字符记 0 列，与编辑器画出来的一致；短行夹到行尾。未折行时两者完全一致；开了自动
折行的长行上，上游会沿同一显示行继续，SubText 会走到上一 / 下一**逻辑行**的同列。这条差异写进
矩阵，不假装没有。五条单元测试覆盖下移、上移、短行夹取、宽字符与制表符；UI 测试
`select_column_down_adds_a_caret_on_each_line` 连按两次再键入 `X`，断言三行都在同一列插入了
字符 —— 多光标真的生效，而不只是选区数量变了；`select_column_lines_up_wide_characters_with_what_is_painted`
用「名称 状态 / Alpha ready」证明中英文混排时停靠的是画出来的第 4 列，而不是第 2 个字符。

**LaTeX 大纲换了一条路。** 上游的 LaTeX 大纲来自 `1024jp/tree-sitter-latex` 的 `swiftPackage`
分支；crates.io 的 `tree-sitter-latex` 0.1.0 在打包时漏了 `src/scanner.c`，parser 引用的 12 个
外部符号没有定义，链接失败。试过往上游取 scanner：crates.io 的 parser 与 latex-lsp 各 tag 的
parser 都不同（`STATE_COUNT` 4018 vs 3237、外部符号 12 vs 6），版本对不上；1024jp 的 fork 在
`e27d10e` 的 parser.c 有 44 MB，塞进仓库不现实。

于是按查询的语义写了一个线性扫描（`outline.rs::latex_entries`）：`\part`…`\subparagraph`
是 1–7 级标题，`\title` 与不在 `subfigure` / `subtable`（含星号）里的 `\caption` 是 title，
标题文本取花括号**内部**、空白折叠（`LaTeXOutlineFormatter` 的做法），条目 range 也取内部
range；注释、`\%`、可选参数 `[short]`、嵌套花括号都处理了。和解析器的差别是：这不是语法树，
所以语法上不成立的参数里出现的 `\section` 也会被收进来 —— 对一个「可导航的标题列表」而言，
这是更宽容的失败方式。五条单元测试覆盖层级、title/caption、subfigure 排除、注释与可选参数。

**捐赠面板是一个真窗口。** 上游非 App Store 构建（`#if SPARKLE`）的 `DonationView` 是一块
560 点的 `NSPanel`：咖啡图标、一句「全部功能免费」、一句「内购只在 App Store 版可用」，以及
*Open in App Store* / *Open GitHub Sponsors* 两个链接。SubText 两者都没有，所以面板照原样
搭起来，文案如实说明没有自己的捐赠渠道，两个按钮指向上游 CotEditor 项目。窗口标题 *Donation*、
不可缩放、居中。它进了面板冒烟（第 23 步），实机截图确认排版。

**剩下三条是平台受限，不是「没做」。**

* **打印 / 页面设置**：上游用 `NSPrintOperation` + `PrintTextView` 分页、画行号与页眉页脚。
  GPUI 没有打印面板 API，也没有页面布局模型，没有可交给系统的对象。状态栏现在直接说这一句，
  不再说「还没实现」。
* **书写方向 LTR / RTL**：上游设 `NSTextView.baseWritingDirection`。GPUI 的 shaping 支持
  字符级 bidi（阿拉伯文、希伯来文会正确成形），但没有段落基准方向 —— 双向文本的段落对齐与
  中性字符的方向无从设置。
* **布局方向 水平 / 垂直**：上游设 `NSLayoutManager.TextLayoutOrientation.vertical`；GPUI
  只做横向排版。

三条都保留菜单项，触发时说明缺的是哪个框架能力。矩阵状态从 ⏳ 改为 ⚠️，统计相应调整。

**验证**：工作区 **759** 条测试全绿、UI 测试 **26** 条全绿、24 步面板冒烟通过、clippy 零自有
警告、`cargo fmt --check` 干净；`tools/peek-panel.sh 23 Donation` 的截图在
`/tmp/subtext-donation.png`。

### 22.53 新建窗口：把「一个文档一个窗口」补回来

缺口表里「新建窗口」长期是 `⏳`，理由写的是设计决定：SubText 把文档都放在一个窗口的标签里。
核对上游后这个理由站不住。CotEditor 是 `NSDocument` 应用，`DocumentController.newDocumentAsWindow(_:)`
与 `newDocumentAsWindow(_:)` 都走 `newDocument(_:)`，区别只有前者把
`DocumentWindow.tabbingPreference` 暂时设成 `.manual`：

```swift
@IBAction func newDocumentAsWindow(_ sender: Any?) {
    DocumentWindow.tabbingPreference = .manual
    self.newDocument(sender)
    DocumentWindow.tabbingPreference = nil
}
```

也就是说 **⌘N 与 ⇧⌘N 都产生一个窗口**，⌘T 才是「在现有窗口里开标签」。矩阵里三行原来有
两行语义是错的：新建 = `new_tab`，新建窗口 = 提示。

**这一轮做了三件事。**

* `Workspace::open_new_window`：用同一份 `SyntaxManager` / `ThemeManager` 和当前 `Settings`
  克隆开第二个窗口，创建后 `activate_window`。`bridge::register` 已经支持多个 workspace，
  所以命令能直接找到它。
* 命令分发按前台窗口走。`bridge::Workspaces` 增加 `front: Option<EntityId>`：窗口激活观察器
  写入，`bridge::run` 先试前台 workspace，再退到平台 `active_window()`，最后才按注册顺序。
  这样从设置窗口、Quick Actions 面板触发命令时仍然落到背后的文档窗口。
* 菜单栏归前台文档窗口。菜单是 `App::set_menus` 上的应用级状态，多个 workspace 各自
  `refresh_menus` 会互相覆盖。现在只有 `front` 的 workspace 能安装菜单；后台窗口把签名算好
  但不碰菜单栏，等它被激活时清掉 `menus_built_for` 再重装自己的状态。窗口关闭时观察器会
  把 `front` 让给剩下的最后一个文档窗口。

**顺带修掉启动时多一个标签。** `lib.rs` 的注释一直说「替换空白的起始文档，而不是追加」，
实际 `Workspace::new` 无条件 `new_document`，命令行文件再由 `open_path` 追加，`subtext a.md`
于是并排出现「Untitled」和「a.md」。上游对应的是 `transientDocument`：只有一个空白的临时文档
时才允许被打开的文件替换。这里把构造拆成 `new`（写一个空文档）和 `new_with_paths`（命令行
给了文件就直接 `open_paths`，不建临时文档），`lib.rs` 改用后者。截图确认标签栏只有 `a.md`。
读不出来的路径（不存在、无权限）会让 `open_path` 只写状态栏，于是构造后再检查一次文档数，
为零就退回一个未命名文档 —— 否则会出现一个没有任何文档、编辑器与菜单状态都不知该画什么的窗口。

**测试**：`new_window_opens_a_second_document_window` 断言窗口数 +1 且新窗口能画帧；
`command_line_paths_do_not_leave_a_starter_tab` 断言 `document_count() == 1`，并顺带覆盖
读不出的路径退回一个未命名文档。UI 测试 23 → 25。工作区测试仍是 750 条，UI 测试单列。
多窗口的键盘路由没有自动化测试 —— 测试环境的窗口激活事件不像真实 `NSWindow`
那样到达 —— 这部分靠代码路径与实机启动验证。

**已知限制**：每个窗口的 `Workspace` 持有自己的一份 `Settings` 克隆。上游的设置是
`UserDefaults` 的单一模型，一边改主题、另一边立刻看到；SubText 现在要把焦点切过去（重建菜单时
读到的是自己那份）才会更新，两个窗口先后保存设置时也是后写者覆盖。共享设置模型是下一步，
不在这一条里。「关闭最后一个标签」已按上游处理：还有别的文档窗口时关掉本窗口
（`bridge::has_other_window`），只有最后一个窗口时保留一个空白文档，免得应用无处可显示。

### 22.52 工具栏：先对上默认项，再把调色板做出来

这一条从两个问题开始，第二个才是缺口表里那条 `⏳`。

**第一个问题是默认项就不对。** 矩阵只写了「工具栏 ✅（`update_window_options`）」，核对上游才发现
SubText 画的是 **新建 / 打开 / 存储 / 标题 / 侧栏 / 检查器**，而 CotEditor 的
`toolbarDefaultItemIdentifiers(_:)` 对文本文档给的是：

```
.syntax, .inspectorTrackingSeparator, .flexibleSpace, .toggleInspector
```

也就是**左边一个 Syntax 弹出按钮、中间弹性空隙、右边检查器开关** —— 没有新建/打开/存储，也没有
标题（标题在窗口标题栏里，SubText 一直在设）。这不是「少做了一点」，是**第一屏就不一样**。
旧行删掉，默认项按上游重排。

**第二个问题是调色板。** 上游的 `NSToolbarDelegate` 还有
`toolbarAllowedItemIdentifiers(_:)`：Syntax、Inspector、Text Size、Writing Direction、
Text Orientation、Indent、Comment、Tab Style、Wrap Lines、Invisibles、Indent Guides、
Keep on Top、Editable、Spell Check、Emoji & Symbols、Fonts、Find、Print、Share、Space，
以及 AppKit 的 `flexibleSpace`；*View ▸ Customize Toolbar…* 调
`runCustomizationPalette(_:)`，用户把项拖进/拖出并排序，配置随 `NSToolbar` autosave。
SubText 原来只回一句「工具栏还不能自定义」。

**做法**：新模块 [`toolbar.rs`](../crates/subtext-app/src/toolbar.rs)，把三样东西做成数据：

* `ToolbarItemId` —— 上游的标识符字符串（`syntaxStyle`、`textSize`、`flexibleSpace`…），
  serde 直接照抄。设置里因此是一份能和 CotEditor 逐项对照的清单，而不是一组下标。
  `#[serde(other)] Unknown` 让新版本写的、或手改错的标识符变成可丢弃的值 —— 否则整个
  `Settings` 反序列化失败，会静默回退到默认值（`Settings::load` 的既有规则）。
* `ALLOWED` / `DEFAULT` / `IMMOVABLE` —— 上游的允许项顺序、文本窗口的默认三项，以及
  AppKit 不许移除的 `flexibleSpace` + `toggleInspector`。`sanitize()` 去重、丢掉未知项、
  把两个不可移除项补回来（`flexibleSpace` 补在检查器开关之前）。
* 每一项的 label / 符号 / 动作。状态项在按下时显示选中态，对应上游的 `StatableToolbarItem`。

`ToolbarSheet` 是调色板，版面照 AppKit 的截图排：一句说明、**四列可用项格子**
（19 个非不可移除项，四行四列加最后一行的三个；每格画的是这一项变成的控件，所以格子里能直接
认出胶囊、弹出按钮和分隔块）、**当前工具栏的预览条**（左端写文稿名，中间是现有项）、
底部「显示」弹出按钮、*Default Set* 和 *Done*。格子尺寸、行距、格子块的固定宽度都来自 2×
截图（`TILE_WIDTH` / `TILE_HEIGHT` / `GRID_WIDTH`），四列是上游的排法，最后一行左对齐而不是
居中展开。

**调色板是工作区的浮层，不是 `Dialog`。** 这是这一条真正花时间的地方。AppKit 的调色板是
sheet，但**真实工具栏仍在它上方可见、可用**：项从格子拖进工具栏、在工具栏里改序、再拖出去。
`gpui_component` 的 `Dialog` 把整扇窗口遮住（`.occlude()`），后面没有任何东西能成为落点，
也没有开关能关掉这层遮罩。所以调色板由 `Workspace::render` 作为普通子节点画在标题栏下方：
绝对定位、水平居中、`PALETTE_WIDTH` 宽、自己带边框和阴影，只对面板自身 `occlude`。
标题栏和真工具栏因此仍在命中测试里，拖放的落点就是上游用的那些表面。

**手势与上游一致**：格子是拖动源（`ToolbarDrag::Palette`），工具栏的每一项包在一个带
`on_drag` / `on_drop` 的槽里（槽的 id 是 `("toolbar-slot", index)`）；落到槽上是
`insert_at` —— 新项插入、已有项移动；工具栏项之间的拖动是 `move_row`。拖出工具栏放到调色板的
预览条上就是移除。点击格子仍然切换加入/移除，因为拖动之外还得给一只手留一条路（上游只有拖动）。
每次编辑立即写回 `settings.toolbar_items` 并保存，和 `NSToolbar` 拖动结束就写 `UserDefaults`
一致。Escape 和 *Done* 关闭；没有 Cancel，上游也没有。

**没做的**：`Writing Direction`、`Text Orientation`、Spell Check、Emoji & Symbols、Print、
Share 这些项照列、照能加，按下时仍走原有的状态栏说明 —— 和菜单栏保留它们是同一条规则。
`ToggleSidebar` 是允许项里唯一的增项：上游只在目录文稿里提供它，SubText 的侧栏属于每个文稿。

**验证**：`toolbar` 单元测试 11 条（默认项、允许项唯一性、sanitize 的去重/补项、拖动落点、
调色板的加/删/恢复、序列化名字与未知标识符）；两条 UI 测试走真实指针路径 ——
`dragging_an_item_reorders_the_toolbar` 在打开调色板的窗口里把 `("toolbar-slot", 1)` 拖到
`("toolbar-slot", 2)`，再从 `toolbar_items()` 读回顺序（模型测试直接调 `move_row`，看不出手势
是否接上）；`dragging_a_palette_tile_adds_it_to_the_toolbar` 把格子的 Comment 拖到工具栏第一槽，
断言它插在最前 —— 这条同时验证浮层没有遮住工具栏。面板冒烟增至 23 步（第 22 步开调色板）。
截图走查用 `tools/peek-overlay.sh 22`：画面里默认工具栏是 **Markdown · 弹性空隙 · 检查器开关**，
调色板的四列格子、预览条与底部按钮都完整落在面板内。


缺口表原来写的是「Foundation 写 `?` / `＼`，`encoding_rs` 写 `&#65533;`」。这一轮没有再猜，
写了个 Swift 探针问 Foundation 本人：

```
shiftJIS: Aあ漢????   [U+0041 U+3042 U+6F22 U+003F U+003F U+003F U+003F]
eucJP:    Aあ漢????   [同]
latin1:   A??é???     [U+003F U+003F U+00E9 U+003F …]
cp1252:   A??é€??     [U+003F U+003F U+00E9 U+20AC …]
```

**一律 U+003F，没有 `＼`。** 缺口表里那个「/ ＼」是记错了 —— 至少对「编码写不出这个字符」
这件事，Foundation 只有一个答案。`＼` 大概是别处（制表符一类的可见化）的印象。

改法是一行：`converted` 的缺值与内容都过一遍 `.replace('\u{FFFD}', "?")`。
`encoding_rs` 用 U+FFFD 标位置，那是**解码器**的记号；把它原样显示出来，等于在这一列里放一个
CotEditor 不会放的字符。

探针已经搬进 `tools/probe-foundation-lossy.swift`（`swift tools/probe-foundation-lossy.swift`）：
它是一次性的问句，不是构建步骤，所以放在 `tools/` 里而不是测试里 —— 但它带着这段结论，下次有人
怀疑这条规则，跑一遍就有答案。

### 22.48 警告表：压缩列宽，而不是横向滚动

上游的 SwiftUI `Table` 把列压到面板宽度里、放不下的文字截断。SubText 一直是**双向滚动** ——
三列塞不进窄检查器时向右滚，理由写在代码里：「一个 Converted 半截够不着的警告，不算警告」。
这话对，但解法不对：上游根本不需要滚。

根因是组件库的 `TableHead` / `TableCell` 各自带一个 `MIN_CELL_WIDTH` 地板
（`table.rs:505/596`），三列的最小宽度加起来比窄检查器宽。好消息是地板在 `refine_style` 之前
上，所以单元格自己的 `min_w(px(0.))` 能把它按回去。

改法三行：表头与单元格都 `.min_w(px(0.))`，内层容器 `.min_w_0().truncate()`，外层去掉
`overflow_x_scroll()`。列于是按 `flex_basis` 分宽度，长文本带省略号。

截图（`peek-panel.sh 3`，混合换行的文档）：Inconsistent Line Endings 表两列完整落在检查器内，
右列贴右边、不再溢出。**三列的 Incompatible Characters 表没截到** —— 那张表要先把文档编码改成
窄编码才会出行，而改编码要点菜单，这条 shell 拿不到 AppleEvents（`-10004`，与系统设置里的开关无关）。机制是同一套（表头/单元格同一处改），
但「三列挤在一起长什么样」还是没人眼看过。

### 22.47 编码列表改成拖拽排序，去掉那对箭头

上游的 `EncodingListView` 是一个 `List(selection:)`：`.onMove` 拖拽排序、`.onDeleteCommand`
按 ⌫ 删除，列表下面只有 Add / Delete 两个图标按钮。SubText 一直是一对上下箭头 —— 能力相同、
手势不同，缺口表从 §8.11 起记着这条。

这一轮换成上游的手势：

* **行从 `Button` 换成 `ListItem`。** `Button` 没有 `on_drag`：GPUI 的拖拽挂在元素自己的
  interactivity 上，鼠标按下的命中目标是子元素时，外层包一个 `div().on_drag(…)` 收不到。
  `ListItem` 是组件库的列表行，`.selected()` / `.accessibility_label()` / `.on_click()` 与
  `Button` 等价，还自带 `on_drag` / `on_drop` / `drag_over`。
* **载荷是 `Dragging { id, label }`。** id 给落点用；label 给跟随指针的预览（`DragPreview`，
  GPUI 在窗口之上画它）。`drag_over` 把指针下的那一行染成强调色 —— 它会亮，就说明松手落在那里。
* **落点语义取「占位」。** 拖到某一行上就占那一行的位置，那一行让开：向下拖落在目标之后、向上拖
  落在目标之前。只有这条规则能让「拖到最后一行」真的到末尾。底层是 Foundation 的
  `move(fromOffsets:toOffset:)`，`landing_index()` 是它的纯函数形式。
* **拖选中行带走整个选区**（SwiftUI 的 `List` 也是如此），拖没选中的行只带它自己。
* **⌫ 删除。** 列表容器 `track_focus` + `on_key_down` 认 `backspace` / `delete`，点行时把焦点
  交给它 —— 上游是 `.onDeleteCommand` 挂在 `List` 上，行为一致。
* 说明文字改成上游那句 *Drag encodings to change the order:*。

**怎么验的 —— 以及一条被自己推翻的结论。** 起初这里写的是「手势验不了」：`osascript` 没有
辅助功能权限（`-10004`），`TestWindowExt::drag` 又「够不着这个对话框」。前半句是对的，后半句
只对了一半 —— 够不着的不是拖拽，是**测试里没有那条路径**。sheet 只依赖一个
`WeakEntity<Workspace>`，`new_invalid()` 就够渲染；把它直接挂进测试窗口，拖拽就能走。

于是 `dragging_a_row_reorders_the_encoding_list` 按下第一行、拖到第三行、松手，断言第一行的 y
变大 —— **一次通过**，`on_drop` 确实接到了 `move_dragged`。为此给 `subtext-app` 的
dev-dependencies 加了一行 `subtext-core`：集成测试只能命名包自己依赖的 crate，而 fixture 要构造
`EncodingList`。

### 22.46 大纲导航两项跟着光标置灰 —— 以及导航栏每帧都在重算的那份大纲

上游的 `validateUserInterfaceItem` 每次菜单打开都问一遍：*Select Previous / Next Outline Item*
能不能用，取决于 `canSelectPreviousItem` / `canSelectNextItem`。这两个问的不是「大纲空不空」，
是「光标前后还有没有条目」—— 光标在第一个标题里时，后退没有、前进有。一个布尔值说不出这件事。

§8.10 把这条记成偏差，理由很实在：GPUI 的菜单项 `disabled` 是烘进去的，要跟着光标动就得在选区
变化时重建菜单栏，而判断要解析缓冲区，`refresh_menus` 每两秒被脚本轮询一次，每次解析不划算。

**这一轮先量了那个「不划算」。** 在 release 下，`outline::entries` 跑一份 **918 KiB** 的 Markdown
（四十个标题）要 **112 ms**；同样大小、每 100 字节一个标题的病态文档要 **182 ms**。而导航栏的
`nav_outline` 每次重绘都在调它 —— 也就是说每敲一个字都在付这笔钱，只是没人拿大文件量过。

于是先补缓存，再谈置灰：

* `OpenDocument.outline: Option<Rc<Vec<OutlineEntry>>>`，失效点只有两个：`on_editor_changed`
  （与 `counts` 一起）和 `set_syntax`（换语法就是换规则）。一次编辑一次抽取，光标移动零次。
* `nav_outline` 读缓存；缓存冷时照旧抽取但**不写回** —— `render` 不该改状态。
* `MenuGates::for_editor(selection_empty, entries, selection)` 是纯函数，把「光标 + 大纲」映射成
  三个布尔值；`sync_menu_gates` 只负责比较与重建，三个字段收成一个 `MenuGates` 一起读写。
* 生成器 `GATED_ACTIONS` 多两条，产出 `.disabled(!state.can_previous_outline)`。门控解析器原来
  只认 `.disabled(state.…)`，这一轮补上 `!` 那一半。

**一处连带的行为变化**：`commands()` 会把置灰的命令从 Quick Actions 里剔掉，所以这两个命令在没有
大纲、或光标已在尽头时不再出现在 ⌘K 里。这与 *Straighten Quotes* 在空选区时被剔掉是同一条规则，
不是新行为 —— 两处测试因此改成「把三个门都打开再比对」。

验收：**740** 项测试（738 → 740）、21 个 UI 测试、clippy 零警告、fmt 零差异。新增两条：
`the_outline_items_follow_the_caret` 直接读平台收到的那份菜单树，断言三条门控各自跟着自己的字段走
（不是两条共用一个）；`the_outline_gates_follow_the_caret` 单测那个纯函数 —— 第一个标题里、
两条之间、最后一条之后、空大纲。`the_generated_table_gates_exactly_the_commands_that_say_so`
从「一条门控」改成「三条」。

截图：`outline-demo.md`（三个标题）打开后大纲面板列出 Alpha / Beta / Gamma，导航栏与菜单栏都在。
**菜单展开的样子没有截** —— 这条 shell 拿不到 AppleEvents（`-10004`，与系统设置里的开关无关），AppleScript 点不动菜单栏（`-10004`）。
门控的断言在 `the_outline_items_follow_the_caret` 里，读的就是平台收到的那份树，比截图更硬。

**还没治的**：抽取仍在主线程，1 MB 的 Markdown 每敲一个字 112 ms。上游是在后台任务里带延迟解析的。
这一轮把「每帧一次」降到「每次编辑一次」，没有改线程模型；已经记进缺口表。

### 22.45 UI 框架升到 gpui-kit 0.8.1：唯一的断点是键位

0.7.3 停在 10-12，0.8.0 / 0.8.1 是 10-19 / 10-26。这一轮先不写代码，把「升了会怎样」量出来 ——
三轮实测，全部在 `/tmp` 的副本上跑，本仓没动过一行：

| 组合 | 结果 |
| --- | --- |
| 0.8.1 + Rust 1.96.1（本机 stable） | 依赖自身编译失败：`gpui-pre-macos-0.3.10/src/window.rs:854/915/1021` 用了 `Option::map_or_default`（E0658） |
| 0.8.1 + Rust 1.99.1 | 本仓 7 处错误，全在 keystroke |
| `=0.8.0` + 1.96.1 | 零改动通过，`cargo check --all-targets` 零错误、测试全绿 |

两个坑。其一，`version = "0.8.0"` 是 caret，会解析到 0.8.1，要停在 0.8.0 必须写 `=0.8.0` ——
第一次实测就栽在这儿，白跑了一轮。其二，0.8.0 与 0.8.1 只差七天，但**只有 0.8.1 把 gpui-pre
从 0.3.9 抬到 0.3.10**，而要改代码的正是这个快照；0.8.0 那一档的破坏性变更（`ScrollBounce`
默认、`TabVariant::Folder`、`ResizeHandle::on_drag` 换参数）本仓一处都没碰上。

**唯一断点：键位。** 0.3.10 的 `Keystroke::parse` 只收 `&'static str`，且拒绝在没有
`OperatingSystem` 时解析 `secondary`；`KeyBinding::new` 用的正是它，还把 `Err` 变成 `.unwrap()`。
后果分两种：

* 动态键位（设置文件里的 snippet、脚本文件里的 script）→ **编译错误**，7 处；
* 静态键位（`keymap.rs` 的 75 条，其中 **69 条是 `secondary`**）→ **编译期一声不响、启动即死**。

第二种就是 §4.1 记过的失败模式（当时是 `control-` 写成 `ctrl-`），换了个修饰键名而已。所以
「测试会兜住」不成立：`every_binding_parses` 自己就死在 `default_bindings()` 里。

**改法**：

* 生成器新增 `secondary!` 宏，编译期拼 `cmd-`（macOS）/ `ctrl-`（其余）。第一版把 `if cfg!`
  内联进 75 条调用，rustfmt 把每条拆成七行，文件 717 → 1100 行；宏让它仍是「一条绑定一行」。
* 动态键位改走 `KeyBinding::load(…, cx)`，`snippets::bindings` / `scripts::bindings` 因此各多收一个 `App`。
* `free()` / `taken_by()` 改 `parse_with_os(…, host_os())`，新增 `host_os()`（`cfg!` 判平台）。
* `snippets::offered` 从 `bindings` 里拆出来：过滤规则是值得测的那一半，而它不需要 `App` ——
  于是 `bound` 测试还能留在默认测试集里，不必为了它开 `ui-tests`。

**一条自证伪**：第一版评估写的是「0.8.1 上 `test-support` 仍然不可用」。**错的。** 本地 crates.io
索引过期，只看到 `gpui-fast` 0.1.8；刷新之后 0.1.12 是有的，21 个 UI 测试照跑。结论依赖 registry
状态时，先刷新再断言 —— 否则会把「我这台机器不知道」写成「上游没有」。

**还没治的**：

* 两条行为变更没有测试覆盖，只能真机看：macOS 现在会 bounce（0.8.0 起组件默认开启），嵌套滚动
  不再串联（最内层吃掉整个手势，到末端也不外溢）。不接受就给容器加 `.scroll_bounce(false)`。
* `=0.8.0` 那条「零改动」是在 v0.3.7 的树上测的，v0.3.45 上没复测 —— 复测要再全量编一次，
  而结论只影响「退路」，不影响本次升级。
* 升级**没有关闭任何一条**已知缺口：它换的是手感与正确性（tab stop 对齐、光标裁切、滚动 clamp），
  不是功能清单。

**这一轮补上的验证**（都在升级提交之后）：`SUBTEXT_PANEL_SWEEP=1` 面板冒烟 22/22、退出码 0、
stderr 里没有 `FAILED` 也没有 panic —— 22 个面板在新框架上都能打开，说明 0.8.1 的破坏性变更
没有一处落在这些界面上。release bundle 打开后检查器四段渲染正常，只证明没画坏，不证明手感。

### 22.44 跑一次测试，改一次用户的设置文件

上一轮为了让拖拽测试「不污染设置」，在结尾把宽度写回原值。这一轮先问了一句：**写回本身是不是也在写？**
是 —— 而且不止这一处：

* `on_resize` 里 `workspace.settings.save()`（拖一下分隔线就落盘）；
* `remember_find_frame`（开合查找结果时落盘）；
* 打开文档时的最近列表。

实测（本轮开始时）：`~/Library/Application Support/subtext/Settings.json` 的修改时间在一次
`cargo test` 之后变了，`sidebar_width` / `inspector_width` 变成 `15.0` / `16.0`，而**最近文档的
20 条全是 `/tmp/subtext-ui-tests-*`** —— 用户自己的历史被测试挤掉了。

**根因**：`Settings::load()` / `save()` 都走 `resources::config_directory()`（`dirs::config_dir()`），
而 UI 测试打开的是**真 workspace**，生命周期和真应用一模一样。

**改法**（产品代码零行为变化）：

* `config_directory()` 在 `ui-tests` 特性下先看一个 `OnceLock<PathBuf>` 覆盖；
* `use_config_root(path)` 由测试 harness 在**第一次建 workspace 之前**钉住，路径是
  `temp/subtext-ui-tests-config-<pid>` —— 每次运行一个全新目录，所以 `Settings::load()` 一定读到默认值；
* 特性之外的构建里这两段都被 `#[cfg]` 编译掉。

**守卫测试** `the_ui_harness_writes_settings_into_a_temporary_directory`：断言 `Settings::path()` 在临时
目录下，并真切地存一次、读回来确认落在那儿。把覆盖那一句删掉，它立刻红：

```
settings must live under the temp dir during tests, not at
/Volumes/…/Library/Application Support/subtext/Settings.json
```

**顺带删掉的东西**：拖拽测试里「读完写回」那段。有隔离之后它是多余的 —— 而且它治不了根，
因为它做的事和污染的来源是同一个。

**还没治的一点**：这只隔离了**设置**。测试打开的临时文档、面板截图的临时 HOME 仍会散在 `/tmp`，
不过那些不影响用户。

### 22.43 分栏拖拽：前三次都错在坐标，不在 API

> 本节之前是 §22.28 / §22.29 的两次失败记录，结论都**不对** —— 保住原文，把更正写在前面。

**§22.28 说**「面板没有 `test_support()`、手柄没有 `ElementId`、`drag_to` 要两个可查元素、`Window::drag`
不公开」。**§22.29 说**「缺的是框架层：手柄可寻址，或者公开按坐标的拖拽模拟」。

这一轮三条全被推翻：

| 当时的结论 | 实际情况 |
| --- | --- |
| 没有按坐标的拖拽模拟 | **有**：`TestWindowExt::drag(from, to, cx)`（`gpui-kit/src/test.rs:43`）。当时找的是 `Window::drag`，没往测试扩展 trait 上看 |
| 手柄没有 `ElementId` | **有**：`resize_handle(("resizable-handle", ix), axis)`（`resizable/panel.rs:377`）→ `NamedInteger("resizable-handle", ix)` |
| 手柄不可寻址所以拖不到 | 不需要寻址 —— 拖拽按坐标走，问题只是**坐标算错了** |

**真正的错**：手柄横跨的是**面板的左边缘**，不是面板里的内容。Document 检查器里 `inspector-path`
是「值」那一列，左边还有一整列标签，所以它离分隔线 68px（= 16rem − 该列宽度）。前两次扫描
分别到 1..=64px 和 56..=96px —— **第一段差 4 像素就能命中**。

**改法：产品代码不用改。** 测试从设置里取宽度自己算位置：

```rust
let divider = window_width - px(pane_width * rem) + px(2.);
window.drag(point(divider, y), point(divider - px(60.), y), cx);
```

断言两件事：`inspector-path` 左移 40..80px；设置里的 `inspector_width` 变大（右栏左边缘左移 =
更宽）。结尾把宽度写回原值。

**一条测试卫生的发现**：`Settings::load()` 读的是**真实**设置文件，而拖拽会经 `on_resize` 把宽度写回。
前两次失败的第二个原因就是读到了上一次跑剩下的宽度（19.5 rem），按 16 rem 算的位置落在空处。
测试现在以读到的值为准，并在结束时恢复 —— 否则每跑一次就把检查器撑宽一点，直到撞上 26 rem 的上限。

**这条缺口从表里删掉了**（25 → 24）。两次「没测成」的记录留着，因为它们记的排除过程仍然有用：
不是 hover、不是事件顺序、不是偏移量 —— 最后剩下的确实只有坐标。

### 22.28 分栏拖拽：没测成，但终于知道卡在哪

缺口表里「拖动分栏的手势没测过」从 §8.13 挂到现在，理由一直写「没有 UI 集成测试可用」。§22.25 之后这句
话不成立了，于是试一次。

**做了什么**：`Workspace` 起来、显示检查器，先取一个面板**内部**元素的左边缘当基准（`inspector-path`，
§22.17 那个路径按钮），然后按平台的样子发三个事件 —— 在分隔线上按下、左移 80 px、抬起，看基准有没有跟着动。

**结果**：没有。而且不是「偏移量挑错了」—— 在基准左侧 1 / 2 / 3 / 4 / 6 / 8 / 12 px 各试一次，
七次都一动不动。

**为什么动不了**，两条都查到了：

| 查什么 | 结果 |
| --- | --- |
| 面板能不能按 id 找到 | `window.try_find(("resizable-panel", 0/1/2))` **全部 None** —— `ResizablePanelGroup` 画的面板没有 `.test_support()`，不进测试的注册表 |
| 分隔线有没有 id | 把已注册的路径全打出来（故意 `find` 一个不存在的 id，让 panic 把表列出来），里面**没有任何** `resize-handle` 之类的名字 |

所以现在这条缺口写的是：**要闭它，先给手柄或面板一个 `ElementId` + `test_support()`，再用
`TestWindowExt::drag_to`。** 这比「没有 UI 测试可用」有用 —— 后者听起来像做不到，前者是一次改动。

**顺带值得记的是那个 dump 技巧**：`find` 一个不存在的 id，panic 消息里会列出全部已注册路径。判断
「这个元素能不能测」不用猜，一次就够。

### 22.27 Mode 设置页：一个 7 rem 的列宽，加一个空 tooltip

§22.19 把这条记成「没修成」：Mode 页的标签列与控件之间空隙偏大、`Smart copy/paste` 换行，当时给
`options` 和它所在的行各加 `w_full`，截图 md5 三次相同，于是回退并记进缺口表。

**现在能量了**，答案也简单 —— 不是那两处：

| 量什么 | 改之前 | 改之后 |
| --- | --- | --- |
| 控件列起点 | 608 px | 528 px |
| 控件可用宽度 | 136 px | 216 px |
| `Smart copy/paste` 高度 | **35 px（两行）** | 18 px（一行） |

原因是算术：Mode 页的选项列**与模式列表并排**，总共只有约 340 px；`field()` 的标签列固定 12 rem（192 px），
留给开关的只剩 150 px，连 `Smart copy/paste` 都放不下。上游的 `Form` 给标签的是宽度的**份额**而不是常数，
同一个意思、更小的数：这一页用 `MODE_LABEL_COLUMN = 7.`（`field_with_column` 的第二个参数），
其它页仍是 12 rem。

`Automatically insert closing brackets and quotes` 仍然换行 —— **那是对的**：上游的 `Toggle` 那行写着
`fixedSize(horizontal: false, vertical: true)  // allow line break in Toggle`，长标签本来就允许折。所以
测试只盯短的三个。

**顺手抓到一个空 tooltip**：改完再截图，`Completion list includes:` 上压着一个白色圆角块。先怀疑是布局，
把 `mode_switch` 的 tooltip 去掉再截 —— 块没了；再改成「只有 `appkit_only` 时才挂 tooltip」，块也没了，
而那一行文字完整。原因是 `.tooltip("")` 会**照样造一张卡片**，鼠标停在没有说明的开关上就弹出一个白框。
现在是 `.when(appkit_only, |this| this.tooltip(…))`。

**这条缺口的教训**：当时判「与布局无关」是因为改了代码、截图逐字节相同 —— 那个推理对，但结论跳过了
「那到底是什么」。三条等价的截图只能说明「我改的不是那一处」，不能说明「那一处没问题」。现在有
`bounds()`，量一次就够。

### 22.26 把三次截图修出来的缺陷，变成三条会失败的断言

§22.25 让 UI 测试能用之后，先补的不是新功能，而是**过去三轮靠截图发现的那些布局缺陷** —— 它们的共同
点是「元素在，只是尺寸不对」，而 `ElementSnapshot::bounds()` 量的正是这个。

四条测试，三条带尺寸断言：

| 测试 | 断言 | 对应缺陷 |
| --- | --- | --- |
| `the_harness_itself_clicks_and_reads_back` | 点击进 handler、`find` 读回 | 先证明量具 |
| `custom_surround_shows_cancel_and_ok_and_ok_needs_a_begin` | 两个按钮都在且**宽度 < 200 px**；`Begin` 空时点 OK 不动缓冲；填了再点 sheet 关掉 | §22.24 |
| `multiple_replace_done_is_a_button_not_a_bar` | `Done` 宽度 < 200 px | §22.24 的「横贯对话框的横幅」 |
| `settings_buttons_keep_their_width` | General 的 *Manage Warnings…* 与 Format 的 *Edit List…* 宽度 < 200 px | §22.19 |

**每条断言都做过对照**，确认它真的会失败：

| 人为放回的缺陷 | 断言给出的信息 |
| --- | --- |
| `Done` 外再包一层 `div().size_full()` | `Done is 510px wide — it should be a button, not a bar across the dialog` |
| 去掉 *Manage Warnings…* 外面的 `h_flex()` | `Manage Warnings… is 536px wide — it should not fill the pane` |
| 把 `Done` 换回 `DialogClose` | 连 id 都不是 `multiple-replace-done` 了，`try_find` 直接失败 |

这一步值得单记：**没有对照过的断言不算断言**。`< 200 px` 这个阈值如果写错（比如写成 `< 600`），
测试会一直绿着，而界面会和修复前一样。

顺带把公共的启动步骤抽成 `open_workspace_with_document` —— 真实 `Workspace`、真实窗口、一份自己的
文档。里面有两处坑，注释里都写了：`open_path` 读文件在主线程之外（先 `run_until_parked`），对话框要
下一帧才进元素树（`render_frame` 两次）。

### 22.25 UI 集成测试：不是「不可用」，是一个版本号

缺口表里有一条从 v0.2 就写下的结论：「UI 集成测试不可用 —— 打开 `test-support` 会把 `gpui-fast`
家族拉进依赖图，而那一族把补丁版本钉死」。三轮走查里，这条被引用了至少五次，用来解释「为什么只能靠
截图」。

这一轮把它当结论去验，结果是一行：

```
error: failed to select a version for `cocoa`.
    ... required by package `gpui-fast-macos v0.1.7`   (=0.26.0)
    ... previously selected package `cocoa v0.26.1`    (^0.26.0, from gpui-pre-macos)
```

不是「拉不进来」，是**整个图里只能有一个 `cocoa`**，而 `gpui-fast-macos` 要 `=0.26.0`、锁文件里是
`0.26.1`。把 `cocoa = "=0.26.0"` 写成 `subtext-app` 的 dev-dependency，两边就都解析到 0.26.0：

```toml
[features]
ui-tests = ["gpui-kit/test-support"]

[dev-dependencies]
cocoa = "=0.26.0"
```

**特性默认关着**：打开它会把 `gpui-fast-*` 拖进依赖图，普通 `cargo test --workspace` 没必要付这份
编译成本。测试文件整篇 `#![cfg(feature = "ui-tests")]`，没有特性时它是一个空 target，普通跑不受影响。

两个测试（`crates/subtext-app/tests/ui.rs`）：

| 测试 | 断言什么 |
| --- | --- |
| `the_harness_itself_clicks_and_reads_back` | 点击真的走到 handler、`find` 真的读到结果 —— 先证明量具在工作 |
| `custom_surround_shows_cancel_and_ok_and_ok_needs_a_begin` | 打开真实的 `Workspace`，`surround_sheet` 之后 `surround-cancel` 与 `surround-apply` 都在；`Begin` 为空时点 OK 不动缓冲；填了 `«` 再点，sheet 关掉 |

第二条是 §22.24 的回归测试：那一节修的就是「按钮看不见」，而这条会直接失败在 `try_find` 上。
第一次写它时还踩了两件事，都记在文件里：`open_path` 读文件是异步的（要先 `run_until_parked`），
对话框要在下一帧才进元素树。

**没断言的**：确认之后缓冲里的文本。`text_op` 走 `window.defer`，落库在后续周期，而这条测试要锁的是
对话框本身 —— `textops::surround` 有自己的单元测试。

### 22.24 两个对话框的按钮：三个错结论一次修完

§22.18 给包围与颜色码对话框加 footer，理由是「没有 footer 对话框会塌到 `min_h`，内容被裁」。这一轮
重新走查，三处都站不住：

| 当时的结论 | 实测 |
| --- | --- |
| `screencapture -l` 截不到对话框 | **截得到**。`Custom Surround`、`Edit Color Code` 各截一张，对话框、字段、按钮全在 |
| 没有 footer → 高度塌陷、内容被裁 | 去掉 footer 后对话框完整：字段、`Cancel`、`OK` 都在 |
| `DialogFooter` 只渲染一个 `DialogClose` | 全部子元素都会渲染；问题在 `DialogClose::render` 是 `div().size_full()` —— 它在 footer 里占满整行 |

第三条是真正的原因，也是前两条的源头：`DialogClose` 占满整行 → 旁边的按钮被挤到框外 → 看着像
「只有一个按钮」，于是我加 footer、加宽、换 `DialogClose`，越修越偏。而最初「按钮看不见」的真实原因
只是**对话框太窄**（24 rem），右边被裁掉了。

**改法**（与上游一致：按钮画在视图里，不在对话框的 footer 里）。一共动了七处：

| 对话框 | 改动 |
| --- | --- |
| Custom Surround | 删掉 footer，`Cancel` / `OK` 由 sheet 自己画 |
| Edit Color Code | 同上（`Cancel` / `Insert`） |
| Incompatible characters（有损保存） | footer 里的 `DialogClose` → 普通 `Button` + `close_dialog` |
| Don’t Save（未保存关闭） | 同上 |
| Text encoding change | 同上 |
| Multiple Replace | footer 只有 `DialogClose`，被拉成整条横幅：换成普通 `Button`（`Done`） |
| Saved Scopes | 同上（`OK`） |

两个删掉 footer 的对话框还有个附带好处：`OK` 的置灰跟着输入**实时**变。footer 里的按钮只在对话框
重建时读一次 sheet，打字的瞬间它读不到。

**没动**的是设置窗口的编码列表对话框：它用的是 `DialogClose` + `DialogAction` 这一对，两个都是
`size_full()`，各占一半 —— 那正是组件库设计的用法。

工具那头：`tools/peek-overlay.sh` 改回 `screencapture -l`，不再截全屏再裁。全屏一旦有别的窗口浮在
上面（这次是系统的屏幕录制授权弹窗，正好盖住按钮行）就整个作废，而 `-l` 只取那个窗口。

**验证**（截图全部来自 `screencapture -l`）：包围对话框 `Surround with:` + `Begin:` / `End:` +
右对齐的 `Cancel` / `OK`（begin 为空时 `OK` 置灰）；颜色码对话框的色值、`Hexadecimal`、`Cancel` / `Insert`
都在框内，没有重复的按钮行；Multiple Replace 的 `Done` 从一条横贯对话框的横幅变回正常宽度的按钮
（这张是修前修后各一张，刚好说明白问题）。

**这是同一类错误的第三次**：前一次是「Quick Actions 结果够不着」，判错的原因都是**先信自己的探针，
后查框架源码**。`DialogClose` 那行 `div().size_full()` 就在 `dialog/footer.rs` 里，读一遍只要十秒。

### 22.23 Quick Actions：第一次看清它，顺带记一次误判

上一轮列的「可走查界面」里漏了 Quick Actions（浮动命令面板）。补进 sweep 第 22 步后，它第一次被拍照——
中间卡了四轮，卡的不是应用，是**看不见的窗口**。

**为什么之前拍不到**。面板是 `WindowKind::Floating`（`NSPanel`），窗口一直在：

```
6389  layer=3  alpha=1.0  onscreen=false  500x333  Quick Actions
```

有尺寸、有层级、alpha 1，`winlist` 也能列出来，但 `onscreen=false` —— **应用不是前台时，浮动面板不上屏**。
`screencapture -l` 截它得到空白，全屏截图里也没有它。三次二分把这条钉死：

| 试验 | 结果 |
| --- | --- |
| 同代码改 `WindowKind::Normal` | `onscreen=true`，立刻可见 |
| 打开后连调两次 `activate_window()`（都返回 Ok） | 仍 `onscreen=false` |
| 用 `open <app>` 让应用成为前台 | `onscreen=true`，出现 |

第三条同时是**对照组**：把 `activate_window()` 那两行注释掉重做一遍，应用前台时面板照样出现 —— 说明
「打开后要显式激活」这个判断是错的，那两行改动已撤回。留下的只有 sweep 第 22 步。

**拍到的样子**（预填 `save`、注入击键得到）：

```
🔍 save
◻ Save                                      ⌘S      ← 高亮
◻ Save As…                                 ⇧⌘S
◻ Revert to Saved
◻ Syntax › Verilog                    Format › Syntax
◻ Transformations › Convert to Full Width
◻ Transformations › Convert to Half Width     ← 被下边切掉一半
```

字段、图标、面包屑、快捷键、高亮都对。列表比窗口高时，底部那半行是滚动边缘 —— 先按 ↑↓ 把高亮压到最后一条，
再截一张：高亮落到
`Stack Editors Vertically`，列表整体上移，前几条滚出视野。**方向键与滚动都正常**。

```
🔍 save
  Format › Syntax                       ← 已滚出上边缘
Transformations › Convert to Full Width
Transformations › Convert to Half Width
Transformations › Convert Alphanumeric Text to Full Width
Transformations › Convert Alphanumeric Text to Half Width
Stack Editors Vertically                ← 高亮（第 9 条）
```

**这里我判错过一次，值得记下来。** 第一版探针在同一帧里先打 `save` 再派发 8 次 `SelectDown`，
高亮一动不动，于是写成「第 6 条之后够不着」并记进缺口表。实际原因是**动作发得太早**：查询落地后
结果行是在观察者回调里重建的（`refresh` 走 `observe_in`），同一帧里 palette 还是空的，8 次下移
都落在空列表上。把动作延后 900 ms 再发，高亮一路走到最后一条 —— 列表本来就会滚（组件自己就有
`moving_past_the_visible_rows_scrolls_the_list` 这个测试）。那条缺口已从表里删掉。

**量具的第五次**：前四次是「旧进程还在」「`-l` 截不到 overlay」「侧栏根本没开」「窗口存在但
`onscreen=false`」，这次是「在空的列表上按键」。五次的共同形状一样 —— **工具没报错，但答的不是你问的
那个问题**；而这次我差点把它写成产品缺陷。

### 22.22 走查收官：侧栏两页与查找面板，外加一个「单步不自足」的工具修正

§22.18–22.21 建立了方法，这一轮把剩下的界面看完：Folder Find 侧栏、File Browser 侧栏、
Find & Replace 浮窗。**三处都没有布局缺陷**——侧栏的分段 TabBar、文件列表、Folder Find 的
搜索行与选项弹层，查找面板的双字段加三复选框加消息位，都与上游对得上；编辑器里的语法着色
（Markdown 标题）也在截图里确认了。

一个值得记的发现不在应用里，在**工具里**：`peek 19` 拍出来「什么都没有」——不是 File Browser
画不出来，是 step 19 只**切换**侧栏页签、不**打开**侧栏（sweep 里 step 18 先跑过，sidebar 已经
开着；单独 peek 就露馅了）。修法是让 step 19 自己 `show_sidebar = true`——**每个 step 要能独立
成立**，否则「面板 n 画得对不对」这个问题在 n 依赖前序 step 时根本没法回答。这是「量具骗人」
系列的第三次，前两次分别是不等进程退出就截图、以及 `-l` 截不到对话框。

至此 sweep 的 21 个界面 + 关于/控制台之外可走查的全部界面都过了一遍截图。

### 22.21 把走查变成工具，把缺陷变成清单

§22.18 到 §22.20 三轮一共修了 11 处界面缺陷，每一处都是「截图才看得见」。这套办法有效，但当时
用的是 `/tmp/peek3.sh` —— 一个随手写的脚本，换个会话就没了。这一轮把它固化下来：

* **`tools/peek-panel.sh <step> <窗口标题>`** 截真窗口（文档、设置、控制台、关于）；
* **`tools/peek-overlay.sh <step>`** 截对话框 —— 必须截全屏再裁，因为 `screencapture -l`
  拿的是窗口自己的 backing store，而 `open_dialog` 画在它之上。

两份脚本里都写进了踩过的两条：轮询 `pgrep` 等上一个进程**真的**退出（`pkill` 返回不等于它已
消失），以及 `step` 的取值表。

**`docs/UI-CHECKLIST.md`** 是另一半：11 处缺陷归成 7 条，每条都指到具体文件与提交：

| 规则 | 次数 |
| --- | --- |
| 放进列里的控件会沿交叉轴被拉满 | 3（*Manage Warnings…* / *Edit List…* / *Learn More…*） |
| 定宽容器里并排放不下，右半被静默裁掉 | 2（Custom Surround 的 `End:` / 色值 `#00`） |
| 固定高度超过可用空间，把后面的东西顶出窗口 | 2（Shortcuts 的按钮、设置窗口的 `window_bounds`） |
| 标签列要么都走 `field`，要么都不走 | 1（`Indent width:`） |
| 组件库硬编码的地方不硬碰 | 2（`Button` 居中、`DialogFooter` 只认一个 `DialogClose`） |
| `ghost()` 是「没有边框」，不是「低调」 | 1（Snippets 的 `+` / `−`） |

**顺带修掉 Snippets 的 `+` / `−`**（§22.20 里没定位到的那条）：它们用了 `.ghost()`，所以只剩两个
图标。去掉之后是有边框的小按钮，与上游的 `NSButton` 一致。

清单最后是一份 7 条的自检，改界面之前逐条过一遍。

### 22.20 设置窗口剩下五页：按钮在窗口外面、标签不在同一列、文案里有反引号

§22.19 走查了四页，这一轮把剩下五页（Window / Edit / Snippets / Shortcuts / Integration）看完了。
三页各有一处，都不是猜的：

| 界面 | 症状 | 原因与修法 |
| --- | --- | --- |
| Shortcuts | 底部的 *Restore Defaults* 与旁边那行说明**只露出上边缘** | 列表 `max_h(28rem)` 太高：整页是可滚动的，列表一长就把按钮行推出窗口底边。降到 22 rem，按钮回到窗口里 |
| Window | `Indent wrapped lines by [−] 2 [+] spaces` 的 **`spaces` 被右边缘裁成 `spac`** | 标签 + stepper + 单位比可用的 362 px 宽；加 `flex_wrap` 让它折行（`spaces` 落到下一行，完整可见），并把 stepper 的数值区从 4 rem 收到 2.5 rem |
| Edit | `Indent width:` 的标签**贴在面板左边缘**，与 `Prefer using:` 不在同一列 | 这一行没有走 `field`（那个 helper 给标签一个 12 rem 右对齐的列），是裸的 `div`。补上同样的列 |
| Integration | *Learn More…* 被拉成整行；说明文字里露出 **Markdown 反引号**（`` `cot` ``） | 按钮包一层 `h_flex`（同 §22.19 的两处）；反引号换成弯引号 —— 那是界面文案，不是 README |

**Snippets 页没修**：表格下面那两个 `+` / `−` 只是两个图标，没有按钮的背景与边框，看着像两个符号。
没找到它们在哪构造，也不该猜着改，记进缺口表。

九页现在都走查过一遍。**Appearance 与 Mode 是唯一两页仍有已知问题**的（Mode 的间距，见缺口表；
Appearance 没发现缺陷）。

### 22.19 设置窗口：全屏宽、两个被拉成整行的按钮、一列居中的编码

接着 §22.18 的走查方法往下看设置窗口的九个页。第一张截图就不对：**设置窗口开成了 1536 宽**（主窗口的
宽度），内容只用掉 530，右边三分之二空着。`open_settings` 的 `WindowOptions` 只设了
`window_min_size`，没有 `window_bounds` —— 于是继承主窗口的尺寸。补上 `WindowBounds::centered(760 × 580)`
之后，页面的问题才看得清：

| 界面 | 症状 | 原因 |
| --- | --- | --- |
| General | `Manage Warnings…` 按钮被拉成整行 | 按钮直接挂在 `v_flex` 上，列的交叉轴是 stretch |
| Format | `Edit List…` 同上 | 同上 |
| Format | **编码列表每一项都居中** | 行是 `Button`，而 `Button` 的内部布局硬编码 `justify_center` |
| Mode | 标签与控件的间距偏大、复选框文字换行 | 未定位，见缺口表 |

三条都修了：前两个各包一层 `h_flex`；列表行保留 `Button`（要它的选中态与键盘可达性）但把
`.label()` 换成 `.child(div().w_full().child(label))` —— 占满宽度的子元素让文字贴住前沿，而 `Button`
的居中只作用在它自己那层。

**Mode 页没修成，也没有留下改坏的痕迹**。试过给 `options` 和它所在的行各加 `w_full`，截图 md5 三次
完全相同 —— 说明那两处与布局无关，于是把改动回退掉。留下一处不起作用的「修过」比留着 bug 更糟：
下一个人会以为那里已经查过。

**这一轮也踩了一次量具的坑**：`peek3.sh` 一开始用 `pkill; sleep 1` 换进程，三次截图 md5 一模一样。
`pkill` 返回不等于进程已退出，截到的是上一轮的窗口。改成轮询 `pgrep` 直到进程真的消失，才拿到正确
的图 —— 而**先怀疑「改动没生效」、后怀疑「量具在骗人」，顺序反了**。

### 22.18 截图走查：两个对话框的按钮一直是不可见的

> **§22.24 更正**：这一节的两个工具结论都是错的 —— `screencapture -l` **能**截到对话框，
> 而「没有 footer 的对话框会塌陷」也不成立。当时看到的裁切其实是**宽度不够**。下面的文字保留原样，
> 作为「诊断错在哪」的样本，改法见 §22.24。

`panel_sweep` 证明 21 个界面「打开不崩」，但从来没看过它们「画得对不对」。这一轮加了一个
`SUBTEXT_PANEL_PEEK=<n>`（打开第 n 个界面并停住），配上截图，走查了包围、颜色码、多重替换和
两个检查器。

**第一个发现是方法错了**：`screencapture -l <windowid>` **截不到 GPUI 的对话框**。`window.open_dialog`
把对话框画在窗口之上的一个独立合成层里，`-l` 截的是窗口自己的 backing store，所以之前所有
「sheet 已打开」的判断都只证明了「进程没崩」。改成截全屏再裁出窗口区域，对话框就出来了。

**第二个发现是真的缺陷**，一共三处：

| 界面 | 症状 | 原因 |
| --- | --- | --- |
| Custom Surround | 只有 `Begin:`，没有 `End:`；**没有任何按钮** | 对话框没有 `footer`，而 sheet 自己画的按钮行在定宽对话框里放不下；两个 `label` + `field` 并排放不进 |
| Edit Color Code | `Notation:` 的值被截成 `Hexade`，色值被截成 `#00` | 同上：26 rem 的定宽装不下 label 列 + 值 |
| 两者 | 底部没有可见的确认按钮 | `DialogFooter` 里放普通 `Button` 之后**完全不渲染**；只放 `DialogClose` 才显示，且只有一个 |

修了三处：两个对话框都加 `footer`（`DialogClose` + Cancel）并加宽到 32 rem；`Begin` / `End` 改成上下排；
颜色码的 label 列因此有了足够宽度。

**到这一步还剩一半**：`OK` 依然不可见。试过四种写法 —— `DialogFooter` 里放两个普通 `Button`（都不渲染）、
放 `Button` + `DialogClose`（只渲染后者，且被拉伸成整行）、只放 `Button`（不渲染）、两个 `DialogClose`
（只渲染第一个）。结论是组件库这一版的 `DialogFooter` 只认一个 `DialogClose`。**如实记进缺口表**，
没有为了让它出现而自己画一个浮在上面的按钮 —— 那样会和对话框的键盘焦点、Esc 语义打架。

所以现在的行为是：**Enter 提交，footer 的 Cancel 取消**。上游的 `CustomSurroundView` 也是
`onSubmit(self.submit)`，Enter 本来就是主路径；缺的只是一个可见的 OK 按钮。

**顺带修好的**：包围对话框的 `Begin` / `End` 提示说明（`End` 的 placeholder 跟着 `Begin`）在这个
布局下也正常了；颜色码的 `Hexadecimal` 不再被截。

### 22.17 检查器的两处：路径的中间省略与四段的展开动画

缺口表里这两条挨着，理由都写着「组件库没这个能力」。读一遍组件库，两条都有一半是错的。

**路径**。上游 `truncationMode(.middle)` + `help` tooltip + `.textSelection(.enabled)`。
SubText 用的是 `div().truncate()`，只截尾部，也没有 tooltip。三件事里：

* **中间省略能做** —— `subtext_core::textops::middle_elided(text, limit)`：按字符数取头尾，中间一个
  `…`，尾巴给更大的份额（路径的最后一段才是识别文件的那部分）。按字符而不是按像素，是因为 GPUI
  没有「量一下这个 label 有多宽」的办法，而检查器是可拖宽的 —— 取一个能填满默认宽度的字符数，
  宽了就浪费一点，窄了由 `truncate()` 兜底。四条单元测试盯住：短的原样、长度正好等于 limit、
  头尾都在、中文按字符数不按字节。
* **tooltip 能做，但要换控件** —— `ManagedTooltipExt` 是组件库的 `pub(crate)`，`div` 挂不上；
  而 `Button` 有 `.tooltip()`。所以路径变成了一个 ghost 按钮：悬停看全文，**点一下把完整路径复制
  到剪贴板** —— 正好是上游 `.textSelection(.enabled)` 留给用户"拖选复制"的那件事。
* 可选中不做。

**动画**。注释里写「`Accordion` 的 chevron 在后、标签样式不对，所以用无样式的
`AccordionTrigger`，动画一并舍去」—— 前半对，后半是把两件事捆在一起舍掉了。`Accordion`
的动画不在 `Accordion` 里，而在三个基元上：`spring(id, target, policy, window, cx)` 给出 0…1 的
progress，`MotionReveal::new(id, progress, content)` 按高度裁剪，`AccordionPanel.open(..)
.keep_mounted(..)` 决定 settled 之后要不要卸载。照这三件装配即可，trigger 仍然用无样式的那个：

```rust
let progress = spring(
    ElementId::from(("inspector-section-body", index)),
    if open { 1. } else { 0. },
    cx.theme().motion_tokens().spring_control,
    window,
    cx,
);
```

`keep_mounted(progress != 0. || cx.reduce_motion())` —— 与 `Accordion` 一字不差：折叠到底时
卸载（省掉 layout 与 paint），开合过程中保持挂载（否则动画没有内容可以裁）。`spring` 要
`window`，所以 `render_document_inspector` 与 `inspector_section` 各加了一个参数 —— `render_inspector`
本来就有，往下传而已。

**验证**（探针 + 截图）：一个路径长 58 字符的文件，检查器宽度 190 px ——

```
Full Path    /tmp/pr…long-name.rs  ⊙
```

中间省略落在 `…`，文件名完整，箭头在右。第一版 limit 取 36 是错的：按钮被父容器挤掉，路径
开头被裁成 `tmp)probeI`，尾部又被 `truncate()` 截了第二次，两个省略号连着出现 —— 这是截图才
看出来的，`middle_elided` 的输出本身完全正确。取 20 之后两个省略只剩一个。

### 22.16 状态栏的计数改成缓存的：一次探针排除与一次实测的性能修复

这一轮本来在追「还有哪些钩子漏接」，第一个目标是状态栏的行列号 —— 它只在 `render_status_bar` 里
从编辑器读，而光标移动时不一定会 `cx.notify()`。探针把 `Workspace::render` 打上日志之后：
**每次光标移动都重绘**（`render caret=9`、`render caret=4`），行列号一直是新的。**怀疑不成立**，
这是个负结果，但它把真正的问题指出来了：

重绘是热路径，而 `render_status_bar` 每次重绘都做两件 O(n) 的事 —— `state.value().to_string()`
复制整篇文本，以及 `CharacterCount::of(&text, …)` 数一遍字符、词与行。**实测**（1 MB 文本，
release）：

```
PROBE bytes=1020000
PROBE 31.575916ms lines=20000 words=160000
PROBE 24.397167ms
PROBE 23.386583ms
```

24 ms 一次，而每一次光标移动、每一次光标闪烁都会重建状态栏。1 MB 的文件里移动光标因此是明显
掉帧的。

**做法**：把三个计数挂到 `OpenDocument` 上（`counts: Option<CharacterCount>`），`render` 的
第一步 `ensure_status_counts` 补算，`on_pane_changed`（文本变化的唯一入口）把它置回 `None`。

放 `render` 顶部而不是 `render_status_bar` 里，是因为后者是 `&self` —— 想在里面对 `self` 做懒
求值就要把它改成 `&mut self`，而它在 `.when(…)` 闭包里被捕获，借不出来。`render` 本身是
`&mut self`，在那里补算最省事。

**验证**（探针）：1.11 MB 的 Rust 文件，打开后移动 5 次光标 ——

```
PROBE counted 0 bytes        ← 启动时的空文档
PROBE counted 1110000 bytes  ← 打开时算一次
（之后 5 次光标移动，一次都没有再算）
```

**没有做的**：`text.to_string()` 那一份复制还在（1 MB 约 0.3 ms），`status_position` 也仍要扫
一遍找行号。把这两件也变成增量需要给文本建立行索引，而编辑器的 `LineIndex` 没有暴露成"给我某
偏移的行列"的形式 —— 与这一轮的量级（0.3 ms 对 24 ms）相比，不值得一起做。

### 22.15 括号配对跟随光标：缺口表与自己的注释打架

矩阵里这一条写着「上游在每次选区变化时跑，SubText 只在编辑后跑 —— **编辑器不报纯光标移动**」。
但 `subscribe_pane` 的注释写的是相反的话：

> The editor notifies whenever it repaints, **which includes every caret move and every selection
> change** — the two things the menu bar has to follow and the two it never reports as an
> `InputEvent`.

两句话不可能都对。探针一测就知道：把光标从文首移到一段选区上（不动一个字节），
`menu_selection_empty` 从 `true` 变成 `false` —— 而那个值只有 `observe(editor)` → `defer` →
`sync_menu_gates` 这条路会改。**编辑器确实在每次重绘时通知，光标移动也算**。

所以这不是「框架不给」，是**接线漏了一处**：`sync_menu_gates` 挂在 observe 上，而
`flash_matching_bracket` 只挂在 `InputEvent::Change` 上。括号配对因此只在打字后闪，光标走到括号旁
不闪 —— 与上游 `selectionDidChange` 的行为不同。

**做法**：把配对判断放进同一个 `defer`，并做两层去重，因为 observe 的通知密度是「每次重绘」：

1. **先比选区**（一次 `Range` 比较）。光标闪烁、滚动重绘都不改变选区，于是连配对都不去扫 ——
   这一步是必须的，`matching_symbol_pair` 要按对计数嵌套，对大文件是 O(n)；
2. **再比配对**。光标沿同一个 `foo(bar)` 一格一格移动时配对不变，不能每步都重新淡出。

编辑那条路径（`on_pane_changed`）在调用前把选区记录清空 —— 文本在光标底下变了，配对可能变而
选区没变，去重不能把这次跳过去。

**验证**（探针）：`fn main() {\n    body();\n}\n`，光标从文首移到 `{` 后（偏移 11）——

```
PROBE step 2: caret -> 11
PROBE bracket pair=Some(24..25) prev=None      ← 第一次，闪
PROBE bracket pair=Some(24..25) prev=Some(24..25)  ← 后续重绘，被去重
```

`Some(24..25)` 是最后一行的 `}`；把光标移到 `main` 中间时返回 `None`，记录随之清空，回到括号旁
会再闪一次。

**这条缺口不算「平台受限」**：它一直是能做的，只是理由写错了。§22.13 刚给缺口表立了「每条都要
能回答查了哪里」的规矩，这是同一个毛病在本轮的第二次发作 —— 而且这次是**文档和代码注释互相矛盾**，
本来只要读一眼注释就能发现。

### 22.13 把「未实现」逐条回到上游核对

§22.12 结尾发现一件事：`Create Issue Report` 在矩阵里记的是「状态栏提示」，看起来像平台限制，
实际上上游的实现是「建一份填好的文档」，完全做得了 —— 当初没查就写下了难度。同一类错误在
§22.8（说是没有居中接口）、§22.10（说是拿不到 `Window`）已经各犯过一次。

所以这一轮把矩阵里剩下的 11 条 `⏳` 逐条回到上游源码核对了一遍。**十条里有五条的理由不准确**：

| 条目 | 原记的理由 | 核对结果 | 依据 |
| --- | --- | --- | --- |
| 向上/下扩展列选择 | 需要编辑器的视觉行模型 | **是多光标**：`selectColumnUp/Down` 调 `addSelectedColumn(affinity:)`，在第一个选区上方**加一个插入点**；`EditorState` 只有一个选区 | `EditorTextView+CursorMovement.swift:627` |
| 显示 Unicode 输入面板 | （空） | AppKit 系统面板 | `DocumentWindowController.swift:989` — `NSApplication.orderFrontCharacterPalette` |
| 字体面板 | 提示走 Format ▸ Font | AppKit 系统面板；但**字体族与字号已有等价入口**，应记 🔁 而不是 ⏳ | `DocumentWindowController.swift:1014` — `NSFontManager.orderFrontFontPanel` |
| 共享 | （空） | AppKit 弹出层 | `NSSharingServicePicker` |
| 事件脚本 | 无对应钩子 | 派发的是 **Apple event**（`cEd1` / `edod` / `edsd`），且脚本必须是带 `CotEditorHandlers` 的 **app bundle** | `ScriptDescriptor.swift:61`、`ScriptManager.swift:112` |
| 新建窗口 | 提示以标签页打开 | **设计决定**，不是能力缺失 —— 上游两种都有 | — |

**做实了一条**：`ShowHelp` / `OpenHelpAnchor` 从「文档在源码树里」改成打开仓库的 `docs/` 目录
页面。上游按锚点翻帮助书（`openHelpAnchor:inBook:`），纯可执行文件没有帮助书；`docs/` 是这个
项目真正维护的文档，就是那个位置。

其余五条（打印、书写方向、布局方向、工具栏自定义、捐赠）核对后维持原判：打印是
`NSPrintOperation`，书写/布局方向是 `NSLayoutManager` 的竖排支持，工具栏自定义是
`NSToolbar` 的 `customizationPalette`，捐赠是没有账户可指 —— 都不是「没查就写」。

**留下的教训写进缺口表的规矩**：以后每条 `⏳` / `⚠️` 都要能回答「查了上游哪个文件 / 哪个
框架 API」，回答不出来就先别写理由。

### 22.12 创建报告：把「一条提示」变成一份填好的文档

`Help` 菜单里有三条一直只是状态栏提示：「CotEditor Web Site」「Report Issue」「Create Issue
Report」。前两条本来就该是打开网页，第三条不是 —— 上游的 `createBugReport(_:)` 打开的是**一个
新的未命名文档**，内容来自 `IssueReport().template`，语法设成 Markdown，然后把光标留给用户去写
「怎么复现」。版本号和系统正是报告里最常写错的两项，上游不让用户手打。

**做法**：`subtext-core` 新增 `issuereport`，纯函数 + 参数化的环境：

* `Environment { version, system, language }`，`detect()` 去问机器；
* `IssueReport::template(&Environment)` 拼出上游那份文本 —— 描述段、25 个短横线、`##
  Environment` 与三行环境，后面 `## Short Description` / `## Steps to Reproduce the Issue` /
  `## Expected Result`，标题之间空**两**行（上游 join 的分隔符就是三个换行），好让人直接往下写。

应用侧 `create_bug_report` 用 `Document::untitled` + `set_text(text, dirty = true)` 建文档，
语法名 `"Markdown"`，走 `push_document`，于是它就是一个普通的、可保存的标签页。

**两处不照抄上游的地方**，都在注释里写了理由：

* **语言**。上游问 `Locale.current` 再翻成英文名（`Chinese`）。GUI 进程在 macOS 上**不继承
  `LANG`**，只读环境变量会对几乎所有人答 `–`；而 `zh-Hans_US` → `Chinese` 要 Foundation 的
  `localizedString(forLanguageCode:)`，自己维护一张表只能近似。所以取 `defaults read -g
  AppleLocale`（`zh-Hans_US`），退回环境变量，最后才是 `–`。
* **系统版本**。`sw_vers -productVersion` 是 macOS 上唯一能拿到产品版本的办法（和
  `ProcessInfo.operatingSystemVersionString` 同一个值）；Linux / Windows 没有对应调用，
  就只报平台与架构 —— 在报告里猜一个版本号比缺一个更糟。

新增的两条 URL（官网 / 报告问题）与「发行说明」都用 `App::open_url`。**发行说明**这一条也顺手
说明了：上游的 What's New 是独立窗口，内容是新版本的功能说明，离它最近的东西是同一版本的
release notes，所以这一条打开 release 页面，记在矩阵里是 🔁 而不是 ✅。

**验证**（探针 + 单元测试）：程序化调用 `create_bug_report` ——

```
PROBE tabs 2 -> 3 syntax="Markdown" dirty=true bytes=353
PROBE | Fill in the following template, then post it on [GitHub Issues](...)
PROBE | -------------------------
PROBE | ## Environment
PROBE | - SubText: 0.3.13
PROBE | - System: macOS 27.0.1 (aarch64)
PROBE | - Language: zh-Hans_US
```

五个单元测试盯的是版式：描述段与 25 个短横线、三行环境各就各位、标题之间是三个换行、
末尾只有一行、缺 locale 时打的是 en dash 而不是空。面板冒烟加了一步（21），退出码 0。

**没做的**：`Help ▸ Release Notes` 在上游走帮助系统（`openHelpAnchor:`），SubText 没有帮助书，
仍是状态栏提示 —— 与「发行说明」不是同一条命令，没有合并。捐赠窗口保留提示：SubText 不收钱。

### 22.10 大纲选中居中：一句错误的理由与两层正确的延迟

§22.8 把「居中显示选区」做出来之后，缺口表里还剩一条「大纲行只滚入可见，不居中」，理由写的是
「选中行的处理器是 `cx.observe` 的回调，拿不到 `Window`」。**这条理由是错的** —— 框架里有
`Context::observe_in`，回调签名就带 `&mut Window`，和同一个构造器里 `subscribe_in` 是一对。
改成 `observe_in` 之后 `defer_in` 立刻可用，于是这一条从缺口变成了接线。

但接上之后并没有居中，反而更糟：视图跳到**第一行**。原因是几何的时效性 ——
`prepaint_caret_geometry` 在每一帧的 prepaint 里写入，它描述的是**已经在屏幕上**那一帧：

1. `set_selection` 触发一次通知，排出一帧，记作 N；N 的 prepaint 才会带上新光标；
2. `on_next_frame` 的回调跑在**它登记的那一帧之前**，所以第一层看到的仍是选区之前的光标；
3. 第二层的回调跑在 N+1 之前 —— 此时 N 已经 prepaint 过了，几何是新光标的。

于是「刚设完选区就居中」要**两层** `on_next_frame`。探针把两个版本的读数摆在一起：

| 延迟 | 滚动偏移 | 可见行（42 行视口） | 说明 |
| --- | --- | --- | --- |
| 一层 | `0` | `1..43` | 读到文首的光标，把视图顶回第一行 |
| 两层 | `-5587.5` | `279..321` | 光标在第 300 行，落在第 22 行 —— 正中 |

「一层」那次的 `0` 是关键证据：目标偏移 = 视口中线 − 光标 y，得到 0 只可能是因为光标 y 恰好等于
中线，也就是光标还在文首那一带。

**验证**（探针）：400 行的 Markdown、选区放到第 300 行，居中后 `offset=-5587.5`、可见行
`279..321`。与 §22.8 的算式一致（视口 110+788，中线 504，`504 − 6091.5 = −5587.5`）。

### 22.9 面板冒烟：让「从没打开过的界面」也能被跑一遍

这一轮之前，判断一个面板有没有坏只能靠点。截图这条路在沙箱里也断了（系统要屏幕录制授权），
于是把一次性的扫测做成**常设的**：`SUBTEXT_PANEL_SWEEP=1` 让 debug 版在启动后依次打开
19 个界面 —— 三个 sheet（包围、颜色码、多重替换）、三个检查器页、查找面板、九个设置页、
关于窗口、侧栏的两个页 —— 每开一个打一行日志，全部开完就退出。（§22.11 加上了控制台、§22.12 加上了「创建报告」那条命令开的新文档，现在是 21 个。）

判据是两条：退出码 0，日志里 19 行 `ok`。任何一处 panic 都会让进程带着非 0 退出码结束，
或者卡在 `FAILED` 那一行。

**第一次跑就全过** —— 这是好消息，也是这轮唯一能说的话：说明这些面板至少在「打开」这一步
没有崩，至于画得对不对，仍然要人眼看。写进 README 的「运行」一节，`cargo run` 旁边。

### 22.8 居中显示选区：一条「做不了」其实做得了的命令

`Format ▸ Center Selection in Visible Area` 一直只在状态栏说一句「Jumped to the selection」，
缺口表里的理由是「`EditorState` 没有居中的公开接口」。再翻一遍框架：**确实没有 `center_selection`
这样的调用，但拼得出来**——

* `prepaint_caret_geometry()` 给出上一次 prepaint 的光标矩形与视口矩形；
* `set_scroll_offset(point, cx)` 可以设滚动偏移（「下次布局后生效，且会被夹到合法范围」）。

两句话就够了：光标在**内容坐标**里（滚不滚都一样），视口中线在窗口坐标里，把光标放到中线的
偏移就是「中线减去光标」。

**第一次写反了**：以为是「偏移加上光标与中线的差」，结果视图滚到了文首 —— 滚动偏移是加在内容
上的位移，向下滚是**更负**，所以是相减。第二次仍不对，因为把光标矩形当成了窗口坐标（差了两个
视口高）。探针把三个数打出来才看清：光标 3091.5、视口 110+788、偏移 −2252，而光标所在行在
可见范围的最后一行 —— 只有「内容坐标」这一种解释能同时对上这三个数。

**验证**（探针，无需截图）：200 行的文件、光标放到第 150 行，居中前 `offset=-2252`、
可见行 `112..154`（光标在最底），居中后 `offset=-2587.5`、可见行 `129..171` —— 光标行落在
42 行视口的第 20 行，正中。

**大纲那一侧没接**：选中行的处理器是 `cx.observe` 的回调，拿不到 `Window`，`defer_in` 用不了；
计时器延一帧又可能拿到上一帧的光标位置。留成「滚入可见」，理由写在缺口表里。

### 22.7 投影补全：选区、光标、不可见字符、当前行

第一版 `project_theme` 只投影了正文、背景与语法色，于是选区、光标、不可见字符、当前行与行号槽
仍来自组件库自带的浅色主题 —— 换一个深色的 `.cottheme`，文字变深了，选区还是组件那套蓝。
现在这六项都从 [`editor_style`](highlighter) 里取：那条路径本来就是「`.cottheme` 缺的键按
CotEditor 的默认值补上」，投影复用它，补默认值的地方就只有一处。

顺带删掉两处会被覆盖的 `set_editor_style`（`new_editor` 与 `set_theme`）以及没有调用者的
`apply_to_editor`。它们不报错、也不影响结果，但会让下一个读代码的人以为颜色是从那里来的 ——
这正是这一轮踩的坑。

### 22.55 文档窗口记住上次的大小

上游每个文稿窗口都设了 `windowFrameAutosaveName = "Document"`，`windowDidResize` / `windowDidMove`
里把 frame 写进 `UserDefaults`；下一次启动 `setFrameUsingName` 把整块 frame 还原。SubText 此前
**什么都不记** —— 每次启动都是平台默认尺寸，用户把窗口拉到喜欢的宽度，退出再进就没了。

**只还原尺寸，不还原位置。** 读过 macOS 后端之后放弃位置：

* `Window::window_bounds()` 返回的是**翻转坐标系**（左上原点）的整窗 frame，而
  `MacWindowState::open` 把 bounds 交给 `initWithContentRect:` 时，原点的 y 没有做高度换算；
  把保存的 bounds 原样喂回去，每次启动都会整窗下移一个标题栏的高度；
* GPUI 没有 `set_position`，`WindowOptions::window_bounds` 也只在创建时读一次；
* 把同一个原点发给每个新窗口，多窗口会叠在一起 —— 而现在 GPUI 的 `default_bounds` 已经按活动窗口
  向下偏移 25pt 级联，那正好是上游 `cascadeTopLeft` 的行为，位置交给它比交给一个会错位的数字好。

**尺寸存的是内容尺寸**（`viewport_size()`），因为 `Window::resize` 设的就是内容尺寸
（`setContentSize:`），Window 面板的两个字段量的也是它。窗口的尺寸只在「拖拽停手」之后写一次
（`WINDOW_SIZE_SETTLE` = 250 ms）：拖边框每帧都来一次 bounds 变化，上游写 `UserDefaults` 是免费的，
这里写的是 JSON 文件。代价记在缺口表：拖完立刻退出，这一次尺寸会丢。

设置项是 `Settings::document_window_size: Option<[f32; 2]>`，`#[serde(default)]` 让旧配置文件直接可用。
还原逻辑在 `resize_window_to_saved_size`：Window 面板的 *Width* / *Height* **逐维**覆盖，只有值
`> 0` 才生效（与上游 `$0 > 0 ? max($0, minSize) : nil` 同一条件），最后夹到 `document_window_min_size()`。
首次运行的启动窗口与 File ▸ New Window 走同一条路，所以两者开出来一样大。

**验证**：`cargo fmt --all`（工作树里另有几处早先的格式漂移，一并格式化了）、
`tools/check.sh` 全绿。

### 22.56 Appearance 面板按上游重排：字体、行高、外观、状态栏与不透明度

此前 Appearance 面板只有一个「字体」组，字体族与字号存在配置**顶层**的 `font_family` /
`font_size`；上游面板的其余六项 —— 等宽字体、行高、外观、状态栏底色、编辑器不透明度、
主题 —— 有的缺，有的只在 Format 菜单里有入口。

**面板顺序照 `AppearanceSettingsView.swift` 逐项排**：

1. *Standard font* / *Monospaced font*：样本用该字体族、`SAMPLE_SIZE` 13 号字画，宽 260 pt
   封顶；右侧字号步进器，下面是 `Select…` —— 打开已安装字体族列表，当前项打勾；再下面两个
   小开关 `Antialias`、`Ligatures`。
2. *Line height*：数字输入，尾部跟 `times`；1.0 是单倍距。
3. *Appearance*：System / Light / Dark 单选行。
4. *Status bar*：Tinted / Opaque 单选行。
5. *Editor opacity*：两端各一个 20 pt 的不透明度样本（最淡、最不透明），中间滑块，右侧百分号
   输入框宽 64 pt、右对齐。
6. 主题选择器。

设置项收进 `settings.rs` 的 `AppearanceOptions`，默认值逐条对 `DefaultSettings.swift`：
两种字体都开抗锯齿；标准字体连字**开**、等宽字体连字**关**；行高 **1.3**；窗口不透明度
**1.0**；状态栏默认 Tinted。此前行高默认 1.2、标准字体连字默认关，这一轮改成上游的值。
老配置由 `adopt_legacy_font` 迁移：只有当 appearance 段里没有写这个键、而顶层还留着旧的
`font_family` / `font_size` 时才搬过去 —— 否则升级后用户 16 pt 的字体会静默退回 13 pt。

**不透明度画在内容上，不画在窗口上。** 上游一个 `NSWindow.alphaValue` 就让桌面从整窗后面
透上来；GPUI 没有这个钩子（`WindowBackgroundAppearance` 只影响材质），所以：

* `AppearanceOptions::WINDOW_ALPHA_RANGE = 0.2..=1.0`，与上游
  `AppearanceSettingsView.windowAlphaRange` 同一个范围。`clamp_window_alpha` 夹范围、
  圆整到百分位；`NaN` / `inf` 回 1.0 —— 配置是手改得到的，越界值不能把窗口画成不可见。
* 根表面只画一层「纸」：`Workspace::paper()` 把主题背景乘上 alpha 作根元素底色；编辑区、
  侧栏等内部表面走 `page_fill()`，半透明时返回 clear。否则 0.5 的 alpha 叠两层会变成 0.75。
* 工具栏、状态栏、导航栏与边框保持不透明，文字也保持满不透明 —— 只有底板与正文一起变淡。
  上游把 alpha 设在窗口上，控件背景另有不透明材质；GPUI 没有逐窗材质，就按「chrome 不透明、
  纸半透明」投影。
* 改变时先给根窗口设 `set_background_appearance`，再带上 alpha 投影一次组件主题
  （`highlighter::project_theme` 里分隔线一类合成色要按变淡后的纸重算），最后遍历
  `cx.windows()` 把新的纸交给其它文档窗口 —— `AnyWindowHandle::downcast` 只认 `Root`，
  只能按 handle 逐个更新。
* 状态栏底色由 `WindowOptions::prefers_opaque_bar_background` 决定：Opaque 用
  `theme.title_bar`，Tinted 用 `page_fill`；半透明窗口下后者跟着纸一起变淡。

**验证**：`tools/check.sh` 全绿（fmt、单元测试、UI 测试、clippy）。面板截图用
`tools/peek-panel.sh`，与上游窗口并排核对行序与控件位置。

**没对齐的部分，一并记账**：

* 滑块没有刻度。上游用
  `SliderTickContentForEach(Array(stride(from: lowerBound, through: 1, by: 0.1)))` 在轨道下
  画 9 个刻度；gpui-component 的 `Slider` 没有刻度槽，硬画会压住点击区域，所以只保留轨道。
* 不透明度滑块的宽度：早先所有面板共用 12 rem（192 pt）的标签列，760 pt 面板的 536 pt
  内容宽里只剩约 190 pt 给滑块，而上游给它 260 pt。现在 Appearance 面板用自己的
  `APPEARANCE_LABEL_COLUMN = 7.5`（120 pt）—— 这一面板的标签最长不到 100 pt，缩窄后滑块
  拿满 260 pt，百分比输入框仍贴右。上游各面板本来就是各自视图、各自的 `Form`，按面板定
  标签列宽度与它的布局同构；`MODE_LABEL_COLUMN` 已是同一做法的先例。
* `Antialias` 两个开关会存、菜单项 `toggle_antialias` 也会翻转它们，但 GPUI 的文字渲染没有
  暴露抗锯齿开关 —— 开关不改变绘制结果。上游对应 `NSTextView` 的 `shouldAntialias`。
* `Appearance`（System / Light / Dark）只存不用：窗口外观仍跟随系统，`.cottheme` 的调色板
  也不随这个设置切换。上游用它决定 `NSAppearance`。

### 22.57 Mode 面板补上 Indentation 分组

上游 `ModeIndentOptionsView` 是 Mode 面板的最后一块：一个 *Use custom settings* 开关，
打开后在其下方缩进 20 pt 的分组里放 *Prefer using*（Spaces / Tabs）与
*Indent width*（1–99）。SubText 的 Mode 面板此前只有字体、替换、拼写、补全四组，文档的缩进
只能走 Edit 面板的全局默认。

数据模型是 `ModeIndent { expands_tab, width }`（与上游同名同义：`expands_tab` 为真表示把
制表符展开成空格），挂在 `ModeOptions::indent: Option<ModeIndent>`。它与 Edit 面板的
`auto_expand_tab` / `tab_width` 是**覆盖**关系，不是第二份拷贝：

* `effective_indentation()` 有覆盖用覆盖，否则回落到 Edit；`indent_unit()` 与
  `tab_width` / `uses_spaces_for_indentation` / `auto_expand_tabs` 三个旧镜像都由它派生。
* `load()` 之后补一次 `sync_indentation()`：手改配置里只写了 mode 段时，旧镜像不能停在默认值，
  否则文本操作读到的是另一组数字。
* 写入口径按「谁在生效」分开。面板里的 Spaces/Tabs、步进器，以及 Format 菜单的
  *Tab Width* / *Expand Tabs* 都走 `set_effective_indentation`——有覆盖改覆盖、没覆盖改 Edit，
  否则命令看起来「点了没反应」。Edit 面板自己走 `set_indentation`，只改全局默认，
  不动已经存在的 mode 覆盖。
* 打开开关时用 Edit 面板当时的两个值给 mode 播种（上游 `defaultExpandsTab` /
  `defaultIndentWidth`），不是从 0 开始；关掉就把 `indent` 置 `None`，Edit 的值原样回来。

开关关闭时内层分组整体禁用：单选与步进器都 `disabled(!enabled)`，标签换成
`muted_foreground`；但**显示的是开关将采纳的播种值**（上游的 getter 同样回落到默认），
所以关闭态读起来是「打开后会变成什么」，而不是一组空白。

**验证**：单元测试 `indentation_is_written_through_one_door`、
`a_mode_indent_override_wins_until_it_is_removed`、
`a_hand_written_mode_indent_section_gets_sane_defaults`；UI 测试
`mode_indentation_follows_its_custom_switch` 在真实窗口里点开关与步进器——关闭时点
`mode-indent-width-increment` 不写覆盖（证明禁用是行为上的，不只是变灰），打开后种子为
Edit 的（空格, 3）、步进到 4、关掉回到 `None` 且 `indent_unit()` 为三个空格。
`tools/check.sh` 全绿（41 条 UI 测试）。截图用 `tools/peek-panel.sh 11 Mode`，
与上游面板并排核对缩进、标签列与禁用态颜色。

**没对齐的部分**：SubText 的 Mode 仍只有一个 `mode` 设置块，上游是**按语法名**各存一份
（`ModeSettingsView` 以语法名为键）。在按语法存设置的那一步落地之前，列表里的 `Code`
保持禁用并带 tooltip；届时 `mode` 会变成一张按语法名索引的表，`ModeIndent` 原样复用。

---

### 22.58 设置面板的标签列按语言定宽；Window 面板去掉自造说明

上游 `WindowSettingsView` 用 SwiftUI 的 `Form` / `Grid`，标签列宽度由**该面板最宽的标签**
决定，所以英文界面和中文界面的列宽本来就不是同一个数。SubText 早先给所有面板共用 12 rem
（192 pt）：中文标签最长只有 *自动换行缩进字符数：* 约 8.5 rem，整列多花的 40 pt 把每个控件
都往右推。现在共享的 `field()` 走 `label_column()`：

* `Language::English` → 12 rem（*When nothing else is open:* 约 11.5 rem，刚好单行）
* `Language::Chinese` → 9.5 rem（8.5 rem 的标签留一点呼吸）

`MODE_LABEL_COLUMN` / `APPEARANCE_LABEL_COLUMN` 保持各自的定值：那两个面板在两种语言下都
更窄、标签都更短，按面板定宽与上游「每个面板各自一个 `Form`」同构。

同一面板另有两条与上游不一致的地方，一并改掉：

* 窗口大小下面那句「“自动”表示窗口根据内容自动调整大小。」是 SubText 自己写的，上游没有，
  删掉。占位符 *Auto* 与 *px* 单位本身已经说明了行为，多一句话只是噪声。
* `行尾 / 其他空白字符 / 制表符 / 其他控制字符 / 空格` 五个子开关此前在
  *不可见元素* 关闭时禁用。上游没有 `.disabled`：这五个开关只决定父开关打开后显示哪些字符，
  父开关关着时照样可以先选。改成普通 `edit_switch`，`child_switch` 只留给 Edit 面板的
  *包含只有空格的行*（那一处上游确实 `.disabled(!autoTrimsTrailingWhitespace)`）。

**验证**：`cargo fmt --all`、`tools/check.sh` 全绿（41 条 UI 测试）。截图用
`tools/peek-panel.sh 7/9/10 General/Window/Edit` 分别看通用、窗口、编辑三面板：中文标签单行不折、
控件左缘统一、大小输入框与宽度/高度说明对齐。

**没对齐的部分**：上游的 tabbing 选择器首项是 *Respect System Setting*，后面用次要颜色跟
`(NSWindow.userTabbingPreference.label)` 显示系统当前偏好。读那个值要走 AppKit 的
`NSUserDefaults`（`AppleWindowTabbingMode`），SubText 没有绑定 objc2，菜单项只显示
*使用系统设定*。设置项本身存得住、也按它开标签页，缺的只是这一截括号里的说明。

---

### 22.59 设置窗口自绘 88 pt 顶栏，按所开面板量高，末行是帮助链接

上游的偏好窗口没有原生标题栏：`TitleBar` 之外那 88 点由窗口自己画——32 点的标题行
（面板名居中，`NSTabView` 上方那一行）加 56 点的九格工具栏（图标在上、名字在下，选中的
一格是浮起白胶囊、图标取强调绿）。SubText 早先让 AppKit 画标题栏，于是标题紧贴红绿灯，
工具栏与标题分属两层。现在整窗交给 `TitleBar::window_options()`，自己画这两行：

* `window.set_window_title(localization::t(self.pane.title()))` 仍然调用，但只为系统而设：
  窗口菜单、Mission Control、辅助技术读到的是当前面板名（随工具栏选择变化），屏幕上看到
  的是自绘的那一份。**这也是 `tools/peek-panel.sh` 要传面板名而不是 `Settings` 的原因**。
* `TitleBar` 给子元素让出红绿灯的宽度（macOS 80 pt，其他平台 12 pt），而这两行要相对
  **窗口**居中，所以内容列用负 margin 拉回、宽度取 `viewport_size().width`。AppKit 把红绿灯
  画在内容层之上，标题离得远，不会重叠。
* 面板本体是滚动属主，滚动条因此贴在窗口右缘；内边距放在它里面那一列，否则滚动条会被推离边缘。

**按面板量高**。上游每个面板随内容定高，窗口跟着变；这里用
`Div::on_children_prepainted` 量面板的落地高度（它必须在 `.id()` **之前**调用——`Stateful<Div>`
不透传这个钩子；且它按值取 `Fn`，与 `cx.listener` 的按引用签名不兼容，所以先
`cx.entity().downgrade()` 再在钩子里 `update`）。量到高度后 `window.defer` 里
`window.resize` 到 `面板高 + 88`，下限 480，上限是主屏可见高度（超出就滚动）。缓存
`fit: Option<(SettingsPane, f32)>` 带 0.5 pt 容差，避免「resize → 重新布局 → 再 resize」的抖动。
窗口不可缩放，尺寸全部由这一步决定。

**UI 测试的视口**：测试 harness 里 `window.resize` 只改 `window.bounds()`，不改
`window.viewport_size()`，而 `ElementSnapshot::visible` 是拿裁剪后的 bounds 与视口求交得出的。
所以测某个面板下半部分的控件时，窗口要以足够高的尺寸**创建**（Mode 面板 613 pt → 用 760×760 开），
不能先开小再 resize。这是 harness 的语义，不是布局回归。

**帮助链接**。上游每个面板末尾是 `HelpLink(anchor:)`：24 点实心次要色圆碟 + 粗体问号。
`render_help_link()` 用 `Button::secondary().compact().w/min_w/h(24.)` 画出同一颗碟
（`.compact()` 自带 `min_w_6()`，单靠 `.w()` 缩不小），带无障碍标签 `Open help` 与
提示 `Open help.`，点击打开 `DOCS_URL`。Snippets 面板自己出这一行——它的表格是定高的，
链接属于「表格 + 编辑器」那一列而不是面板尾部——其余面板由 `help_link_row()` 收尾。

**验证**：`tools/check.sh` 全绿（41 条 UI 测试，其中 Mode 那条在 760×760 的窗口里点
Indentation 的宽度步进器，证明禁用态不只是变灰）。截图
`tools/peek-panel.sh 11 Mode /tmp/mode.png`：标题行与工具栏两行都在、标题是面板名、
窗口高度随面板变、九格工具栏居中、右下角有一颗问号碟。

---

### 22.60 General 与 Integration 面板按上游重排，并把「没做的」写进界面

两个面板原来是把上游的分组拆成一串 `field()` 行，控件之间没有上游那种「复选框 + 缩进说明」
的从属关系。现在照 `GeneralSettingsView.swift` / `IntegrationSettingsView.swift` 的
`Grid(alignment: .leadingFirstTextBaseline, verticalSpacing: 18)` 重排：

* **General**：界面语言（SubText 自己的一行，上游按系统语言走，没有这一行）、*On startup*
  （复选框 + 缩进 20 pt 的 *When nothing else is open:* 单选组）、*Document save*、
  *When document is changed by another application:*（标签跨两列，下一行第一格留空，
  单选组因此与上面的控件左缘对齐——那格用 `div().w(rems(label_column()))` 顶替上游的
  1×1 `Color.clear`）、*Settings import & export*、*Dialog warnings*、一条分隔线、
  *Software update*，末尾是帮助链接。
* **Integration**：*Command-line tool* 的 *Learn More…* 打开 `dispatch::DOCS_URL`
  （上游给 `NSHelpManager` 的 `about_cot` 锚点，SubText 没有帮助书，面板自己的问号也去同一页），
  按钮保持可点而不是永久置灰；*Remote editing* 的 *Port:* 标签与步进器在复选框关闭时一起变次要色。

**文案以事实为准，这不是可选项。** 两处说明都重写了：

* 自动保存的说明原本写「文档会自动保存，早期版本可从『文件 ▸ 复原到』访问」——SubText
  没有自动保存，也没有版本历史，`revert` 只是从磁盘重读。改成「尚未实现。SubText 只在你保存
  时写入文件，也没有可复原的早期版本。」。复选框本身仍可点、仍存进 `Settings`（与抗锯齿开关
  相同的处理，见缺口表）。
* 命令行说明去掉了反引号，并写明「还没有安装程序把 subtext 放进 PATH」——可执行文件确实会打开
  传给它的路径，但不能让读者以为装完就在 `PATH` 里。

**禁用态的值也要变灰。** `stepper_when` 的 −/+ 在禁用时本来就是灰的，值却是黑的，夹在两个灰
按钮中间读起来像一个还活着的控件。值格改为跟着 `enabled` 取 `muted_foreground`；宽度同时从
4 rem 收到 2.5 rem（三位数是这些步进器的上限），Window 面板那几行因此不再顶到窗口右缘。

**工具栏提示的名字与菜单一致**：侧栏/检查器的悬停提示改成 *Show Sidebar* / *Hide Sidebar* /
*Show Inspector* / *Hide Inspector*，与 AppKit 系统工具栏项、菜单标题、`menu.json` 的键同名；
原来小写的四个字符串在中文表里没有条目，显示为英文。

**验证**：`tools/check.sh` 全绿（41 条 UI 测试）。截图
`tools/peek-panel.sh 7 General /tmp/pane-general.png`、
`tools/peek-panel.sh 15 Integration /tmp/pane-integration.png`：标签列左缘统一、单选组与上面
控件对齐、说明文字在控制列里换行、端口步进器三个部件同为次要色、问号碟在右下角。

---

### 22.61 工具栏的检查器跟踪分隔条：槽位与墨迹都不随面板状态变

`NSToolbarItem.Identifier.inspectorTrackingSeparator` 是 AppKit 的一等项：它在
`toolbarDefaultItemIdentifiers` 里，位于最后一个内容项与检查器开关之间，**不可移除、不出现在自定义
面板里、AX 也读不到**。SubText 没有这个标识符，只能从活窗口反推：从 `toggleInspector` 的位置向前
走过连续的 `Space` / `FlexibleSpace`，得出的空位就是它的 4 pt 槽。

**墨迹是无条件的。** 早先的实现只在检查器打开时画这条框，理由是「关掉的检查器没有要跟踪的东西」。
量过默认工具栏的新窗口后这条理由不成立：检查器关闭时，槽位与 8 × 72 像素的框都在。AppKit 给的是
项自己的 4 × 36 pt 方框加 1 pt 描边，圈内不填充 — 不是自定义面板预览条里那种发丝线；窗口画的是
tracking 项，面板画的是 item 本身，两边本来就是两张图。

**颜色是标定出来的，不是算出来的。** 参考窗口的描边均匀落在 RGB 201（背景 255），四条边与四角
都一样。GPUI 的 border 合成比 alpha 名义值深一档：0.19 渲染 210，0.23 渲染 200，最终
`TOOLBAR_TRACKING_STROKE = 0.226` 落在 201。几何也逐像素核过：两边都是 2 px 竖边、4 px 空腔、
72 px 高，差的只是窗口里 y 的位置。

参考机上另有一个早于该标识符的旧窗口，它的保存工具栏里没有这一项，于是既没有槽也没有框 —
那是旧配置的例外，不是默认行为的证据。

**验证**：`/tmp/toolbar-match.sh` 用临时 HOME 起一个默认项集合的窗口、按窗口 id 截图，
`pxval` 读像素；`tools/check.sh` 全绿（41 条 UI 测试）。

---

### 22.62 注释命令跟着选区变灰，*Toggle Comment* 还跟着变标题

`EditorTextView.validateUserInterfaceItem` 对四条注释命令做两件事，SubText 原来只做了第一件：

* **能否执行**：缓冲区可编辑、语法有对应分隔符、选区里有可去掉的注释（*Uncomment* 用上游
  `canUncomment(partly: true)`，部分注释也算）。
* **标题**：*Toggle Comment* 既能加分隔符也能去掉，所以上游每次打开菜单都把它改成
  `canUncomment(partly: false) ? "Uncomment" : "Comment Out"` —— 故事板里那个静态标题
  "Toggle Comment" 用户根本看不到。标题**不看** `isEditable`：只读文档里这条命令是灰的，
  标题照样变。

GPUI 的菜单是一棵装一次就不变的树，所以两个条件都由生成器烘进条目：`GATED_ACTIONS` 写
`.disabled(...)`，新增的 `TITLE_EXPRESSIONS` 把标题写成 Rust 表达式
`if state.can_uncomment_whole { "Uncomment" } else { "Comment Out" }`。`MenuItem::action`
收 `impl Into<SharedString>`，表达式和字面量走同一条路，安装时的 `localize_menus` 照样翻译；
`zh-Hans.tsv` 补上 `Comment Out → 注释`（`Uncomment` 原来就有）。

`MenuGates` 因此从七个字段变成八个：`can_uncomment` 仍是 *Uncomment* 的启用条件（partly），
`can_uncomment_whole` 只用来挑标题（whole），故意不与 `editable` 相与。`for_editor` 对同一批
行问两次 `textops::can_uncomment` —— 一次 partly、一次 whole —— 不是扫两遍文档。
`Workspace::sync_menu_gates` 比较整个 `MenuGates`，新字段翻转时菜单栏重建，标题随之更新。

**路径按动作认，不按标题认。** 标题会变，命令的身份不变：`Command.path` 由活菜单的标题拼出，
变成 "Text > Comment > Uncomment" 之后就查不到 ⌘/ 了。`menus::shortcut` 在按路径查不到时改按
动作名回查 `menu::COMMANDS` 的静态路径；`menu_contract` 的置灰表按 `::ActionName` 匹配
（不能按标题 —— *Uncomment* 既是标题也是隔壁动作名），Quick Actions 的快捷键测试同样按动作
匹配。菜单栏本身显示的是动态标题。

**验证**：`tools/check.sh` 全绿。新增
`menu_contract::the_comment_item_is_titled_by_the_selection`：同一棵建出来的树，
`can_uncomment_whole` 为真时条目叫 *Uncomment*、为假时叫 *Comment Out*；`menus` 的注释门测试
补了 partly / whole 两种选区与只读文档的用例。计数：core 428、app lib 299、syntax 53、
theme 7、UI 41。

---

### 22.63 长下拉菜单要能滚：语法框不再被屏幕底边截断

**症状**：右上角语法框点开后只画到屏幕底，后面的语法既没有滚动条，滚轮也不动。安装的语法有
70 种，菜单按 26 pt 一行大约 1800 pt，比任何窗口都高。

**原因**：gpui-kit 的 `PopupMenu` 默认既不裁剪也不滚动；`.max_h()` 只是记下一个高度，读它的
是 `scrollable` 分支 —— 只有 `.scrollable(true)` 才会同时加上 `max_h`、`overflow_y_scroll`
与竖向滚动条（`gpui-component-0.8.1/src/menu/popup_menu.rs:1511/1526`）。AppKit 的 `NSMenu`
在超出屏幕时自己会滚，所以这不是上游行为，是漏接了一个开关。

**改法**：条目不设上限、会随用户环境增长的下拉菜单，一律以 `.scrollable(true)` 收尾：

* 工具栏语法框（70 种语法）、状态栏编码列表（系统全部编码 + 最近使用）；
* Appearance 面板的字体族（系统全部字族）；
* 片段面板的两处语法选择（语法作用域）。

片段面板之外，编码表的加编码菜单、`popup_pick_list`（Format 面板的语法/编码选择）、大纲菜单
本来就已经是这么写的，这次只是把剩下的补齐。

**验证**：新增 UI 测试
`the_syntax_menu_scrolls_to_the_syntaxes_past_the_fold`：打开真实工具栏的语法弹层，数出菜单里
的动作项（> 60），再在弹层上滚轮，断言第一行的 y 坐标真的上移 —— 只有真正的滚动容器才会这样。
**注入验证过**：临时去掉 `.scrollable(true)` 后测试在「first row stayed at 11.5px」处变红，加回
即绿。`tools/check.sh` 全绿；计数：core 428、app lib 299、syntax 53、theme 7、UI 42。

---

### 22.64 语法高亮复核：LaTeX 一个颜色都没有，Shell Script 只剩注释

**复核方式**：把 70 个 `.cotsyntax` 按 `Regex/Highlights.json` 分成两群（47 个有、23 个没有），
对每个有 `queries/<Name>/highlights.scm` 的语法跑真实文本，打印 `Highlighter` 的每个 span。
查出三处：

1. **LaTeX 零着色。** 查询里 148 个 capture 写清了命令、环境、数学与注释，但
   `ts_outline::language` 没有 `LaTeX` 分支：`highlights()` 在 `language()` 返回 `None` 时
   直接 `Ok(空)`，于是连 `%` 注释都是正文色。crates.io 的 `tree-sitter-latex` 0.1.0 装不上
   （§22.54），但 `codebook-tree-sitter-latex` 0.6.1 可以：它只依赖 `tree-sitter-language`，
   与 0.26 的 ABI 兼容，`highlights.scm` 与 `outline.scm` 都能解析。
2. **Shell Script 只有注释与字符串。** 上游 `TreeSitterSyntax.init?(name:)` 把
   `"Shell Script"` 映射到 `.bash`，查询目录因此读 `queries/Bash/`；SubText 既没有这个别名，
   也没有 `queries/Shell Script/`，`queries/Bash/` 于是一直是死数据。现在别名只在
   `ts_outline::grammar_name()` 定义一次，`Syntax::query_file`、`language()` 与 `extract()`
   共用它。
3. **两扇查询门禁都在空转。** 没有语法时 `highlights()` / `extract()` 返回 `Ok(空)`，而
   `every_bundled_*_query_parses` 只断言 `Ok` —— LaTeX 的查询就是这样「通过」了 22 个版本。
   门禁现在先断言 `language(name).is_some()`，缺语法的查询会被点名。

**LaTeX 大纲一并换回查询。** 语法接上后，§22.54 的线性扫描（`outline.rs::latex_entries`，
212 行）没有存在理由，删掉。`LaTeXOutlineFormatter` 的两条规则移进 `ts_outline`：标题取命令
节点的 `text` 字段（`\caption` 取 `long`），剥掉外层花括号后折叠空白；原有 5 条大纲测试
原样通过，其中 `\section[Short]{Long title}`、`\%` 转义与 `subfigure` 排除都由查询本身负责。

**顺带确认**：文档把 SQL 与 Kotlin 列为「查询跑不起来」的例外已经过期 —— 当前钉住的语法版本
两者都能解析并产出颜色（`SELECT` / `FROM` / `WHERE` 是关键字，`fun` / `val` 是关键字），
门禁里的 `NOT_YET` 也早就是空数组。

**仍缺的**：内嵌语言（injections）没有跟随。上游对 HTML 里的 `<script>` / `<style>`、PHP 里的
HTML、Makefile 的 recipe 与 Rust 宏的 token tree 会再跑一次内层语法；SubText 只跑外层查询，
这些区域按外层颜色画。记进缺口表。

**验证**：`tools/check.sh` 全绿（含 47 条 UI 测试）；新增 3 条测试（LaTeX 高亮、Shell Script
借用 Bash 查询、Shell Script 大纲），两扇门禁补上语法存在性断言，删除 212 行线性扫描。

---

### 22.65 检查更新从来没有成功过：桌面端拿到的是 NullHttpClient

**现象**：*SubText ▸ Check for Updates…* 弹窗「无法检查更新。」，正文只有
`error fetching latest release`。

**根因**：不是网络。`gpui_kit::application()` 只在 Web 上装 HTTP 客户端；桌面路径走
`Application::with_platform(...)`，`gpui-pre` 给它的是 `NullHttpClient`，`send` 恒返回
`No HttpClient available`。`latest_github_release` 把这个错误包成
`error fetching latest release`，而 `workspace::finish_update_check` 用 `error.to_string()`
只印最外层，于是无论网络多好都失败，且看不到原因。模块注释里「reached through the
application's own HTTP client」这句在当时就是错的。

**修复**：

1. `http::install(cx)` 在 `env_logger` 之后、第一扇窗口之前安装
   `reqwest_client::ReqwestClient`（GPUI Kit 自己的示例用的就是这个客户端，
   `gpui-pre-reqwest-client = "=0.3.10"`，与 gpui-kit 0.8.1 钉的 gpui-pre 同版）。
   User-Agent 是 `SubText/<版本>`，GitHub API 要求它。
2. API 的匿名配额是**按地址**每小时 60 次，共享出口可能早已用完（本机实测
   `x-ratelimit-remaining: 0`）。两个通道都失败时改问公开的
   `releases.atom`（静态页面，无配额），读每个 `<entry>` 的第一个 `<link>` 与
   `/releases/tag/` 后缀；稳定通道跳过带 `-` 的 tag，beta 通道取较新者。feed 不列
   assets，所以下载目标是发布页——与「release 没有匹配 asset」时同一条回退。API 与
   feed 都失败才报错。
3. 弹窗正文不再印传输层原文：403 / rate limit →「GitHub 暂时限制了发布检查的访问」，
   其余 →「无法连接 GitHub」。两句都进了 `zh-Hans.tsv`。

**验证**：`tools/check.sh` 全绿；新增 4 条测试（feed 解析、通道选择、403 回退、失败文案），
并用真实客户端对真实 GitHub 跑过两条路径（API 200 与强制 403 → feed）都为
`up to date`（0.5.0 即最新）。临时探针已删除。

---

### 22.66 三平台打包与发布：补上 .dmg、.deb/.rpm/AppImage 与统一的 Release workflow

**之前的状态**：macOS 只出 `.app` 与 `.zip`；Linux 只出一个 tar.gz；Windows 的打包步骤写在
workflow 的 YAML 里，和 macOS 的脚本各说各话；没有 `.dmg`、`.deb`、`.rpm`、`.AppImage`，
没有 SHA256SUMS，没有统一的发布流程，版本号也只能手改。

**改动**：

1. `tools/package-macos.sh` 增加 `--target`（`aarch64-apple-darwin` / `x86_64-apple-darwin`），
   用 `hdiutil` 出 UDZO `.dmg`（内含 `/Applications` 符号链接），保留 `ditto` 出的 `.zip`。
   `APPLE_SIGNING_IDENTITY` 存在时做 hardened-runtime 签名；再加上 `APPLE_ID` /
   `APPLE_TEAM_ID` / `APPLE_APP_PASSWORD` 时用 `notarytool` 公证并 `stapler` 装订，票据
   装订后重建两个归档。没有身份时仍做 ad-hoc 签名，并在输出里说明 Gatekeeper 会拦。
2. `tools/package-linux.sh` 重写：一个安装树（`/usr/bin/subtext` +
   `/usr/share/subtext/resources` + `.desktop` + hicolor 256px 图标 + 文档）同时喂给
   `dpkg-deb`、`rpmbuild` 和 appimagetool；`--strict` 让 CI 在缺工具时失败，普通开发机
   缺 `rpmbuild` 就只出能出的那几种。`Resources::discover` 增加
   `<exe>/../share/subtext/resources`，让系统安装与 AppImage 找到同一份数据。
3. `tools/package-windows.ps1`：`target/release/subtext.exe` + 旁边的 `resources/` + 文档
   打成 `SubText-<版本>-windows-x86_64.zip`。不做安装程序，避免引入 MSI 工具链和注册表写入。
4. `.github/workflows/release.yml`：tag push 或手动触发。手动不给 tag 时用
   `tools/bump-version.sh` 只递增补丁号、提交并打 tag；给 tag 时校验它与 `Cargo.toml`
   一致。macOS 两个架构、Windows、Linux 各自 build/test/package，`publish` 汇总后写
   `SHA256SUMS`、`gh release create --generate-notes` 并上传。旧的
   `release-other-platforms.yml` 被它取代，已删除。
5. `THIRD-PARTY-NOTICES.md` 由 `tools/generate-notices.py` 从 `cargo metadata` 生成，
   三个平台的包都会带上它。

**验证**：macOS 产物在本机构建并检查了 plist、arch 与包内资源；另外用隔离的 `HOME`
从 `dist/SubText.app` 启动、打开一份中文 Markdown，确认了资源加载（语法识别为 Markdown）、
UTF-8 状态栏与中文渲染。`tools/package-linux.sh` 在 Ubuntu 22.04 容器里用同一套安装树
产出过 `.deb`、`.rpm`、`.AppImage` 与 tar.gz，检查了 control/spec、文件清单与 AppRun
结构（用占位二进制，不能证明真实二进制可运行）。Linux/Windows 的正式构建与安装只能由
workflow 的 runner 完成，本机没有对应的系统与工具链。**因此本文不声称
Linux/Windows 已实际运行**，workflow 里先跑 `cargo test --workspace` 再打包，能证明的
只是编译与测试通过。

### 22.67 列选择改走视觉行：一个「做不了」原来是上游没公开

**之前的状态**：缺口表里写着「列选择按逻辑行而不是视觉行」，理由是「GPUI 只公开
`visible_row_range`，没有『偏移 → 显示行』的查询」。这句话的前半段是真的，后半段是
结论下早了——查询一直都在 `DisplayMap` 里，只是两个方法是 `pub(crate)`。

**改动**：

1. 上游 PR **longbridge/gpui-kit#4268** 把 `DisplayMap::offset_to_display_row` 与
   `display_row_column_to_offset` 公开（只改可见性 + 文档，+16/−3）。
2. `workspace.rs` 的 `VisualRows` 从「一份预先算好的 span 列表」改成 `enum`：
   `Painted(&DisplayMap)` 按需问行，`Spans(Vec<Range<usize>>)` 给首帧前的退化路径与
   测试用。`row_of` / `span` / `len` 都带 `&self, text`，只有被问到的那一行才去查
   display map，长文档按一次键不会遍历全文。
3. `ColumnWalk` 的 `top` / `bottom` 语义从 1-based 逻辑行号改成 0-based 视觉行号；
   `column_target` 拿 `rows.span(text, target)` 取代 `offset_of_line`，并把行尾的
   `\n` 截掉——折叠的一段只画首行，列运算不能落进被藏起来的行里。

**验证**：7 个 lib 测试（软换行三段逐行走、折叠算一行、宽字符按显示列、Tab 停靠点、
短行夹到行尾、退化到逻辑行、光标越界停末行）与 1 个 UI 测试
（`select_column_steps_through_the_rows_of_a_wrapped_line`：开软换行后连按两次，三个
光标落在同一逻辑行上——旧的按行实现在这里根本找不到第二行）。`tools/check.sh` 全绿。

---

### 22.68 命令行工具的状态是查出来的，不是写死的

上游 Integration 面板那行 *Command-line tool* 有两部分：一个永远可点的 *Learn More…*，
和一个只在 `status.installed` 时才出现的 *installed at <path>* 标签。SubText 原来只有
前半部分，后半部分是一句写死的「还没有安装程序把 subtext 放进 PATH」。这句话在当时是真的，
但它把「没有安装程序」和「现在装没装」混成了一句——用户自己把可执行文件链进
`/usr/local/bin` 之后，面板仍然这么说。

**检测**：新增 `crates/subtext-app/src/command_line_tool.rs`，把上游
`CommandLineToolManager` 的四种状态搬过来（`NotInstalled` / `ValidTarget` /
`DifferentTarget` / `InvalidTarget`），判定顺序照抄：先看链接在不在，在就看它解析后
指向哪——解析不了是 `InvalidTarget`，解析到当前可执行文件（或应用包内的启动器）是
`ValidTarget`，指向别处是 `DifferentTarget`。

比上游多一步：**找不到 `/usr/local/bin/subtext` 时再扫一遍 `PATH`**。上游只查那一个
位置，因为 macOS 上那是唯一由安装器写入的地方；SubText 要同时面向 Windows 和 Linux，
那里没有 `/usr/local/bin` 的约定，Homebrew 之外的用户更可能把二进制放在别处。`PATH` 里
找到且解析到自身同样算 `ValidTarget`。空条目跳过（空串在 `PATH` 里表示当前目录，
`is_file()` 在空路径上会误判）。

**面板**：`render_integration` 每帧重新探测，不做缓存——链接可能在设置窗口开着的时候
被别的程序增删，缓存会让面板说出上一秒的事实。图标按状态取
`CircleCheck` / `TriangleAlert` / `CircleX`，颜色取 `success` / `warning` / `danger`，
与上游 `StatusImage` 的 available / partiallyAvailable / unavailable 一一对应；后两种状态
的说明句（“doesn't target the running SubText”、“may target an invalid path”）挂在图标的
tooltip 上，和上游把 `message` 交给 `.help()` 一样。

**文案跟着事实改**。原来那句「还没有安装程序」只在未安装时出现，并且改成告诉读者怎么装：
链进 `/usr/local/bin`，或把所在目录加进 `PATH`。已安装时的说明改成只讲能做什么——
「在终端运行 subtext 文件即可打开文件，一次传入多个路径可一并打开」。上游文案里
`-n` / `-w` / `-r` / `-g` / `-l` / `-c` / `--goto` 一个都没提，因为 SubText 的命令行
（`lib.rs` 里只过滤非 `-` 开头的参数）还不认这些开关；写进界面就等于承诺。

**验证**：`command_line_tool` 6 个单测（哪儿都没有 / 链到自身 / 链到别处 / 悬空链接 /
在 `PATH` 上 / 空 `PATH` 条目跳过），1 个 UI 测试
（`integration_pane_reports_the_command_line_tool_state`：以真实探测结果为期望值，断言
状态行的有无跟着它走，本机没有 `/usr/local/bin/subtext`，所以跑的是未安装分支）。
`tools/check.sh` 全绿。

**一个只有测试才会遇到的坑**：那个状态图标外面是个裸 `div`，而 gpui 的测试注册表
只在元素 prepaint 时登记——`div` 不声明 `.test_support()` 就不进窗口的元素树。本机
没装启动器时那行根本不画，测试照样过；直到 Windows CI 上 `target/debug/subtext.exe`
真的在 `PATH` 里、行画出来了，`try_find` 才返回 `None` 而期望是 `true`。加上
`.test_support()` 后两个分支都能观察：本地把 `target/debug` 放进 `PATH` 跑一次
（已安装分支）与不放入跑一次（未安装分支）都通过。

### 22.69 命令行认全了 cot 的开关，只读变成了每篇文档的事

上游的 `cot` 是一个 Python 脚本（`CotEditor/Resources/cot`），它做的事分两步：
先用 AppleScript 让应用 `open` 每个文件 / `make new document` 塞入 stdin 的文本，
再 `launch`，然后按 `document_count` 对**这一批**文档设置 `editable`、`coloring style`，
最后 `jump`。SubText 原来只把不以 `-` 开头的参数当路径，其余一概不认。

**解析**：新增 `crates/subtext-app/src/command_line.rs`，把脚本的选项表搬成
`Launch` 结构（`files` / `stdin` / `new_document` / `wait` / `background` /
`readonly` / `syntax` / `goto` / `version` / `help`）。`-h` 打印的 `USAGE`
就是选项表的唯一出处——选项名、是否取值、说明都在那张表里，解析器读它而不是
在 match 里再抄一遍，所以不会出现「帮助里写了、解析器不认」。`--goto` 与
`-l`/`-c` 互斥、`--goto` 与位置参数互斥，两条都按脚本的 `parser.error` 拒绝。
`--goto` 的 `FILE[:LINE[:COLUMN]]` 从右往左 `rsplit_once(':')`，所以
`a:b:c.txt` 这种带冒号的文件名不会被误切。

**stdin**：脚本的规则是「`-` 表示标准输入；没给文件且 stdin 不是终端时读管道」。
`read_standard_input(launch, is_terminal, read)` 把这个判断抽成纯函数（`is_terminal`
和读取器都由调用方注入），因此三种情形都有单测：`-` 读管道、空参数 + 管道读、
空参数 + 终端不读。`main.rs` 用 `std::io::IsTerminal` 与
`std::io::read_to_string(stdin())` 提供这两样。

**顺序**：`Workspace::apply_launch` 在构造函数之后、首帧之前跑一次，作用范围是
「这次启动拥有的文档数」（脚本里的 `document_count`）——stdin 的文档与 `-n` 的
空白文档先建，再统一 `readonly`、`syntax`、`goto`。跳转复用
`subtext_core::textops::fuzzy_location`（与 Swift 的 `fuzzyLocation(line:column:)`
同语义：行 0 当 1、负行从末尾数、列 0 是行首、负列从行尾数），失败时把
`The line number N is out of the range.` 放进状态栏而不是静默不动。

**`-w`**：`WindowOptions::focus` 取 `!background`，`wait` 则在
`cx.on_window_closed` 里比对窗口 id 后 `cx.quit()`——`subtext -w notes.txt`
因此能像 `$EDITOR` 一样被调用方等待。

**每文档只读**：上游的 `Document.isEditable` 是**每篇文档**的属性，
`self.isEditable = !openOptions.isReadOnly`；SubText 原来是全局
`settings.editor.editable`，翻转一篇文档等于翻转所有窗口的所有文档。
现在 `OpenDocument` 带 `editable: bool`，`EditorOptions.editable` 与
`EditOptions.editable`（后者从未被读过）一起删掉。8 个读取点全部改读当前文档：
`new_editor` 的 `set_readonly`、`sync_menu_gates`、`apply_settings`、
`toolbar_item_enabled` 的 Comment 与 Indent、Editable 工具栏按钮、
状态栏徽标与行尾选择器。`apply_settings` 不再把每篇文档重置回设置值——
设置里已经没有这个开关，用户显式翻转的结果必须活过下一次改字号。

**一个真 bug**：只读状态的真正写入点在**元素**上，不在 state 上。
`gpui-component` 的 `Input` 每次 render 都会
`state.set_readonly(self.readonly, cx)`，而 `Editor` 元素的 `readonly`
默认 `false`——所以只改 state 的 `set_readonly` 会在下一帧被冲掉，
表现为「点了 Prevent Editing，一帧后又变成可编辑」。修法是在
`Editor::new(&editor)` 上链 `.readonly(!document.editable)`，
让元素每帧自己声明。这条也是 `prevent_editing_applies_to_one_document_at_a_time`
先失败、加 `.readonly` 后通过的原因。

**菜单标题**：上游在 `validateUserInterfaceItem` 里按 `isEditable` 把菜单项
在 *Prevent Editing* / *Allow Editing* 之间改标题。SubText 的菜单是 set-once 的树，
标题和禁用状态一样被烘焙进生成代码，所以 `MenuGates` 新增 `editable` 字段，
`tools/generate_menu.py` 的 `TITLE_EXPRESSIONS` 加一条
`if state.editable { "Prevent Editing" } else { "Allow Editing" }`，
重跑生成器即可；`MenuGates` 因此去掉 `Default` 派生、改手写
（`editable: true` 其余 `false`），避免「默认不可编辑」这种错误默认值。

**工具栏方向**：上游 `StatableToolbarItem` 的 `state` 在可编辑时是 `.off`，
`stateImages[.on] = "pencil"`、`[.off] = "pencil.slash"`——即
「按下 = 已锁定」。SubText 原来传 `on = editable`，正好反了；现在传
`on = !editable`，tooltip 仍按可编辑与否选文案。

**验证**：`command_line` 12 个单测（选项全解析、`--goto` 缺省补齐、`--goto`
与 `-l`/`-c` 冲突、带冒号文件名、`-` 是 stdin、值可以是负数、坏值被拒、
`-v`/`-h` 被识别、stdin 三种情形、非 UTF-8 管道被拒、`USAGE` 覆盖每个选项）；
`textops::fuzzy_location` 的向量照抄上游 Swift 测试夹具；5 个 UI 测试
（`prevent_editing_applies_to_one_document_at_a_time`、
`a_launch_applies_its_read_only_syntax_and_jump`、
`a_launch_applies_its_options_to_every_file_it_opened`、
`a_launch_skips_a_folder_it_cannot_open`、
`a_launch_opens_piped_text_and_one_blank_document`），
另有 `menu_contract` 的 `the_editable_item_is_titled_by_the_document`。
`tools/check.sh` 全绿（88 个 UI 测试）。

### 22.70 命令行跟着上游 7.2.0 收紧了三处

上游 7.2.0（`.refs/CotEditor` 的 `c57f1c3`）把 `cot` 改了几处细节，这里逐个跟上。

**`--goto` 从右吃数字，而不是两次 `rsplit`。** 上游 `b7d1af4` 的写法是
`parts = value.split(":")` 然后 `while len(parts) > 1 and len(numbers) < 2 and
re.fullmatch(r"-?[0-9]+", parts[-1])` 逐个 `pop`，最后 `path = ":".join(parts)`。
旧实现用两次 `rsplit_once(':') + parse::<i64>()`，在 `x:1:2:3` 这类输入上把
`x:1` 当路径、把 `2` 当行号——数字吃了三个而不是两个。新的
`parse_goto`（`crates/subtext-app/src/command_line.rs`）照抄上游的形状：
`is_integer` 只认 `-?d+`（`+3` 是文件名，因为 Python 的 `re` 也只认负号），
最多吃两个，剩下的 `join(":")` 就是路径。

**非 UTF-8 的管道被拒，而不是变成空文档。** 上游 `8e10e22` 用
`sys.stdin.buffer.read().decode('utf-8')`，`UnicodeDecodeError` 时打
`Error: Standard input must be UTF-8 text.` 并 `exit(1)`。这里把
`read_standard_input` 的读取闭包改成返回 `std::io::Result<String>`，
`main` 在 `InvalidData` 时打同一句（`subtext: Standard input must be UTF-8
text.`）并退出 1；其它 IO 失败说 `could not read standard input`，不冒充编码
错误。

**文档选项跳过目录，而且只作用于这次启动打开的文档。** 上游 `91a4011` 的
`folder_indexes` / `document_indexes` 让 `--readonly`、`--syntax` 与跳转都绕开
文件夹。SubText 里目录本来就不会变成文档（`Document::open` 失败只报状态），
但 `apply_launch` 原先用 `documents.len()` 当 `document_count`，会把会话恢复
出来的旧文档也算进来。现在先收集「这次启动带来的、带路径的文档下标」
`owned`（没有文件名时为空，`stdin`/`-n` 再把新建的那篇 push 进去），
`--readonly` 与 `--syntax` 逐个作用其上；`--goto` 在 `owned` 为空且确实点名了
文件时不动（对应上游 `document_indexes or not args.files`）。`--syntax` 也
从「只改当前文档」改成循环，与脚本的 `for index in document_indexes` 一致；
为此 `set_syntax` 拆出按索引的 `set_syntax_of`。

**字号上限提到 6。** 上游 `1e72c13` 把 `scrollView.maxMagnification` 设成 6；
`NSTextView.scale` 的 setter 会 `clamped(to: minMagnification...maxMagnification)`，
所以 `Bigger Font` 与捏合都停在那里。SubText 的 `scale_font` 原来硬编码
`clamp(0.25, 4.0)`，现在用具名常量 `MIN_FONT_SCALE` / `MAX_FONT_SCALE`
（`crates/subtext-app/src/workspace.rs` 顶部）并改成 6.0。

---

### 22.71 替换成空也算一次结果

上游 7.2.0 的 `0365d59`「Fix replacement result in Find panel」只动了一个
视图：`FindPanelFieldAccessoryView` 原来整块包在 `if !self.text.isEmpty`
里，于是**替换文本为空时连结果都不画**——可删掉文字恰恰是把文本替换成空，
是最常见的替换之一。修法是把 `if` 挪进去，只罩住 Clear 按钮，结果文本留在
外面。

SubText 的 `crates/subtext-app/src/find_panel.rs` 有同样的错位：
`replace_message` 在 `replacement_value.is_empty()` 时直接给 `None`，
而 `render_field` 只在有消息时才画 `Input::suffix`（消息 + Clear 按钮）。
于是「把 alpha 全部删掉」之后，字段上什么都不显示。现在：

* 空字段的结果照常算出来并显示，只有 Clear 按钮跟着文本走
  （`has_text` 决定它出不出现）；
* 消息文本加了按字段区分的 id（`find-query-result` / `find-replacement-result`）
  与 `.test_support()`，否则两个字段各带一条消息时测试树里没有可断言的
  东西——这又是 §22.68 那个「裸 div 不进测试树」的坑；
* `replace_and_find_next` 原来把**反转义后**的替换文本记进
  `find.replace_result`，而面板拿它和字段里的原文比较，正则模式下两者不
  相等，消息就永远不出现。现在与 `replace_all` 一样记用户敲的原文；
* 同一函数原来先记结果、再 `refresh_matches`，而后者会把
  `replace_result` 清空（它属于旧查询）。顺序改成先刷新再记结果，
  否则单次替换的消息一闪即灭。

验证：新增 UI 测试 `an_empty_replacement_still_reports_its_count`——两个
`alpha` 全删掉后断言 `find-replacement-result` 的 label 是 `tf("{} replaced")`
且 `find-clear` 不在。连带跑过 `enter_in_the_replacement_field_replaces_and_finds_next`、
`replace_all_rewrites_every_match` 等 7 个查找/替换测试。

### 22.72 缩进宽度终于到了编辑器手里

`tab_width` 与 `auto_expand_tab` 从 0.1 起就在 Settings 里，UI 也一直在改它们，
但它们只到过 SubText 自己的代码：`active_indentation()` 算出的宽度被用来画装订线
（§22.62）、算列选择（§22.67）、拼 `indent_unit` 给 Snippet 与自动缩进用，**却没有
一处分给 gpui-base**。于是编辑器自己的 Tab 键、缩进参考线、软换行续行、以及
`display_map` 的制表符宽度全按 `TabSize::default()` 的 2 列算——设置里的 4 是假的。

上游 CotEditor 没有这个问题：`NSTextView.defaultParagraphStyle` 带 `tabStops`，
`applyIndentOptions` 每次模式变化都重设。SubText 缺的是把同一件事说出来。

**接线**：

* `Workspace::tab_size((uses_spaces, width)) -> gpui_base::input::TabSize` 是唯一的
  转换点（`hard_tabs = !uses_spaces`，宽度夹在 1..=99，与 `indent_unit` 同范围）；
* `new_editor` 多收一个 `indent` 参数，`push_document` 用新加的
  `indentation_for(syntax, indent_override)` 算它——文档还没进 `self.documents`，
  不能走 `active_indentation()`；`open_split_editor` 用同一函数，所以分屏沿用
  文档当前缩进而不是 Edit 面板的默认值；
* `apply_settings` 收集的元组从 `(syntax, editable, editor)` 变成
  `(syntax, editable, indent, editor)`，每个编辑器按**自己的** syntax 取值；
* 换语法会带来模式自己的缩进，所以 `set_syntax_of` 也重设一次（先取
  `indent_override` 再拿 `&mut`，避免与 `indentation_for(&self)` 的借用冲突）；
* Format ▸ Tab Width 与 *Tabs expand to spaces* 不走 `apply_settings`，新增
  `refresh_active_tab_size` 只推当前文档的那几个 pane。

顺带把四处还在读全局镜像的调用点改成读文档：列选择上/下（`column_target` 的
`tab_width`）、Column 对话框、工具栏 Tab Style 的勾选、Page guide 的列宽。
这些以前在「模式有缩进覆盖」或「文档探测出 2 空格」时算错列。

验证：`the_indent_unit_follows_the_tab_width`（4 空格与字面 Tab 两支）与新增的
`the_tab_width_menu_reaches_the_editor`（不走设置、直接 `set_tab_width(8)` 后按 Tab
得 8 空格）都通过。

---

## 已知缺口（不阻塞，但需记账）

| 缺口 | 说明 |
| --- | --- |
| ~~文本编辑命令缺 5 条~~ | **已关闭（0.7.13；0.7.14 修正段落尾删除）**：上游 `TextKeyBindingCommand` 全 50 条已全部实现。原先缺的 paragraph/page 系列、段落首尾删除、`transpose`、`yank` 与 6 条滚动命令，分别由 gpui-base fork 动作或 SubText `textops::transpose`/滚动 API 实现。当前 gpui-base pin 为 `a1832df4`；`yank` 用 AppKit kill buffer（⌃K/⌃U/段落删除写入，⌃Y 取回，不动剪贴板）。默认键位逐条照抄上游 `shortcuts` 属性——多数方向键命令**没有**默认键（AppKit 自己绑的），面板键列因此留空。 |
| 文件浏览器侧栏 | ~~只是最近文件列表~~ **已重写为真浏览器**（0.7.6）：活动文档目录的树、过滤、新建/复制/废纸篓、右键菜单、方向键导航、展开状态与隐藏文件开关持久化。刻意不同：无内联重命名与 FSEvents 监视（GPUI 无内联编辑单元格、无文件监视 API，外部改动在下一次加载时出现）；Space 不开 Quick Look；搜索框无 recents；点击只选中、双击/回车才打开。详见 `file_browser.rs` 模块注释。
| 文档窗口只还原尺寸，不还原位置 | 上游 `windowFrameAutosaveName = "Document"` 连位置一起还原。GPUI 的 `window_bounds()` 是翻转坐标（左上原点）的整窗 frame，`MacWindowState::open` 把它交给 `initWithContentRect:` 时没有换算 y，喂回去会整窗下移一个标题栏高；且没有 `set_position`。位置留给 `default_bounds` 的 25pt 级联（对应上游 `cascadeTopLeft`）。另：尺寸在拖拽停手 250 ms 后才落盘，拖完立刻退出会丢这一次（§22.55）。 |
| 内嵌语言（injections） | ~~没有跟随~~ **已实现**：按 `injections.scm` 叠加 HTML `<script>/<style>`、PHP combined、Makefile 配方、Rust 宏体（CHANGELOG 0.7.0）。 |
| 打印 / 页面设置没有实现 | 上游用 AppKit 的 `NSPrintOperation` 与 `PrintTextView`；GPUI 不暴露打印面板或页面布局模型，没有可交给系统的对象。菜单保留，触发时说明原因（§22.54）。 |
| 抗锯齿开关只存不用 | `AppearanceOptions::standard_antialias` / `monospaced_antialias` 与菜单项 `toggle_antialias` 都会翻转并保存，但 GPUI 的文字渲染没有抗锯齿开关，开关不改变绘制。上游对应 `NSTextView.shouldAntialias`（§22.56）。 |
| 外观模式 | ~~只存不用~~ **已实现**：System / Light / Dark 可设置、保存并影响界面。 |
| Mode 面板的输入替换 | ~~只存不用~~ **已实现（0.7.18）**：智能引号、破折号、双空格句号与智能插入删除已在 gpui-base 输入层实现，只作用于交互键入（粘贴、IME、程序化写入不转换）；「文本替换」仍依赖系统文本替换词典，保持平台受限。 |
| General 面板的启动/保存选项 | ~~只存不用~~ **已实现**：会话恢复、自动保存、冲突三选项、启动三选项都已接通并有 UI 测试。 |
| 外部应用改动已打开文稿 | ~~只在保存时检查~~ **已实现（0.7.15）**：2 秒轮询本地文件修改时间/长度；Keep 忽略，Update 自动重载，Ask 弹 Keep/Update 决策框；保存前仍有一次竞态检查。系统文件观察者不可用时，内容准确度受文件系统时间戳/长度元数据分辨率限制。 |
| rmate 远程编辑 | ~~没有监听器~~ **已实现**：127.0.0.1 监听、远程文件打开、`save`/`data` 回写（协议单测 + 端到端 UI 测试）。 |
| 命令行工具没有安装程序 | 状态现在是查出来的：`/usr/local/bin/subtext` 与 `PATH` 都会探测，四种状态与上游一致（§22.68）。开关已全部认了——`-v`/`-h`/`-w`/`-g`/`-r`/`-n`/`-s`/`-l`/`-c`/`--goto`/stdin 与上游 `cot` 同语义（§22.69）。仍然没有 `.app` 内的启动器安装动作，所以说明文字只讲怎么手动链进 `PATH`。 |
| tabbing 首项不显示系统当前偏好 | 上游在 *Respect System Setting* 后用次要颜色附上 `NSWindow.userTabbingPreference.label`；读它要 AppKit 的 `NSUserDefaults`，SubText 没有绑定 objc2。选择本身照常生效（§22.58）。 |
| 不透明度滑块没有刻度 | 上游轨道下有 0.1 步长的刻度；gpui-component 的 `Slider` 没有刻度槽。宽度已对齐上游的 260 pt 上限（Appearance 面板用 7.5 rem 标签列，§22.56）；精确值也可走 64 pt 的百分比输入框。 |
| 书写方向与竖排布局不可设置 | 上游分别设 `NSTextView.baseWritingDirection` 与 `NSLayoutManager.TextLayoutOrientation.vertical`。GPUI 的 bidi shaping 只按字符排列，没有段落基准方向；排版只有横向。菜单与工具栏项保留，触发时说明原因（§22.54）。 |
| 列选择按逻辑行而不是视觉行 | ~~按逻辑行~~ **已改为视觉行**：上游 `addSelectedColumn` 问 `NSLayoutManager` 光标上方/下方的那一行，即屏幕上画出来的行（软换行一段是好几行、折叠一段是一行）。已向 gpui-kit 提交 PR **longbridge/gpui-kit#4268** 公开 `DisplayMap::offset_to_display_row` / `display_row_column_to_offset`，SubText 的 `select_column` 改为从 display map 按需取行（只查这次按键碰到的行），首帧前无行时退回一行一逻辑行。显示列仍按 Tab 停靠点与宽字符 2 列计，短行夹到行尾。 |
| 编码注册表与上游默认列表的残余差异 | 已逐条对齐（§8.9f）：上游 60 条默认列表里 **40 条照搬**——名字按 Foundation 的 `localizedName` 校正（12 条改名）、新补 1 条（Russian (DOS) / cp866）、把 4 对重复条目合并成 4 条（windows-1250、ISO 8859-2、8859-4、8859-9 各有一对被拆在两组里）、另有 6 条降级出菜单；**22 条如实缺席**（11 条 Mac OS codec：MacJapanese、MacChineseTrad/Simp、MacKorean、macArabic、macGreek、macHebrew、macCyrillic、macCentralEurRoman、macTurkish、macIcelandic；Latin-US (DOS) 的 cp437；NextStep Latin；ASCII；EUC-TW；5 条被超集 codec 覆盖的 DOS/Big5-E：DOSJapanese/DOSKorean/DOSChineseTrad/DOSChineseSimplif/Big5-E；）。§17 补上了 Unicode (UTF-16)/(UTF-32) 两条。菜单另有 **5 条是超集近似**（§19 之后）：两条 Shift JIS → cp932、GB 2312 → GBK、Korean (EUC) → cp949、Big 5 HKSCS → WHATWG Big 5（HKSCS 映射到真实码点而非 PUA）。名字说一套、codec 是另一套这件事无法消除——`encoding_rs` 只有 WHATWG 的 codec 集合——但每一项都在 §8.9f 的表里写明。 |
| Quick Actions 的行字形是替代品 | 上游给菜单命令画 SF Symbol `filemenu.and.selection`、给脚本画 AppleScript 字形；SubText 用组件库里最近的一对 `SquareMenu` / `SquareTerminal`，同一个方框。详见 §8.9e。 |
| `Script` 菜单的四处偏差 | 无修饰键行为（上游 Option 打开 / Option+Shift 显示，GPUI 菜单项不带修饰键状态，点击恒为运行）；无 tooltip（上游的 `"Option-click to open script in editor."`）；`tell application "CotEditor"` 无处可去（SubText 不暴露 scripting dictionary）；事件脚本（`CotEditorHandlers` 的 `documentOpened` / `documentSaved`）未实现。目录变化由 2 秒轮询代替 `NSFilePresenter`。详见 §8.9d。 |
| 捕获组着色不跟随系统强调色 | 上游 `textHighlighterColor` = 系统强调色（WFColorCode `NSColor.accent`）α0.4，用户改系统强调色时结果表与编辑器高亮一起变。GPUI 不暴露 macOS 系统强调色，SubText 固定用实测的默认强调蓝（§8.24），自定义强调色的用户会看到固定蓝。 |
| 正则速查弹层在窗口内限高滚动 | 上游的 `detachablePopover` 可以拖出窗口自由悬浮，内容完整展开；GPUI 的 overlay 无法离开窗口，弹层限高 9rem 内容滚动（§8.26）。上游尾部还有指向本地帮助的 HelpLink（`about_regex` 锚点），SubText 没有帮助系统，省略。 |
| 高级选项的四个开关在 SubText 里是禁用的 | ~~strict/diacritics/width/TR#29 全部禁用~~ **0.7.14：strict character equivalence、diacritic folding、East Asian width folding 已实现**，按原文 grapheme range 映射命中与替换；仅 *Use Unicode word boundaries* 的 TR#29 规则仍禁用，regex 的 `\\b` 不等价于 TR#29。见 §8.26b。 |
| 历史菜单的截断条目没有完整文本的 tooltip | 上游给每条历史加了 `.help(string)`，光标停留显示全文；`PopupMenuItem` 没有 tooltip 能力，截断条目只能显示前 64 字符。历史本身已完整存储（§8.25）。 |
| 补全的候选列表没有虚拟化 | 上游是 AppKit 的弹出列表（本身虚拟化）。SubText 用一列普通行放进 `max_h` + 滚动。**§11.9 试过 `uniform_list` 并回退**：它按首个条目的测量高度布局，在弹窗里量到的是内边距高度（4px、内容高 0），行会重叠；显式行高与自然测量两版都一样。共享前缀的词数通常很小，暂不值得改造。 |
| 高级计数的胶囊没有 macOS 26 的玻璃效果 | 上游 `.glassEffect(in: .capsule)`。用主题的 `popover` 底色 + 描边 + 阴影，读起来是同一颗胶囊。 |
| `unicode_tables.rs` 的生成器需要 Swift | `tools/generate_unicode_tables.swift` 从 Swift 标准库读 `age` / `isDeprecated` / `isVariationSelector` —— 那正是上游读的那份数据，比手抄 `DerivedAge.txt` 可靠。代价是**重新生成只能在有 Swift 的机器上做**。生成的文件已入库，所以构建不需要 Swift；`cargo test` 里那条守卫负责发现「表与代码脱节」。 |
| `Words` 走 UAX #29，不走 ICU 的分词 | 上游 `numberOfWords` 是 `enumerateSubstrings(.byWords, .localized)`，即 ICU 的**本地化**分词：除 UAX #29 的规则外还带词典（`こんにちは` 是 1 个词）与 locale。Rust 侧没有 ICU。规则与词典在「词之间写空格」的文字上完全一致（上游 `countWords` 的向量全过：`"Clarus says moof!"` 3、`"plain-text"` 2、`"!"` 0），只在 CJK 一类文字上分道：`こんにちは` 规则 5 / ICU 1，`漢字テスト` 规则 3 / ICU 2（实测见 §8.16）。ICU 的答案本身随 locale 变，所以没有「上游的那个数」。 |
| 检查器的 `Created` 在部分平台为空 | `std::fs::Metadata::created()` 在 Linux 上没有 birthtime 时报错，那一格就是空的（上游的 `.creationDate` 在 APFS 上总有值）。 |
| 检查器的 `Owner` 在 Windows 上为空 | `getpwuid_r` 是 unix 的调用。`std::fs` 在 Windows 上没有「取拥有者名字」的接口，所以返回 `None` 而不是一个数字替身。 |
| 最近文档的条目标题不是 AppKit 的渲染 | 上游 `File ▸ Open Recent` 的条目由 `NSDocumentController` 自己画：这个构建既读不到它写什么标题，也没有那个钩子（见 §8.9g）。SubText 用文件名，与侧栏的最近文件行一致。数量（10）与「空历史时 `Clear Menu` 置灰」两条已实测对齐。 |
| Windows / Linux 构建与测试 | **已由 CI 覆盖**：`ci.yml` 在 `macos-latest` / `ubuntu-22.04` / `windows-latest` 三平台跑同一套门禁（`cargo test --workspace`、UI 测试、`clippy -D warnings`），首次全绿暴露并修掉了两处只在非 macOS 编译的代码里存在的告警（`put_rich_text_on_the_pasteboard` 的 `rtf` 参数、`libc_version` 的 `return`）。`release.yml` 仍负责在 windows-latest / ubuntu-22.04 上构建产物，v0.7.1、v0.7.2 均产出三平台二进制。作者本机仍只人工验证 macOS。 |
| 冒烟测试的非 GUI 环境崩溃 | 10-14 23:34 有一份 `did_finish_launching` 的 SIGABRT 报告，发生在由 agent shell 以后台角色启动时。3 次复现未出现，未定位。 |
| `Indent with Tab key`（上游 PR 进行中）：已获 huacnlee 评审（改动小且带测试，等 maintainer 决定）； | 已向 gpui-kit 提交 PR **longbridge/gpui-kit#4241**：为 `InputBaseState` 增加 `indent_with_tab`/`set_indent_with_tab`，关闭时 Tab 插入字面制表符（Shift-Tab 仍反缩进），并附测试；本地用 `[patch.crates-io]` 指向该 PR 修订版跑通下游 UI 测试。**待 PR 合并并发布 gpui-kit 后**在 SubText 接线（当前仍受限）。 已在 SubText 通过 integration 分支接线并随 v0.7.5 发布；上游合并后切回官方依赖。 |
| 鼠标位置 → 文本偏移：已获 huacnlee 评审（一行可见性改动，等 maintainer 决定）； | 原为 `pub(crate)`。已提交上游 PR **longbridge/gpui-kit#4242** 将其公开，供应用自行命中（链接点击、覆盖层）；合并且发布后可用于点击命中测试。 已在 SubText 通过 integration 分支接线并随 v0.7.5 发布；上游合并后切回官方依赖。 |
| 装订线宽度 → 覆盖层：已获 huacnlee 评审（11 行、正确，等 maintainer 决定）； | 已提交上游 PR **longbridge/gpui-kit#4243**：为 `InputBaseState` 增加 `pub fn line_number_width() -> Pixels`（上次布局的装订线宽度），供 Page guide 等覆盖层精确对齐。 已在 SubText 通过 integration 分支接线并随 v0.7.5 发布；上游合并后切回官方依赖。 |
| 悬挂缩进自定义宽度 | 已提交上游 PR **longbridge/gpui-kit#4248**：新增 `WrappingIndent::Hanging(columns)`（测量用空格宽度，`LineItem.indent_width` 供元素取像素），None/Same 不变；合并发布后在 SubText 接线宽度。 已在 SubText 通过 integration 分支接线并随 v0.7.5 发布；上游合并后切回官方依赖。 |

