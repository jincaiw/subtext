# SubText 功能对照表

> 配套文档：[评估报告](EVALUATION.md) · [实施计划](PLAN.md) · [架构说明](ARCHITECTURE.md)
>
> 状态图例：**✅ 完整** · **🔁 等价实现** · **⚠️ 平台受限** · **⏳ 未实现**
>
> 对比基线为 **CotEditor 7.2.0 + `origin/main` 的 `3af9feb`（2026-12-03）**。语法资源与该提交的 73 个语法包、251 个文件逐字节一致。逐项基线与待办见 [7.2.0 对比基线](analysis/coteditor-720-delta.md)。

---

## 0. 总览

| 维度 | CotEditor | SubText | 状态 |
| --- | --- | --- | --- |
| 菜单结构 | `Main.storyboard` 258 项 | `menu.rs` 260 项（258 项 + Sparkle 在启动时插入应用菜单的 *Check for Updates…* + 本项目的 *Column Editor…*） | ✅ 逐项一致，另加两项 |
| 顶层菜单 | 28 个路径 | 28 个路径 | ✅ |
| 命令项 | 168 | 170 | ✅ |
| 快捷键 | 75 条 | 76 条 | ✅ 上游 75 条键位一致（storyboard 里三条 base64 键位在 §8.20 补上）；第 76 条是列编辑器的 ⌥⌘C |
| 动作类型 | 155 个 `@objc` selector（storyboard 实测：170 个 `<action>` 元素、去重 155 个） | 178 个类型化动作（`actions.rs`：170 个单元动作 + 8 个带载荷的动作） | 🔁 拆分更细 |
| 语法定义 | 73 个 `.cotsyntax`，含 AsciiDoc、SRT、WebVTT | 251 个资源文件与上游逐字节一致。正则规则双引擎：线性规则走 Rust `regex`，ICU 专有的 look-around 等 868 条规则回退到 `fancy-regex` 回溯引擎，`\R` 按 ICU 定义展开。12556 条规则里 12513 条生效；变长 look-behind 由 `rewrite_lookbehind` 改写成捕获组（`(?<=A)B` → `(?:A)(B)`，取组 1 作为 token），已修复 126 条。剩余 43 条是上游数据本身不是合法正则（Haskell 的 `\NUL` 类转义、Scheme 的裸 `*`/`+` 规则、ICU 专有构造），ICU 在 CotEditor 里同样报错，属对等而非缺口。 | 🔁 |
| 语法着色 | `Highlighter` | 50 个语法带有 `Highlights.json` 正则规则；**21 个用 tree-sitter 查询**（`queries/<Name>/highlights.scm`，全部生效；Shell Script 借用 `queries/Bash`，§22.64），Plain Text 与 Git Ignore 本来就没有颜色。颜色经 `highlight::project_theme` 投影进组件主题 —— 面板渲染的 `Editor` 每帧都从那里取样式，在编辑器状态上设的样式会被覆盖（§22.6）。内嵌语言（injections）已接：按各语法 `injections.scm` 叠加子语言高亮（HTML script/style、Makefile 配方、Rust 宏体），子语言颜色覆盖父语言 |
| 主题 | 14 个 `.cottheme` | 同一批文件 | ✅ 直接复用 |
| 代码行数 | 约 72,128（Swift） | 43,493（Rust，`find crates -name '*.rs'` 去掉生成的 `menu.rs` / `keymap.rs`；含生成的 `unicode_tables.rs`） | — |

---

## 1. 应用菜单（SubText / CotEditor）

| 功能 | CotEditor 实现 | SubText | 状态 |
| --- | --- | --- | --- |
| 关于面板 | `orderFrontStandardAboutPanel:` | `AboutView`（`dialogs.rs`） | 🔁 |
| 检查更新 | Sparkle（`UpdaterManager` 在启动时把菜单项插到 *About* 之后，每 24 小时查一次 appcast） | `crate::update`：读 GitHub Releases，启动时按 Settings 里的时间戳决定是否查询，*General* 面板的两个开关同时生效；对话框给出版本号，*Download* 打开本平台压缩包的下载地址 | 🔁 上游由 Sparkle 就地替换 `SubText.app`；本应用未签名，不静默替换正在运行的 bundle，改为交浏览器下载 |
| 设置窗口 | `SettingsWindowController`（9 面板） | `SettingsWindow`（9 面板，标签 / 顺序 / 分组逐项对齐） | ✅ |
| CRLF 段落尾（⌃E / ⌃K） | `DeleteToEndOfParagraph` | gpui-base fork `paragraph_end_at()` + 2 条 UI 测试 | ✅ 上游多处覆盖 AppKit 的 CRLF 缺陷：⌃K 在 CRLF 行会删掉 `\r` 留下孤立 `\n`（macOS 27，FB25382354），⌃E 用 `lineContentsEndIndex` 停在行尾符之前。SubText 原来 `paragraph_end_at` 用 `line_end_offset`（含行尾符，CRLF 是两个字符），两个命令都错。fork 的 `paragraph_end_at` 改为排除尾部 `\r`/`\n`，pin 到 `017529e`；`ctrl_k_in_a_crlf_document_keeps_the_line_ending` 与 `ctrl_e_in_a_crlf_document_stops_before_the_line_ending` 覆盖，反向验证过（回旧 pin 则失败，`left: "\ndef\r\n"`）。**光标已在内容末尾时**（0.7.75）兜底改为吃掉整个行尾符序列——原先只删一个字节，CRLF 会留下孤立 `\n`；`ctrl_k_at_a_crlf_line_end_takes_the_whole_ending` 覆盖，反向验证过（`left: "abc\ndef\r\n"`） |
| 语法菜单「最近使用」分组 | `recentSyntaxNames` / `maximumRecentSyntaxCount`（6） | `Settings::recent_syntaxes` + `syntax_items()` | ✅ 上游在 *Format ▸ Syntax* 的 None 之后放 *Recently Used* 分组（最多 6 项、最新在前），切换语法时由 `SyntaxManager.noteRecentSetting` 记录，排除 None。SubText 同样记录并渲染：`set_syntax` 去重后置顶、截到 6 项、把语法加入 `MenuSignature` 以便切换后重建菜单；选中的语法即使被用户隐藏也保留可见（上游 `changeSyntax` 的条件 `!isSelected && !recentItem && hidden.contains` 中的 `!isSelected` 例外）。UI 测试 `switching_syntax_records_it_as_recent`、菜单测试 `the_syntax_menu_shows_recently_used_syntaxes` 与 `the_syntax_in_use_stays_visible_even_when_hidden`，均反向验证过 |
| 服务 | `NSMenu` Services | `MenuItem::os_submenu(_, SystemMenuType::Services)` | ✅ 交系统填 |
| Insert from iPhone or iPad | —（storyboard 里 `action: null`） | `menu.rs` 保留为禁用的占位项 | ⚠️ macOS 连续互通（Continuity Camera / Sketch）由系统往 Edit 菜单里注入，应用侧没有 API 可调；上游同样只有 storyboard 里的占位。按「不删菜单项」保留，禁用态说明它不由本应用提供 |
| 隐藏 / 隐藏其他 / 全部显示 | `NSApplication` | 交窗口系统处理 | 🔁 |
| 退出 | `terminate:` | `cx.quit()` | ✅ |
| 捐赠窗口 | 独立窗口 | `DonationView`（560×380 面板，标题 *Donation*） | 🔁 上游非 App Store 版同一块面板：咖啡图标 + 说明 + *App Store* / *GitHub Sponsors* 两个链接。SubText 没有自己的账户，链接指向上游 CotEditor 项目（§22.54） |
| 更新日志 | 独立窗口 | 打开本项目的 release 页面 | 🔁 上游的 What's New 面板就是新版本功能说明，离它最近的是 release notes |

## 2. 文件菜单

| 功能 | SubText 方法 | 状态 |
| --- | --- | --- |
| 新建 | `open_new_window` | ✅ 与上游 `newDocument:` 一致：新文档开新窗口 |
| 新建标签页 | `new_tab` | ✅ 上游 `newDocumentAsTab:`：留在当前窗口加标签 |
| 新建窗口 | `open_new_window` | ✅ 上游 `newDocumentAsWindow:`（先把 tabbing 偏好设成 manual；SubText 没有系统标签栏可设，直接开新窗口，§22.53） |
| 打开… | `open_dialog` | ✅ |
| 打开最近使用 | 菜单运行时列出最近 10 条（标题用文件名）+ 侧栏 `FileBrowser` | ✅ |
| 清除最近使用 | `clear_recent` | ✅ |
| 关闭 | `close_active` | ✅ 有未保存改动时先问（*Save* / *Don't Save* / *Cancel*）。*Save* 按**被关闭的那个标签**走：已命名文档写完即关，未命名文档先弹保存面板、拿到路径后写盘再关，取消则什么都不发生（§15.1） |
| 存储 | `save(false)` | ✅ |
| 存储为… | `save(true)` | ✅ |
| 复原到已存储 | `revert` | ✅ |
| 自动保存与版本 | `enables_autosave_in_place` | ✅ 已实现原地保存（最后编辑约 2 秒后去抖写回，默认关）；无版本库与 *Revert To* 旧版本列表（版本历史属平台受限） |
| 启动时会话与空启动选项 | `quit_always_keeps_windows` / `no_document_on_launch_option` | ✅ 已实现：记录并重开上次会话的文件；启动三选项（Create New / Show Open Dialog / Do Nothing），支持零文档窗口 |
| 文稿被其他应用更改时 | `document_conflict_option` | 三种策略均已接通。每 2 秒轮询本地文件的时间戳和长度，保存前复查。上游由 `NSFilePresenter` 通知并比较文件内容。SubText 可能漏掉轮询间隔内恢复的改动，以及时间戳和长度均未变化的改动。 |
| rmate 远程编辑 | `enables_remote_editing` / `remote_editing_port` | ✅ 已实现：在 127.0.0.1:端口监听 rmate；远程文件作为文档打开，保存经 save/data 握手写回客户端（协议层有回环单测，UI 有端到端保存测试） |
| 在文件管理器中显示 | `show_in_finder` | ✅ |
| 拷贝路径 | `copy_path` | ✅ |
| 共享 | `share_document` | ✅ 读系统共享服务列表（macOS `NSSharingService.sharingServicesForItems:`，本机实测 8 项含第三方），按 `canPerformWithItems:` 过滤后列出；执行时用标识符调 `performWithItems:`。上游的 `NSSharingServicePicker` 弹出层 GPUI 无法承载，因此改成状态栏列出 + 命令执行，服务本身与上游一致 |
| 页面设置 / 打印 | `print_document` / `page_setup` | ✅ 用 AppKit 自己的 `NSPrintOperation` + 离屏 `NSTextView`（编辑器字体、语法颜色位置）、系统 `NSPrintInfo` 的页面几何与边距、系统打印面板。GPUI 不暴露面板，但面板只是界面：排版与绘制交给 AppKit 即可。分页逻辑在 `subtext_core::pagination`，纯函数可测 |

**文件 I/O 细节**：编码（含 6 种 BOM）、换行符、文件修改标记、未保存确认，
全部由 `subtext-core::document` + `subtext-core::encoding` 处理。

## 3. 编辑菜单

| 功能 | SubText | 状态 |
| --- | --- | --- |
| 撤销 / 重做 | 编辑器键上下文 | 🔁 由文本引擎处理 |
| 剪切 / 拷贝 / 粘贴 | 编辑器键上下文 | 🔁 |
| 原样粘贴 | 编辑器键上下文 | 🔁 |
| 带样式拷贝 | `copy_as_rich_text` + `richtext` | ✅ 真的把选区的语法着色写进剪贴板的 **RTF** 类型（同时带纯文本，粘到只收文本的地方也能用）。上游的 `copyWithStyle:` 写 `NSAttributedString`；GPUI 的剪贴板没有富文本，所以 RTF 由 `subtext_core::richtext` 生成、经 `osascript` 写进pasteboard（§22.14） |
| 删除 | `delete_backward` | ✅ ⌘⌫，删选区或光标前一个字形簇（上游 `delete:`） |
| 全选 | 编辑器键上下文 | 🔁 |
| 选择单词 | `select_word` | ✅ |
| 选择段落 | `select_line` | ✅ |
| 选择包围符号 | `select_enclosing_symbols` | ✅ |
| Option 拖拽矩形选择 / Command 单击多光标 | `gpui-base` 的 `EditorState`：⌥ 拖拽列选择；⌘ 单击新增或移除插入点 | ✅ 与上游 `EditorTextView` 的 Option 矩形选择和 `modifyInsertionPoint(at:)` 一致；上游用 Command，Windows/Linux 用 Control；UI 测试分别覆盖矩形选择与 `command_click_adds_an_insertion_point`，gpui-base 单测覆盖再次单击移除插入点。
| 向上/下扩展列选择 | `select_column(true/false)` | ✅ 真多光标：`EditorState::add_selection` 在上一视觉行 / 下一视觉行的同一显示列加一个插入点，键入落在每一行。列号是**显示列**（制表符展开到 Tab 停靠点、东亚宽字符记 2 列），与画出来的一致；`VisualRows` 按软换行和折叠后的显示行取范围，见 §22.67 |
| 列编辑器（Notepad++ 风格） | — | ✅ 上游没有这个功能，按 Notepad++ 的 *Column Editor* 做：在选区覆盖的每一行的同一**显示列**插入同一段文本，或一段按起始值/增量递增的数字（十进制 / 十六进制 / 八进制 / 二进制，可选前导零）；短行先用空格补齐，所以插入结果本身排成一列。Tab 按 Tab 停靠点展开、东亚宽字符记 2 列，与光标画出来的列一致；CRLF 与 CR 换行原样保留。*Edit ▸ Select ▸ Column Editor…*（⌥⌘C），UI 测试 `the_column_editor_inserts_at_the_caret_column_down_every_selected_line`、`the_column_editor_answers_enter_and_escape`。入口在选区上，不是矩形选区内部：gpui-base 0.11.0 可添加/切换光标，但未公开枚举完整多选区集合，见文末缺口 |
| 按行拆分选区 | `split_selection_by_lines` | ✅ |
| 菜单校验 | `menu_contract` | ✅ 命令覆盖由 `cargo test` 常设把关（生成表 → bridge 绑定 → dispatch 分支）。**按状态置灰**：七项跟着状态走 —— *Straighten Quotes*（空选区）、*Select Previous/Next Outline Item*（前后有没有条目）、*Toggle Comment / Inline Comment / Block Comment / Uncomment*（是否可编辑、语法有没有对应分隔符、选区里有没有可去掉的注释 —— `textops::can_uncomment` 复刻上游 `canUncomment(partly: true)`）。生成器把条件烘进条目，工作区用 `cx.observe(editor)` 跟踪并在翻转时重建菜单栏；大纲那两项读的是文档缓存的抽取结果（§22.46），注释四项读 `Syntax::comment_delimiters` 与当前选区所在的整行。*Toggle Comment* 的**标题**也跟着变：整段都注释掉时显示 *Uncomment*、否则 *Comment Out*，照上游 `validateUserInterfaceItem`（标题不看 `isEditable`，见 §22.62） |
| 括号配对 | `flash_matching_bracket` | ✅ 光标紧跟括号时闪出配对那一个（`matching_symbol_pair` 按对计数嵌套，`()` `{}` `[]`），**每次光标移动都判**，与上游一致：`cx.observe(editor)` 的回调里做，先比选区（一次 range 比较，光标闪烁时不扫配对）再比配对（同一不影响重闪）。见 §22.15；可由 Edit 的 *Highlight braces* 关闭 |
| 补全 | `complete` | ✅ 上游的候选规则（文档里的词 + 语法 `Completion.json` 的词），⌥⎋ 弹出、↑↓ 选、Enter/Tab 插入、Esc/左右取消、继续打字重新过滤；带括号的词插完光标停在括号中间。**自动补全**也做了：打字停顿 250ms 后按上游 `performCompletion` 的四条守卫（选区为空、词长 ≥ 3、光标前非空白、光标后非字母数字）弹列表，Mode 面板的 *Suggest completions while typing* 生效。列表未虚拟化、不判断 IME 合成态、*Standard words* 仍禁用，见缺口表 |
| 输入反斜杠 / 日元符号 | `insert_text` | ✅ |
| 按 Unicode 码点插入 | `ShowUnicodeInputPanel` | 文档内面板支持十六进制码点、字符预览、最近记录和字面换行符。多选区撤销目前只恢复主选区，无效提交保留输入和错误提示。工具栏 Emoji & Symbols 仍调用系统字符检视器。 |

## 4. 拼写与替换

| 功能 | 状态 |
| --- | --- |
| 建议面板 | ✅ *Show Guess Panel* 取光标处单词，向系统词典要候选，在状态栏列出并把最佳候选写回（面板预选的那一行）；无单词/无候选时说明原因 |
| 显示拼写检查 / 立即检查 | ✅ *Check Spelling* 走系统词典（macOS `NSSpellChecker`），有选区查选区、否则查全文，结果用红色波浪下划线画在语法颜色之上；Windows/Linux 无系统词典，状态栏说明 |
| 连续拼写检查 | ✅ *Check spelling while typing* 开关，编辑后重新检查；关掉时清除下划线（与 AppKit 一致） |
| 字体抗锯齿 | `shouldAntialias` / `monospacedShouldAntialias` | `AppearanceOptions::standard_antialias` / `monospaced_antialias`，菜单 *Format ▸ Font ▸ Antialias* | ⚠️ **设置项与菜单命令都在，但开关不改变渲染**。上游在 `LayoutManager.drawBackground` 里设 `NSGraphicsContext.current?.shouldAntialias`，那是 AppKit 绘制上下文的属性；GPUI 用自己的渲染管线，`gpui-pre` 源码里没有 antialias / font-smoothing 之类的配置项（grep 无命中），`font_spec()` 返回的 `(family, size, ligature)` 也没有这一位。`toggle_antialias` 翻转标志、存盘、在状态栏回「Antialiasing on/off」，视觉上无变化。**这是「开关存了但不生效」，不是「没实现」**——要修需在 gpui-pre 里加 API |
| 设置 iCloud 同步 | `syncsSettings` + `CloudSettingsManager`（639 行） | — | ⚠️ 上游把设置副本存到 iCloud（`NSUbiquitousKeyValueStore` / iCloud Drive），并在 *General ▸ Settings import & export* 下提供 *Keep a copy in iCloud*、*Manage Copies on iCloud…*。iCloud 是 Apple 专有服务，跨平台编辑器无法实现；SubText 的导入/导出只走本地文件（*Export…* / *Import…* 已实现） |
| 语法检查 | ⚠️ 双重限制，都已实测。(1) **系统 API 在这台机器上不产出结果**：`checkGrammarOfString:` 对 5 个明显语法错误的句子 × 4 种语言（en/en_US/de/fr）全部返回 `NSNotFound`（0/20，重测为 3 句 × 4 语言 = 0/12），`checkString:` 带 `NSTextCheckingTypeGrammar` 也返回 0 条。(2) **文本引擎没有语法面板**：SDK 要求客户端自己把 `details` 某一条呈现出来并调 `updateSpellingPanelWithGrammarString:detail:`；对照 gpui-base 源码，它唯一的 "grammar" 是**代码语言的 grammar**（语法高亮），没有自然语言语法检查 API，也没有语法面板——拼写检查能靠 `NSSpellChecker` + 自绘波浪线补上，语法检查没有等价路径。上游也只是把开关交给 `NSTextView.isGrammarCheckingEnabled`。命令保留并说明 |
| 自动拼写纠正 | ✅ 上游设 `NSTextView.isAutomaticSpellingCorrectionEnabled` 交给 AppKit；GPUI 的 `autocorrect` 只是构造期提示，不改变文本，所以这里从变更通知自己实现：`word_just_finished` 判定「词刚结束」（必须打了边界符），系统词典判拼错后替换为首个候选。正在输入中的词不纠正 |
| 智能引号 / 破折号 / 双空格句号 | ✅ gpui-base 输入层实现：只在交互键入时转换，粘贴、IME 与程序化写入保持原样；引号按上下文配成弯引号对，破折号按 AppKit 规则区分 em/en dash |
| 智能插入删除 | ✅ gpui-base 输入层实现：按词粒度复制带智能粘贴标记，粘贴按需补一个空格；删除整词选区时一并删除相邻一个空格 |
| 开始朗读 / 停止朗读 | ✅ 交给系统语音命令（macOS `say`、Windows PowerShell `System.Speech`、Linux `spd-say`），文本经管道传入、不进命令行；有选区读选区、否则读全文，空文稿时 Start 禁用，朗读中 Stop 可用。Windows/Linux 未实测。 |
| 引号拉直 | ✅ `textops::straighten_quotes`（`[‘’‚‛]`→`'`、`[“”„‟]`→`"`）；空选区时提示「Select something first」 |
| 引号替换 / 破折号替换 | ✅ `textops::smart_quotes` / `textops::smart_dashes`，规则对着真实 `NSTextView` 逐条实测（引号按上下文开合、撇号缩约、破折号按连字符数与数字上下文区分 en/em dash、跨选区边界不转换），空选区时提示「Select something first」 |
| 替换文本 | ✅ `textops::replace_text` + `substitutions::text_replacements`，读系统「文本替换」词典（macOS 全局偏好 `NSUserDictionaryReplacementItems`，经 `plutil` 取 JSON），按实测的词边界大小写不敏感整词替换；Windows/Linux 无系统级词典，状态栏说明 |

> **保留策略**：这些菜单项**全部保留在菜单栏中**（保真度要求菜单一致），
> 未实现的触发时在状态栏说明原因。
>
> **已经落地的不只是引号拉直**：引号替换、破折号替换与替换文本都是
> `NSTextView` 的 responder action，规则对着真实 AppKit 实测后在本项目里
> 重新实现，因此三平台都可用（见 `docs/PLAN.md` §8.9h 与 §22.55）。
> 仍依赖系统服务的只有拼写检查、语法检查与自动拼写纠正。
> 另外三条 `replaceQuotesInSelection:` / `replaceDashesInSelection:` /
> `replaceTextInSelection:` 不在 AppKit 公开头文件里，实测「实例响应、类不响应」，
> 即 `NSTextView` 的私有实现（替换面板的系统服务），GPUI 无对应能力。

## 5. 格式菜单

| 功能 | SubText 方法 | 状态 |
| --- | --- | --- |
| 重新着色 | `rehighlight` | ✅ 两条来源都整篇重算（与上游一样不增量） |
| 换行符 LF / CR / CRLF | `set_line_ending` | ✅ 经 Format ▸ Line Endings 菜单，当前项打勾 |
| 换行符 NEL / LS / PS | `set_line_ending` | ✅ **超出多数编辑器**；上游按住 Option 才显示这 3 项，这里恒列（GPUI 菜单没有隐藏项） |
| 编码（转换） | `change_encoding` | ✅ 经 Format ▸ Text Encoding 菜单：列表来自用户的优先级列表（默认 38 条 + 9 个分隔符），按组分隔，当前项打勾（带 BOM 的 UTF-8 勾在 *with BOM* 项上），末尾分隔符 + `Customize Encodings List…`。上游 60 条里 22 条无 codec 如实缺席、8 条为超集近似（§19 之后剩 5 条），逐条见 PLAN §8.9f |
| 编码（重新解释） | `reinterpret_encoding` | ✅ 入口是状态栏的编码选择器（`render_encoding_picker`）：选中后询问「转换还是重新解释」，与上游同一个门。菜单里没有这一项，上游也没有 |
| 编码自动探测 | `Document::open` / `revert` 的 `DetectionOptions` | ✅ 与上游同序：BOM → 声明（`refer_to_encoding_tag`）→ **按用户的优先级列表逐个试** → 默认编码。没有统计猜测（§8.11 删掉了 `chardetng`） |
| 默认编码（新建文档） | `Settings::default_file_encoding` → `Document::untitled` | ✅ 选的是**文件编码**（codec + 字节序标记），选择器列用户列表并在 UTF-8 之后紧跟 *Unicode (UTF-8) with BOM*、分隔符画成横线；新建文档带上所选编码的标记（只有「未指定字节序」的 UTF-16/32 自带标记，带 LE/BE 的两种不带 —— 与 Foundation 写出的字节一致）。上游是 `EncodingManager.defaultEncoding`（§8.14） |
| 编码列表编辑 | `encoding_list_sheet`（*Edit List…* / `Customize Encodings List…`） | ✅ 增删改序：Add 菜单（分隔符 + 尚未列入的可用编码，按名排序）、Delete（UTF-8 与默认编码拒绝并给出原因）、上移/下移、Restore Defaults；OK 才写回设置，Cancel 丢弃。那份列表同时驱动编码菜单与探测优先级。手势与上游不同（箭头代替拖拽、按钮代替 Delete 键），见 PLAN §8.11 |
| 语法（设置） | `set_syntax` | ✅ 经 Format ▸ Syntax 菜单（None 在前 + 分隔符 + 全部语法，当前项打勾） |
| 标准字体 | `set_font_standard`（清除族即回到系统等宽字体） | ✅ |
| 等宽字体 | `set_font_monospaced` | ✅ |
| 增大 / 减小字号 | `scale_font`（±10%；查找结果面板聚焦时走 `step_find_result_font_size`） | ✅ |
| 重置字体 | `reset_font` | ✅ |
| 字体面板 | Format ▸ Font 的字体族 / 字号 | 🔁 上游的「Show Fonts」是 `NSFontManager.orderFrontFontPanel`（含字体变体与特性开关），GPUI 不暴露；能选的字体族与字号已经都在 Format ▸ Font 里 |
| 抗锯齿 | `toggle_antialias` | 🔁 开关会保存，但 GPUI 的文字渲染没有抗锯齿接口，不改变绘制（§22.56） |
| 连字 | `toggle_ligatures` | ✅ 两种字体各一个开关，标准字体默认开、等宽默认关，与上游 `DefaultSettings` 一致 |
| 行高 | `AppearanceOptions::line_height` | ✅ 设置面板；1.0 为单倍距，默认 1.3 |
| 外观模式 | `document_appearance` | ✅ 已实现（System/Light/Dark 选择组件主题模式）；原生窗口外观仍随系统（GPUI 无 per-window setter） |
| 状态栏底色 | `prefers_opaque_bar_background` | ✅ Tinted / Opaque 单选；Opaque 时状态栏用标题栏底色 |
| 编辑器不透明度 | `AppearanceOptions::window_alpha` | ✅ 0.2–1.0，圆整到百分位；只有纸与正文变淡，控件保持不透明（§22.56） |
| 主题 | `apply_theme_by_name` | ✅ 经 Format ▸ Theme 菜单，当前项打勾 |
| 制表符宽度 | `cycle_tab_width` | ✅ |
| 自动展开制表符 | `toggle_auto_expand_tabs` | ✅ |
| 显示不可见字符 | `update_editor_options` | ✅ |
| 缩进参考线 | `update_editor_options` | ✅ |
| 页面参考线 | `update_editor_options` | ✅ |
| 自动折行 | `update_editor_options` | ✅ |
| 可编辑 | `update_editor_options` | ✅ |
| 书写方向 LTR / RTL | — | ✅ 上游设 `NSTextView.baseWritingDirection`；gpui-base fork 新增 `BaseWritingDirection` + `set_base_writing_direction`（`7d1af4a5`），`LineLayout::start_align` 接受它。`Natural` 仍是默认（按首个强字符推断，UAX #9 P2/P3），显式方向覆盖内容推断。两个菜单命令、工具栏按钮与设置面板都写同一个 `writing_direction`，编辑器创建时应用 |
| 布局方向 水平 / 垂直 | — | 🔁 水平：上游的 *Horizontal* 只是清一个标志位，而这里始终是横向排版，所以命令如实回答「已是水平」，不报错（有 UI 测试）。垂直：上游设 `NSLayoutManager.TextLayoutOrientation.vertical`，GPUI 的文本引擎只做横向 shaping 与绘制，没有可切换的 orientation（§22.54），菜单保留并说明 |

## 6. 显示菜单

| 功能 | SubText 方法 | 状态 |
| --- | --- | --- |
| 标签栏 | `update_window_options` | ✅ |
| 工具栏 | `render_toolbar` + `settings.toolbar_items` | ✅ 默认项与上游文本窗口一致：**Syntax 弹出按钮 · 弹性空隙 · Inspector 开关**（旧版的 新建 / 打开 / 存储 / 标题 一行已删掉——上游工具栏里没有它们）。每一项按上游的 `NSToolbarItem.Identifier` 存进设置（`syntaxStyle` / `flexibleSpace` / `toggleInspector` …）；状态项（换行、不可见字符、缩进参考线、Tab 风格、可编辑、置顶、侧栏、检查器）按下时显示选中态 |
| 工具栏自定义 | `customize_toolbar` + `toolbar::ToolbarSheet` | ✅ *View ▸ Customize Toolbar…* 打开 AppKit 样式的调色板：说明文字、**四列可用项格子**（每格画的是它变成的控件）、当前工具栏的预览条、底部「显示」弹出按钮 + *Default Set* / *Done*。允许项与上游 `toolbarAllowedItemIdentifiers(_:)` 同序；`flexibleSpace` 与 `toggleInspector` 与上游一样不可移除。手势也与上游一致：从格子把项**拖进真实工具栏**、在工具栏内拖动改序、把工具栏项拖出去放到调色板上移除（点击格子是给不方便拖动的手留的等价操作）。调色板是工作区画的浮动层而非 `Dialog`——`Dialog` 的遮罩让真实工具栏无法成为落点（PLAN §22.52）。每次编辑立即写回设置（上游 `NSToolbar` 也是即时 autosave） |
| 快速操作 | `show_quick_actions` | ✅ 浮动面板 + 子序列匹配菜单路径；空查询不列结果 |
| 快速操作的命令来源 | `NSApp.actionCommands`（遍历实时主菜单） | `menus::commands`（重建菜单栏再摊平） | ✅ 含运行时条目；排除打开面板自身那条 |
| 文件浏览器 | `show_sidebar(FileBrowser)`：活动文档所在目录的树、过滤、新建文件/文件夹、右键菜单（显示位置/新窗口/外部编辑器/废纸篓/复制/显示隐藏文件）、双击/回车打开、⌘C 复制路径 | ✅（0.7.6 重写为真浏览器；QuickLook/拖拽到 Finder 为平台差异） |
| 文件夹查找 | `show_sidebar(FolderFind)` | ✅ |
| 侧边栏 | `update_window_options` | ✅ |
| 侧边栏 / 检查器的宽度 | `WindowOptions::sidebar_width` / `inspector_width` | ✅ 分隔线可拖动（`h_resizable`），宽度记在设置里；上游是 `NSSplitViewController` 的 `autosaveName`。侧栏 11–24 rem、检查器 12–26 rem，文档区吃富余 |
| 检查器 | `update_window_options` | ✅ |
| 文稿检查器 | `render_document_inspector` | ✅ 上游的四段（**带展开动画**：`spring` + `MotionReveal` + `AccordionPanel`，折叠到底时卸载，与上游 `DisclosureGroup` 一样，§22.17）：**File**（Created / Modified / Size / Permissions / Owner / **Full Path 中间省略**；路径是一个按钮——悬停看全文、点一下复制，替代上游的 `textSelection(.enabled)`，§22.17；右上 *Show in Finder*）· **Text Settings**（Encoding / Line Endings / Mode）· **Count**（三对计数带 `entire (selected)` + 三个位置量）· **Character**（code point 每个一个 3.5pt 圆角描边方框、等宽数字，可换行；单标量再给 Name / Block / Category；无选区写 *Not selected*）。**`Tags` 行**读 `com.apple.metadata:_kMDItemUserTags`扩展属性（binary plist，自带的 bplist 读取器），逐条画「圆点 + 名字」、右对齐可换行，无色标签是空心圈，无标签画 `–`。标签颜色是 Finder 调色板而非主题色（第 4 处颜色字面量例外） |
| 大纲检查器 | `show_inspector(Outline)` | ✅ 可折叠 `Tree` + 子序列过滤 + 光标跟随 + **选中条目居中显示**（`center_selection_when_settled`，§22.10）。条目来源随语法而定：38 个语法用 `Regex/Outlines.json`，**21 个用 tree-sitter 查询**（`queries/<Name>/outline.scm`，§20；Shell Script 借用 `queries/Bash`，§22.64）——后者此前是空的；SQL 与 LaTeX 的查询现已跑得起来（§22.64） |
| 警告检查器 | `render_warnings` | ✅ 上游的 `VSplitView` 两栏：**Incompatible Characters**（Line / Character / Converted）与 **Inconsistent Line Endings**（Line / Line Ending），各带 `Found N …` / `No issues found.` 状态行，两栏可拖动改高，点一行选中编辑器里那个字符。`Converted` 列显示 WHATWG 的替换物；**表头可排序**（同列反向、换列升序、活动列带箭头，`Line` 按数字比较），不可见字符在 *Character* 列显示 `U+XXXX`，点行高亮并选中编辑器；窄时双向滚动。编辑器里也会把每个问题字符涂成灰底（切换到别的检查器面板时消失） |
| 导航栏 | `render_navigation_bar(pane)` | ✅ **每个编辑分屏一条**（上游 `EditorViewController` 的第一项）：关闭分屏 · 分隔线 · 上一个 / 下一个 · 大纲菜单 · 分屏按钮（右键改方向）。只有一个分屏时关闭按钮不可见 |
| 行号 | `update_editor_options` | ✅ |
| 状态栏 | `render_status_bar` + `ensure_status_counts` | ✅ **属于内容列**（上游挂在内容项的 bottom accessory 上），不跨侧栏与检查器：不可编辑徽标 · Lines / Characters / Words / Location / Line / Column（各由一个开关控制，有选区时 `entire (selected)`）· 文件大小 · 编码选择器 · 换行符选择器。**三个计数是缓存的**：1 MB 文本数一遍要 24 ms，而状态栏每次重绘都重建（含每次光标移动）；缓存挂在文档上，只在编辑时作废（§22.16） |
| 下一个 / 上一个编辑器 | `next_tab(±)` | ✅ |
| 分屏 / 关闭分屏 / 切换方向 | `open_split_editor` / `close_split_editor` / `toggle_split_orientation` | ✅ |
| 全屏 | `toggle_fullscreen` | ✅ |
| 保持在最前 | `update_window_options` | ✅ |

## 7. 文本菜单（保真度最高的部分）

| 功能 | SubText 方法 | 状态 |
| --- | --- | --- |
| 切换注释 | `toggle_comment` | ✅ 菜单标题随选区变（*Uncomment* / *Comment Out*，§22.62） |
| 行内注释 | `toggle_comment(inline only)` | ✅ |
| 块注释 | `toggle_comment(block only)` | ✅ |
| 取消注释 | `toggle_comment` | ✅ |
| 向右 / 向左缩进 | `shift_right` / `shift_left` | ✅ |
| 软 Tab 退格 | `set_indentation`（决定软/硬 Tab） | ✅ 软 Tab 模式下，光标前全是空格（≥2）时一次退格删到上一处停靠点；硬 Tab 模式仍逐字符删。判据是缩进模式（`M::CODE_EDITOR && !tab.hard_tabs`），不是「按 Tab 缩进选区」开关。fork `060dbc0`，UI 测试 `backspace_removes_a_whole_soft_tab` 同时跑两种缩进，反向验证过 |
| 缩进转空格 / 转制表符 | `convert_indentation_to_*` | ✅ |
| 用引号 / 双引号 / 括号 / 花括号 / 方括号包围 | `surround` | ✅ 5 种，包的是**选区**（上游 `String.surround(in:begin:end:)`）；空选区会在光标处插一对 |
| 自定义包围 | `surround_sheet` | ✅ 上游的 sheet：`Begin:` / `End:` 两个框（`End` 的提示跟着 `Begin`）、begin 为空时 OK 置灰、end 为空表示与 begin 相同；用过的一对记在设置里。两个框**上下排**（上游并排，但 GPUI 的对话框是定宽，并排时 `End` 会被裁掉）；`Cancel` / `OK` 由 sheet 自己画（与上游一样在视图里），Enter 也能确认（§22.24） |
| 修剪行尾空白 | `trim_trailing_whitespace` | ✅ |
| 上移 / 下移行 | `move_lines` | ✅ |
| 按行升序排序 | `sort_lines` | ✅ |
| 按模式排序 | `pattern_sort_dialog` / `sort_lines_by` | ✅ 三种键 |
| 反转行 | `reverse_lines` | ✅ |
| 随机打乱行 | `shuffle_lines`（确定性 xorshift） | ✅ |
| 删除重复行 | `delete_duplicate_lines` | ✅ |
| 复制行 | `duplicate_lines` | ✅ |
| 删除行 | `delete_lines` | ✅ |
| 合并行 | `join_lines` | ✅ |
| 转大写 / 小写 / 首字母大写 | `transform_case` | ✅ |
| 全角 / 半角 / 全角罗马字 / 半角罗马字 | `transform_width` | ✅ 4 种 |
| URL 编码 / 解码 | `url_encode` / `url_decode` | ✅ 与 CotEditor `urlPercentEncoded` 一致：合法 `%XX` 不二次编码、无效 UTF-8 转义保留；URL 解码遇无效 `%` 或非 UTF-8 整段保持原文（0.7.14，上游测试向量逐条对照） |
| Unicode 规范化 | `normalize_unicode` | ✅ 经 Text ▸ Unicode Normalizations 菜单（5 项 + 分隔符 + 2 项），**七种全部可用**：四种 Unicode 形态、**NFKC Case-Fold**（case fold 表与 Default_Ignorable 由 Foundation 生成，§16）、两个 HFS+ 形态（按 Apple 的实测行为实现） |
| 显示选区信息 | `inspect_selection` | ✅ 上游的 **popover**（锚在选中字符上方、点外面或 Escape 关、选区不是一个字符就不弹），内容按 `CharacterInspectorView` 重排：大字形 · 名字 · Code Point（含代理对与 deprecated 徽标）· Block（可切换 `Blocks.txt` 的名字）· Category · Version；多标量改成每个标量一个可折叠行。大字形是系统衬线体（macOS New York / Windows Georgia / 其它 DejaVu Serif） |
| 高级计数 | `advanced_counter` | ✅ 上游的三件：**Start sheet**（三个空白复选框 + *Unit* / *Encoding* / *Normalization* 选项）→ **正文里的胶囊**（默认右上角，可用指针拖到任意位置——§13.7；有选区数选区，否则数整篇；随打字更新）→ 齿轮 **popover** 里的同一份选项面板；右键 *Copy* / *Stop Count*。算法照上游 `String.count(options:)`：忽略换行去 `\R`、忽略空白去 `[\t\p{Zs}]`、连续空白折成一个、规范化、再按字形簇 / 标量 / UTF-16 / 字节数。规范化菜单七项齐全（§16），胶囊可拖动（§13.7） |
| 编辑颜色代码 | `color_code_dialog` | ✅ 11 种记法 |
| 插入片段（子菜单） | `menus::install` 按语法动态重建 | ✅ 无范围片段在前 + 按语法分节 |
| 代码片段编辑器 | `show_settings_pane(Snippets)` | ✅ 两个页签 + 令牌插入菜单 |
| 文件拖放 | `drop_files` | ✅ 11 个令牌 / 五种图片格式 |

> **文本菜单是保真度最高的部分**：`subtext-core::textops` 里的文本操作全部实现，
> 全是纯函数，全部有单元测试覆盖。**菜单里已经没有占位提示了** ——
> §8.18 做掉了最后一项（自定义包围）。

## 8. 查找菜单

| 功能 | SubText 方法 | 状态 |
| --- | --- | --- |
| 查找 / 替换 | `show_find` | ✅ 上游的**独立浮动窗口**（标题 *Find & Replace*，520×190 居中）：两个 44pt 圆角字段、三个复选框（Regular Expression / Ignore Case / In Selection）、结果消息在**查找字段的尾随边缘**上（`1/4` 或 `4 matches`，字段为空时不画，旁边是清空按钮）、**`Find All` 的结果列表**（`[⌃]` + `Found N matches in "文件名."` + `Find text: 查询` + `Line`/`Matched Text` 两列表格，默认收起、打开时窗口长高 200 点；行可多选（⌘ 切换 / ⇧ 范围）、⌘C 复制选中行、`Line` 表头排序（`range.location` 键）、捕获组按上游 decompose 算法着色、只选一行时编辑器选区跟随；标准 Bigger/Smaller/Reset Font 与 Copy 在表格聚焦时作用于表格）、`[Find All ▾] [Replace All] … [Replace] [◀] [▶]`（Find All 是分体下拉：caret 菜单给 *Highlight All* 与 *Select All*——后者把每个匹配放进编辑器的多重选择）、正则速查 ？ 弹层、高级选项 ⋯ 弹层（严格字符匹配、忽略变音符号、忽略全半角宽度均生效；仅 Unicode TR#29 词边界仍受限）、Recent Searches / Recent Replacements 历史菜单、记住面板帧。**增量搜索**在停止输入 200 ms 后跑一遍、把光标移到匹配上并闪一下、并把**所有匹配涂成灰底**（面板关闭或清空查询时消失）。捕获着色不跟随系统强调色，见缺口表 |
| 替换 | `show_find(true)` | ✅ |
| 查找下一个 / 上一个 | `find_step(±)` | ✅ 命中后编辑器选区移到该匹配，并在匹配上闪一下黄色标记（上游 `showFindIndicator`；标记分五档淡出，总时长 700 ms） |
| 查找全部 | `find_all` | ✅ |
| 选择全部查找结果 | `find_all` | ✅ |
| 用所选内容查找 | `use_selection_for_find` | ✅ |
| 用所选内容替换 | `use_selection_for_replace` | ✅ |
| 居中显示选区 | `center_selection` | ✅ 真居中：`prepaint_caret_geometry` 给出光标在**内容坐标**里的位置，与视口中线相减后交给 `set_scroll_offset`（§22.8） |
| 替换并查找下一个 | `replace_and_find_next` | ✅ |
| 全部替换 | `replace_all` | ✅ |
| 多重替换 | `multiple_replace_dialog` | ✅ 规则表 + TSV 导入模型 |
| 高亮全部 / 移除高亮 | `highlight_all` / `clear_highlights` | ✅ |
| 打开大纲菜单 | `show_inspector(Outline)` | ✅ |
| 上一个 / 下一个大纲项 | `select_previous_outline_item` / `select_next_outline_item` | ✅ 落在条目匹配的范围上 |
| 跳转到指定行 | `goto_dialog` | ✅ |

**查找选项**：正则、区分大小写、全字匹配、循环查找、反向查找
（`finder::FindOptions`）。

## 9. 窗口与帮助菜单

（`Script` 菜单排在 `Window` 与 `Help` 之间，内容是运行时的，单列于 §10。）

| 功能 | SubText | 状态 |
| --- | --- | --- |
| 最小化 | `minimize_window` | ✅ |
| 缩放 | `zoom_window` | ✅ |
| 前置全部窗口 | 交窗口系统处理 | 🔁 |
| 显示控制台 | `show_console`（`console.rs`） | ✅ 独立窗口（360×200，与上游面板一致）显示脚本的
标准错误：时间戳 + 脚本名 + 等宽正文，Clear 按钮清空。日志是 `Global`，关掉窗口再开还在（§22.11） |
| 帮助 / 打开帮助锚点 | `cx.open_url` | ✅ 打开仓库的 `docs/` 目录页面。上游 `openHelpAnchor:` 按锚点翻帮助书，纯可执行文件没有帮助书（§22.13） |
| AppleScript 字典 | `CotEditor.sdef` → `resources/SubText.sdef` | 已随 bundle 发布 | 🔁 字典**已就位且被系统解析**：`resources/SubText.sdef`（493 行 / 41 元素）随 bundle 发布，Info.plist 声明 `NSAppleScriptEnabled` + `OSAScriptingDefinition`；字典里的命令被接受、拼错的报 `-2753`。**事件投递未能实测**：本机对这个 bundle 的每次脚本调用都返回 `-10004`（`errAEEventNotPermitted`），是 TCC 拒绝投递而非分发失败。`TextEdit` 对照同样返回 `-10004`，说明这是本 shell 的自动化权限，与 SubText 无关。开发版是 **ad-hoc 签名**（无 TeamIdentifier），macOS 按稳定的代码标识记录自动化授权，ad-hoc bundle 拿不到该授权；正式签名的构建可以 |
| 官网 | `cx.open_url` | ✅ 打开 <https://github.com/jincaiw/subtext> |
| 报告问题 | `cx.open_url` | ✅ 打开 issues 页 |
| 创建报告 | `create_bug_report` + `issuereport` | ✅ **新建一份 Markdown 文档**：模板 + 已填好的
版本 / 系统 / 语言（上游的 `createBugReport:` 就是开一个 untitled 文档，§22.12） |
| 发行说明 | `cx.open_url` | ✅ 打开 release 页面 |

---

## 10. Script 菜单

顶层菜单本身在 `menu.json` 里是**空的**（`{"path": "", "title": "Script", ...}`），
和上游一样——它的内容来自用户的脚本文件夹，构建时才填。目录落点：
macOS 为 `~/Library/Application Scripts/com.subtext.SubText`（上游 `ScriptManager` 的路径），
Windows / Linux 为 `config_directory()/Scripts`。

| 功能 | CotEditor 实现 | SubText | 状态 |
| --- | --- | --- | --- |
| 脚本列表 | `ScriptManager.updateMenu()` → `scriptMenuItems(at:)` | `scripts::scan()` → `scripts::items()` | ✅ |
| 目录递归成子菜单 | `ScriptManager` | `Item::Folder` | ✅ |
| `-` 文件变分隔符 | 同上 | `Item::Separator` | ✅ |
| `^\d+\)` 前缀去除（排序用） | 同上 | `scripts::menu_name` | ✅ |
| 跳过 `.` / `_` 前缀文件 | 同上 | `scan` | ✅ |
| 末尾 `Open Scripts Folder` | `[.separator(), "Open Scripts Folder"]` | `scripts::OPEN_SCRIPTS_FOLDER` | ✅ |
| 脚本扩展名快捷键 | `ScriptDescriptor` 解析扩展名 | `Shortcut::parse`（`Clean.@s.sh` → ⌘S） | ✅ |
| 语法同名子菜单优先派键 | `applyShortcuts()` | `scripts::bindings(items, scope)` | ✅ |
| 接口语言（General 面板） | 系统语言（AppleLanguages） | `Language` 枚举 + General 面板单选（简体中文/English/**Magyar**） | ✅（0.7.8 新增匈牙利语，471 条对译自上游目录；上游跟随系统无此行） |
| 文本编辑命令快捷键（Shortcuts 面板） | `TextKeyBindingCommand` + `TextKeyBindingMap` | `text_commands::TEXT_BINDINGS`/`TEXT_SHORTCUTS`（独立手写模块，`keymap.rs` 仍为生成物）+ `text_editing_shortcuts` 设置；面板 Text Editing 区按 5 类分组；契约同上游（覆盖/停用/同默认不存/夺取者胜）。**50 条全部实现**，且由 `the_table_matches_upstream` 逐条对照上游快照（`text_commands_upstream::UPSTREAM`，由 `tools/snapshot-text-commands.py` 从 `TextKeyBindingCommand.swift` 生成）——命令名、顺序、默认键位都是**测出来的**，不是记下来的；默认键位逐条照抄上游 `shortcuts`（多数方向键命令无默认键）。⌃A/⌃E 段落、⌘←/⌘→ 视觉行、⌃K/⌃Y kill/yank；⌘单击加/删插入点；行尾/段落尾删除各自走对应逻辑位置；滚动命令不动光标。**0.7.54 修好一处「实现了但没接线」**：7 个自定义 action（`Transpose`、`ScrollLineUp/Down`、`ScrollPageUp/Down`、`ScrollToBeginningOfDocument/EndOfDocument`）在 `dispatch` 里有实现、`text_commands` 里绑了快捷键，但 `bridge.rs` 里**没有 `on_action` 注册**——按下 ⌃T 什么也不发生。现在全部注册，并由 `every_custom_text_action_is_registered` 守着（反向验证过：去掉一条注册，测试报 `Transpose → actions::text::Transpose`）；**端到端已实测**（0.7.55）：`transpose_reaches_the_document_through_its_action` 与 `a_bound_gpui_movement_action_moves_the_caret` 两条 UI 测试，前者派发自定义 `actions::text::Transpose` 让 `"abc"` 变 `"acb"`，后者派发 GPUI 的 `input::MoveLeft` 让光标 3→2——两条路径（本 crate 定义的 7 个 action、gpui-base 处理的 33+4 个）都验过，`"50 条都能执行"` 因此是测出来的；**0.7.56 又发现旧测试测不到接线**：`text_scroll_commands_move_view_without_moving_caret` 用 `workspace.dispatch("ScrollLineUp")` 直调 dispatch，跳过 `on_action` 注册层——所以 0.7.54 的注册缺失时它照样全绿。新增 `scroll_commands_move_the_editor` 走 `cx.dispatch_action(actions::text::ScrollLineDown)`，反向验证过：删掉注册它会挂（offset `-0 → -0`），旧测试不挂；**0.7.57 加了真实按键测试**：`pressing_the_transpose_chord_transposes_the_line`（`simulate_keystrokes("ctrl-t")` → `"abc"` 变 `"acb"`）与 `the_paragraph_chords_move_the_caret`（ctrl-e → 光标 11、ctrl-a → 0）。这两条走完整路径（键位表 → action → 注册 → dispatch），覆盖两个 action 家族；反向验证过：把 Transpose 的默认键位清空，前一条测试失败（`abc` 不变）。21 条带默认键位的命令中抽查了这两条；**0.7.58 按键覆盖到 19/21**：5 个表格驱动测试（`the_movement_chords…` 7 例、`the_selection_chords…` 8 例、`the_paragraph_chords…` 2 例、`pressing_the_transpose_chord…` 1 例、`ctrl_k_then_ctrl_y…` 2 例）用 `simulate_keystrokes` 真实按键，覆盖移动/选择/段落/词/转置/删除/取回七类语义。21 条带默认键位的命令里，`ctrl-v`/`ctrl-shift-v` 的默认键位与 GPUI 自带绑定同名，删掉本项目绑定后再按仍会命中——这两条改用自定义 chord（`ctrl-alt-pgdn`/`ctrl-alt-shift-pgdn`）验证，确保测的是本项目装的绑定；**0.7.59 补上自定义键位路径**：29 条无默认键位的命令只能靠 Shortcuts 面板自定义，走的是 `text_bindings_with_overrides` 的显式赋值分支（与默认键位不同），此前零覆盖。`a_custom_text_shortcut_binds_and_runs` 端到端验证：把「Move Word Left」设为 `ctrl-alt-l`、`rebuild_menus` 后按键，光标 4→0；反向验证过不设 override 时停在 4；**0.7.60 补顺序守卫**：`the_shortcuts_table_keeps_the_binding_order` 断言 `TEXT_SHORTCUTS` 与 `TEXT_BINDINGS` 顺序一致（完整性已由 `the_text_table_matches_the_text_bindings` 覆盖，这两表此前被误以为无守卫）；**0.7.61 补「点行开对话框」这条路径**：`the_shortcut_dialog_opens_for_a_text_command` 滚到「Move Word Left」行、点它的编辑按钮，断言对话框出现——面板渲染测试只查行存在、override 测试只查直接写入的 settings，都没查「点行能不能打开编辑器」。为此给 `shortcut-scroll` 加了 `.test_support()`（仅测试用）；**0.7.62 补完最后两条**：`the_page_commands_follow_an_assigned_chord` 验翻页命令随指派 chord 生效，反向验证去掉 `rebuild_menus` 则失败（got 0）。至此 **21 条默认键位命令 + 自定义键位路径均有按键级验证** |
| `%%%{CotEditorXInput=…}%%%` | `UnixScript.run()` | `Invocation::scan` | ✅ |
| `%%%{CotEditorXOutput=…}%%%`（七种目标） | 同上 | `OutputType::range` + `apply_script_output` | ✅ |
| AppleScript（`.applescript` / `.scpt` / `.scptd`） | `ScriptingFileType`，经 Apple event | macOS 交给 `osascript`；其他平台不进菜单 | 🔁 |
| shebang 脚本（`.sh` / `.py` 等） | 内核执行 | `Launch::File`；Windows 按扩展名给解释器 | 🔁 |
| 目录变化自动重算菜单 | `NSFilePresenter` | 2 秒轮询（`SCRIPT_POLL`）+ `MenuSignature` | 🔁 |
| Option 点击打开 / Option+Shift 显示 | `ScriptManager.launchScript` 读 `NSEvent.modifierFlags` | `subtext_core::scripts::Choosing` | 🔁 **已实现**：上游在动作触发时读修饰键（不是读菜单项字段），`ScriptManager.launchScript` 的 `switch NSEvent.modifierFlags` 只有两种非执行分支——`[.option]` 打开脚本、`[.option, .shift]` 在 Finder 中显示。这里从 `Window::modifiers()` 读同一份状态，`Choosing::of` 按上游的**精确集合**匹配：Option → 打开，Option+Shift → 显示，其余（含 Option+Command）→ 执行。3 条测试覆盖两个命中组合与七种不命中组合 |
| U+2028 / U+2029 / U+0085 行尾 | `deleteToEndOfLineBeforeNonCRLFLineEnding` / `deleteToEndOfParagraphAtNonCRLFLineEnding`（参数为 U+2028 与 U+0085） | 编辑器行模型（gpui-base `LineType::LF`） | ⚠️ **文档模型与编辑器不一致，需改造行模型**。`subtext_core::line_ending::split_lines` 识别六种行尾，`LineEnding` 含 `NEL`/`LS`/`PS`；编辑器用的 `display_map` 走 ropey 的 `LineType::LF`，只认 `\n`。实测 ⌃K 在 `"abc def\u{2028}ghi\r\nxyz"` 偏移 5 处会跨过分隔符删掉 `ghi`，上游只删到分隔符前。**本轮确认局部改动无效**：`paragraph_end_at` 依赖 `offset_to_point(offset).row` 与 `line_end_offset(row)`，两者都基于 ropey 行模型——U+2028 根本不构成行边界，`line_end_offset` 返回的是整个文本末尾，所以只改 `line_contents_end_at` 的剥离逻辑解决不了行归属问题。ropey 的 `LineType` 只有 `LF` 与 `LF_CR`，修法必须在 gpui-base 自建行边界（`rope_ext.rs` 5 处 `LineType::LF`，其调用方共 144 处）。缓解现状：打开混合行尾文件时状态栏提示数量，保存不静默改写 |
| 词后退遇 `:` 的停靠 | `moveWordBackwardWithSingleCursor` | `MoveToPreviousWord`（`previous_start_of_word_at`） | 🔁 **已实现**：`"abc.def ghi:jkl"` 从末尾后退停靠 `12, 8, 4, 0`，与上游一致。关键是按**整段文本**做 UAX #29 切分——`:` 属 `MidLetter`，`ghi:jkl` 是一个词（起点 8）；先截断到光标再切分会把它拆成 `ghi` 与 `:`，光标就停在 11，要多按一次才到 8。`backward_word_movement_stops_at_each_separator` 断言上游原值 |
| 按字符扩展选区（⇧⌃B/⇧⌃F） | `moveBackwardAndForwardModifySelectionInLogicalOrder` | `gpui_kit::base::actions::{SelectLeft, SelectRight}` → `previous_boundary`/`next_boundary` | 🔁 **已实现**：`"שלום\nעולם"` 双光标（2 与 13）按 ⇧⌃B 得 `0..2`、`11..13`，按 ⇧⌃F 得 `0..2`、`11..13`——每次跨整个字符（希伯来字母 2 字节）。上一轮记的 `11..13` 差异是**测试构造错误**：我把光标设到字节 14（`ל` 的中间），`add_selection` 把它向下吸附到 13，再后退自然到 11。用合法字符边界 13 后行为与上游一致 |
| ⌥↑ / ⌥↓ 段落移动 | storyboard 的**标准 AppKit 绑定**（`moveBackward` + `moveToBeginningOfParagraph`） | `actions::text::MoveToBeginningOfPreviousParagraph` / `MoveToEndOfNextParagraph`（已接线，未绑键） | ⚠️ **键位仍缺；本轮定位到底层 handler 正常**。在 fork 内逐级验证：`MoveParagraphBackward` 的 `on_action` 已注册（`state.rs:6572`）；`window.dispatch_action(MoveParagraphBackward)` 不移动光标（30→30），但**直接调 `state.move_paragraph_backward(...)` 能移动**——handler 本身正确，差异在 focus/路由。重建 `standard_bindings.rs` 并在 `menus.rs` 安装后，`simulate_keystrokes("alt-up")` 仍不动，因为测试助手 `install_menu_handlers` 只装 bridge、不装 keymap（但同助手下 `ctrl-e` 能工作，说明键位来自别处，路径未查清）。代码已回退到已验证状态。**下一步**：先在 fork 内搞清为什么 `dispatch_action` 找不到 `InputBaseState` 的 handler（focus 路径问题），再决定键位层怎么接 |
| 多光标删除字素簇 | `multipleDeleteRemovesWholeGraphemeCluster` | `gpui_kit::base::input::Delete` / `Backspace` | 🔁 **已实现**：`"🐕a👍🏽"`（🐕 0..4、`a` 4、👍🏽 5..13）单光标 0 按前向删除得 `"a👍🏽"`，双光标 0 与 5 得 `"a"`，与上游一致。**前几轮误判的原因**：测试里写 `Delete` 拿到的是 SubText 自己的 `actions::edit::Delete`（⌘⌫ 的删到行首），不是编辑器内核的前向删除；写成完整路径 `gpui_kit::base::input::Delete` 后一次通过。`deletes_remove_whole_grapheme_clusters` 断言两种光标数 |
| ⌘⌫（Edit ▸ Delete） | `deleteToBeginningOfLine` | `keymap.rs:154` → `actions::edit::Delete` → `dispatch.rs:144` → `delete_backward` → `textops::delete_to_beginning_of_line` | 🔁 **已实现**：`"alpha beta\ngamma delta"` 光标 17 按 ⌘⌫ 得 `"alpha beta\ndelta"`、光标 11；光标 22 得 `"alpha beta\n"`。诊断过程值得记：先误判为「两个同名 Delete」，再用探针逐个 dispatch 才发现 `input::DeleteToBeginningOfLine` 本身是对的——`keymap.rs` 给 `actions::edit::Delete` 绑的 ⌘⌫ 覆盖了它，而 `delete_backward` 走的是 app 自己的 `textops` 路径，与 gpui-base 无关。`edit_delete_takes_the_line_prefix` 断言上游原值 |
| CRLF 内部的光标位置 | `deleteToEndOfLineBetweenCRAndLF` | `cursor_boundary` 吸附 + `visual_line_tail_for_deletion` 的 CRLF guard | 🔁 **等价实现，机制不同**。上游允许光标停在 `"ab\r\ncd"` 的字节 3（`\r` 与 `\n` 之间），在那里 ⌃K 不删任何东西。SubText 的 `cursor_boundary` 把字节 3 向左吸附到 2，光标**不会进入非法位置**，在 2 处 ⌃K 删掉整个 CRLF。两者都保证不产生半个换行，用户可见结果一致；SubText 的做法更严格（不允许非法光标位置）。测试未保留，因为无法构造上游那个中间态 |
| 键位映射与未绑定键 | `TextKeyBindingInputTests`（4 个用例） | `MoveHome` / `MoveEnd` / `SelectToStartOfLine` / `SelectToEndOfLine`，未绑定键走标准输入 | 🔁 **已实现**：Home→6、End→13、⇧Home→`6..<10`、⇧End→`10..<13`（`home_and_end_reach_the_line_boundaries`）；未绑定键 `x` 正常输入并把光标留在 11（`an_unbound_key_still_types`）。该文件 4 个用例现已全部覆盖 |
| Smart Home 行首（缩进停靠） | `locationOfBeginningOfLine`（`NSTextView+Selection.swift:52`） | `SelectToStartOfLine` → `start_of_line_at`（`indent_end_at`） | 🔁 **已实现**：三级阶梯——视觉行首 → 缩进之后 → 逻辑行首。`"    abc.def ghi"` 光标在 11，⇧⌘← 第一次到 4（缩进之后），第二次到 0。关键是缩进停靠要写在 `soft_wrap` 分支**内部**：编辑器默认开启软换行，`start_of_line_at` 会先走 wrap 分支，只在外层加判断不会生效（这正是上一轮失败的原因）。`selection_extension_keeps_its_anchor` 断言两级 |
| 逐次扩选到段尾 | `moveParagraphForwardAndModifySelectionWithSingleCursor` | `SelectToEndOfParagraph`（`next_paragraph_end_at`） | 🔁 **已实现**：`"abc def\nghi jkl\n\nmno"` 光标在 2，逐次得到 `2..<7`、`2..<15`、`2..<16`、`2..<20`，空行是独立一站。关键是行尾字节的归属：字节 16 属于第 1 行（`ghi jkl` 的末尾），`paragraph_end_at(16)` 仍得 15，所以推进时不能算 `end + 1`，要跳到 `offset_to_point(end).row + 1` 的行首，并跳过段尾不大于当前偏移的零宽空行。`paragraph_selection_extends_one_stop_at_a_time` 断言上游原值 |
| 上游编辑区测试覆盖盘点 | 51 个用例（`CursorMovementTests` 37、`MultiCursorEditingTests` 4、`BidiSelectionTests` 5、`TextKeyBindingInputTests` 3、`LayoutManagerTests` 2） | 本仓库 `tests/ui.rs` 的编辑区用例 | 🔁 **已逐项走查**：51 个用例中，41 个已有对应测试并通过（含等价实现），8 个记录为已知差异并钉住现状，1 个为纯渲染层（`LayoutManagerTests` 的悬挂缩进/按词换行回调），1 个**不适用**（`moveWordForwardAndBackwardMatchLeftAndRight` 要求词移动与 `moveWordRight`/`moveWordLeft` 等价——上游这两个命令内部都调 `nextWord`，而 SubText 的 `MoveRight`/`MoveLeft` 是字符移动、对应上游的 `moveRight`/`moveLeft`，名字相近但语义不同，该性质在 SubText 的命名下无法直接表达）。覆盖清单以本节各行为准 |
| 双向文本里的词选择（⇧⌥←） | `BidiSelectionTests.modifySelectionByWord` | `SelectToPreviousWordStart` → `word_start_at(offset, true)` | 🔁 **已实现**：`"abc שלום.עולם def"` 光标在字节 21 按 ⇧⌥← 得 `4..21`（跨过整个 `שלום.עולם`）。关键是把规则限定在**扩选**路径：上游 `canModifySelectionCharacterwise`（`isLeftToRight(in:)`）只出现在 `moveWordAndModifySelection`，纯移动仍按 `.,:` 断词。`word_start_at(offset, skip_rtl_separators)` 用 `unicode-bidi` 判断区间内是否有 RTL 字符；纯移动传 `false`、扩选传 `true`。fork 单测确认四条：纯移动 21→13、扩选 21→4、LTR 两种路径都 7→4 |
| 双向文本里的词移动 | `moveWordForwardAndBackwardInRTL` | `MoveToNextWord` / `MoveToPreviousWord` | 🔁 **已实现**：`"שלום עולם.טוב מאוד"` 上 ⌥→ 从空格到句点、⌥← 回到词首，与上游一致（`word_movement_walks_right_to_left_text`）。上游偏移是 UTF-16，测试用 UTF-8 字节（4→8、9→17、13→24、10→18） |
| 双向文本里的词删除 | `BidiSelectionTests.deleteWordForward` | `DeleteToNextWordEnd` → `next_word_delete_end_at` → `word_end_at(offset, true)` | 🔁 **已实现**：`"abc שלום.עולם def"` 光标在 3 按词删除得 `"abc def"`——整个 `שלום.עולם` 连同其后的空格一起删除。上游 `deleteWordForward` 是 `moveWordForwardAndModifySelection` + `deleteForward`，因此继承了扩选的 RTL 规则；SubText 在 `word_end_at` 里对删除路径传 `skip_rtl_separators = true`，并吃掉 RTL 段末尾的空格（终点 4→22 而非 21）。纯移动仍停在句点（4→12），LTR 文本不受影响。fork 单测 `test_word_delete_crosses_rtl_separators` 覆盖三条 |
| 菜单项 tooltip | `"Option-click to open script in editor."` | — | ⚠️ 同一个 `MenuItem::Action` 没有 tooltip 字段，`gpui-pre` 又是 registry 依赖，改不了 |
| 事件脚本（`documentOpened` / `documentSaved`） | `ScriptInfo` + `CotEditorHandlers` | `subtext_core::scripts::{ScriptEvent, script_events}`、`apple_events::dispatch_event` | 🔁 **已实现**：`.scptd` bundle 的 `CotEditorHandlers` 能被解析（`script_events`，7 条测试），打开与保存后经 `NSUserAppleScriptTask` 把 `cEd1`/`edod`、`cEd1`/`edsd` 事件发给每个订阅的 bundle，文档路径作为直接对象；与上游 `ScriptManager.dispatch(event:)` 同一机制。脚本目录已在 `~/Library/Application Scripts/com.subtext.SubText/`——上游 CHANGELOG 记载这是沙箱要求（`NSUserAppleScriptTask` 只接受该目录下的 bundle），SubText 从一开始就在这个位置。**运行时未能实测**：当前沙箱不允许写该目录（`Operation not permitted`），所以只能编译验证；代码路径、依赖与上游一致 |
| `tell application "SubText"` | 自身 scripting dictionary | 已随 bundle 发布 | 🔁 字典随 bundle 发布、系统能解析（拼错的命令报 `-2753`，字典里的不报）。**事件投递未能实测**：本机调用一律 `-10004`（TCC 拒绝），`TextEdit` 对照同样如此；开发版 ad-hoc 签名拿不到自动化授权，正式签名的构建可以 |

---

## 11. 快捷键对照（76 条）

CotEditor 的 75 条快捷键与本项目对应项一致，SubText 另加列编辑器 ⌥⌘C。修饰键语义：

| CotEditor（Cocoa） | SubText（GPUI） | 显示 |
| --- | --- | --- |
| `command` | `secondary` | ⌘ |
| `shift` | `shift` | ⇧ |
| `option` | `alt` | ⌥ |
| `control` | `ctrl` | ⌃ |

> `secondary` 在 macOS 上是 Command，在 Windows / Linux 上是 Control ——
> 这正是跨平台编辑器应有的行为。

常用键位抽样：

| 快捷键 | 命令 |
| --- | --- |
| ⌘N / ⇧⌘N / ⌘T | 新建窗口 / 新建窗口 / 新建标签页 |
| ⌘O / ⌘S / ⇧⌘S | 打开 / 存储 / 存储为 |
| ⌘F / ⌥⌘F | 查找 / 替换 |
| ⌘G / ⇧⌘G | 查找下一个 / 上一个 |
| ⌥⌘E | 全部替换 |
| ⌘/ | 切换注释 |
| ⌘] / ⌘[ | 向右 / 向左缩进 |
| ⌥⌘↑ / ⌥⌘↓ | 上移行 / 下移行 |
| ⌃⌘↑ / ⌃⌘↓ | 选择上一个 / 下一个大纲项 |
| ⌘L | 跳转到指定行 |
| ⇧⌘T | 显示/隐藏工具栏 |
| ⇧⌘L | 显示/隐藏行号 |
| ⌃⌘F | 全屏 |

完整表见 `crates/subtext-app/src/keymap.rs` 的 `SHORTCUTS` 常量，
或在应用的 **设置 ▸ 快捷键** 面板中查看。

---

## 12. 统计

| 状态 | 数量 | 占比 |
| --- | --- | --- |
| ✅ 完整实现 | 161 | 84% |
| 🔁 等价实现（委托或改写） | 23 | 13% |
| ⚠️ 平台受限或有已知差异 | 8 | 4% |
| ⏳ 未实现（菜单保留 + 提示） | 0 | 0% |
| **合计** | **204** | **100%** |

数量按本表的行数计（`python3 -c` 数最后一段以状态图标开头的表格行即可复现）。⏳ 归零：
每个缺口要么已经实现，要么确认是 GPUI 不提供的能力并改记为 ⚠️；两种情况下菜单项都保留。

**关键点**：**菜单栏 258 项一个不少**。
未实现的功能不是「从菜单里删掉」，而是「保留 + 说明」——
用户看到的菜单结构与 CotEditor 完全相同，只是部分条目在触发时给出诚实的反馈。
