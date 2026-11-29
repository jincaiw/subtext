# GPUI Kit 0.11 升级评估

> 评估对象：`gpui-kit` 0.8.1 → 0.11.0（2026-11-23 发布）。
> 中间跨 0.9.0 / 0.9.1 / 0.10.0 三个版本。
> 评估方式：在本仓直接换版本号真编译，`tools/check.sh` 全量验证。
> 复现命令见 §6。

---

## 1. 结论

1. **该升，一步到 0.11.0。** 0.9–0.11 的收益几乎全落在编辑器与组件本体（光标 / IME /
   软件键盘、大文档软换行、Diff、Markdown、DataTable、Tabs、Menu），正是这个项目的卖点。
2. **成本很小，只有两处编译断点**：
   - `gpui_kit::http_client::github` 被移除（Zed 的 `gpui-pre-http-client` 0.3.14 不再带
     `github` 模块），更新检查器改为自带一个最小实现；
   - `WindowBounds::centered` 多了 `Option<DisplayId>` 首参，6 个调用点补 `None`。
   其余 3 万行 UI 代码零改动。
3. **工具链不动。** 0.11.0 的 `gpui-pre` 0.3.14 在既有的 1.99.1 上编译通过，`channel`
   不需要改。
4. **实测全绿**：`tools/check.sh`（fmt + workspace 测试 + 49 条 UI 测试 + clippy +
   第三方声明）通过。

---

## 2. 版本与实测

| `gpui-kit` | 发布 | 绑定的 `gpui-pre` | `gpui-fast` | 结果 |
| --- | --- | --- | --- | --- |
| **0.8.1**（当前） | 10-26 | =0.3.10 | 0.1.12 | 现状 |
| 0.9.0 | 11-02 | =0.3.11 | 0.1.13 | — |
| 0.9.1 | 11-09 | =0.3.12 | 0.1.14 | — |
| 0.10.0 | 11-16 | =0.3.12 | 0.1.16 | — |
| **0.11.0** | 11-23 | =0.3.14 | 0.1.19 | 本仓 2 类错误，已修 |

`gpui-kit` 自身的依赖里，0.11.0 还把内部的 `chrono` 换成了 `jiff 1.0`（用于
Calendar / DatePicker / TimeField）。本仓不直接依赖 `chrono`，自己的 `jiff` 直依赖仍是
`0.2`（与组件内部的 `1.0` 并存，互不影响）。

> 注意 `version = "0.8.1"` 是 caret。这次直接写 `version = "0.11.0"`，解析到的就是
> 0.11.0；若要精确停留需写 `=0.11.0`。

---

## 3. 必要性：0.9–0.11 给了什么

只列与本仓有关的。Shell runtime、WebView、syntect / tree-sitter 高亮这些大件对本仓仍是
无关项（高亮走 `.cotsyntax`，没有 WebView 需求）。

### 3.1 0.9.0 / 0.9.1

| 变更 | 对本仓的意义 |
| --- | --- |
| 输入编辑事件 `InputEditsEvent`、主题可配的光标闪烁 `Theme::cursor_blink` | 编辑器光标手感可对齐 CotEditor |
| 原生触控选择、`set_selected_text_range` | 选区与平台 / IME 交互更正确 |
| 编辑器 / Diff 的 gutter 与 overview ruler 装饰 | 长期可用（行号槽的状态色） |
| 大文档 / 非 ASCII 软换行提速、光标在 reflow 与高度变化时的可见性、滚动条到达末尾 | **直接命中纯文本编辑器的核心场景** |
| Table / DataTable / Menu / VirtualList 的一批修复 | 查找结果表、检查器表格、菜单 |

### 3.2 0.10.0

| 变更 | 对本仓的意义 |
| --- | --- |
| 按字素簇移动光标与删除、长粘贴后露出光标、保留 IME 预编辑 | 与 CotEditor 的编辑语义更近 |
| Textarea / Input 的多处修复、`text_origin_offset` | 查找栏、替换栏、设置页输入框 |
| Select / Combobox / Command 的可选 `highlight_matches` | 命令面板 / 编码列表可按需高亮 |
| Markdown / 文本渲染的一批修复 | 帮助文案、关于页等富文本区域 |

### 3.3 0.11.0

| 变更 | 对本仓的意义 |
| --- | --- |
| 软换行提速、f64 纵向坐标与 9 位行号、文本裁剪到 gutter 一侧 | 大文件行号与折行 |
| IME 失焦结束组合、屏蔽输入脱敏、上报文档长度 | 输入正确性 |
| Ctrl+Delete 在空白与换行处停下、单行输入丢弃制表符 | 与 macOS 文本控件一致 |
| Input 的 `<input list>` 式建议、折叠 API；Editor 的 `GutterStyle` | 未来可用 |
| Dialog / Notification / Popover / Root 的遮罩与焦点修复 | 本仓对话框与弹层很密 |

**不构成升级理由的**：升级换的是**手感、正确性与组件修复**，不是本仓 `docs/PLAN.md`
里记账的具体功能缺口。

---

## 4. 成本：实测到的破坏性变更

三个中间版本的 breaking 清单逐条对照本仓后，实际需要改的只有两处。

### 4.1 `http_client::github` 被移除（必须改）

0.8.1 里的 `gpui_kit::http_client` 是 Zed 的 `gpui-pre-http-client` 的再导出，它 0.3.10
版带 `github` 模块（`GithubRelease` / `GithubReleaseAsset` / `latest_github_release`）。
0.3.14 删掉了这个模块，于是 `update.rs` 的两处 import 报 E0432：

```text
error[E0432]: unresolved import gpui_kit::http_client::github
  --> crates/subtext-app/src/update.rs:32:28
```

处理：新增 `crates/subtext-app/src/github.rs`，从旧版（Apache-2.0）收下更新检查器用到的
最小部分 —— 两个 release 类型 + `latest_github_release` + 构造请求的 `github_api_request`。
其余（`get_release_by_tag_name`、`build_asset_url`、LSP 二进制下载）本仓不用，不收。
`update.rs` 改为 `use crate::github::…`，`lib.rs` 加 `pub mod github;`。

> `http_client` 本身仍在，`AsyncBody` / `HttpClient` / `HttpRequestExt` / `RedirectPolicy`
> / `Request` 的 API 未变，所以拼装请求的写法与 `update.rs` 里现成的 `fetch_feed` 一致。

### 4.2 `WindowBounds::centered` 增加 `Option<DisplayId>` 首参（必须改）

`gpui-pre` 0.3.14 的签名变为：

```rust
pub fn centered(display_id: Option<DisplayId>, size: Size<Pixels>, cx: &App) -> Self
```

本仓 6 处调用（均在 `workspace.rs`）补一个 `None` 作为 `display_id`，语义仍是「主显示器
居中」：

```diff
- WindowBounds::centered(gpui_kit::size(px(620.), px(540.)), cx)
+ WindowBounds::centered(None, gpui_kit::size(px(620.), px(540.)), cx)
```

### 4.3 检查过但**不受影响**的 breaking 项

| 版本 | breaking | 本仓情况 |
| --- | --- | --- |
| 0.9.0 | 主题结构体改 `#[non_exhaustive]`（Theme / ThemeColor / HighlightThemeStyle / SyntaxColors …） | 无结构体字面量。`highlighter.rs` 的 `SyntaxColors` 走 serde 反序列化（`from_value`），组件 `Theme` 是 `Theme::global(cx).clone()` 后改字段，都不是字面量 → 不受影响 |
| 0.9.0 | `DisplayMap` 不再 `UnwindSafe` / `RefUnwindSafe` | 未使用 |
| 0.9.0 | `gpui-pre` 0.3.11：`Window::text_system()` 返回 `&Rc` | 只做方法调用（`resolve_font` / `ascent` / `layout_width`），Deref 后不变 → 编译通过 |
| 0.10.0 | `TextareaMode::Extras` → `TextareaExtras` | 未命名该关联类型 |
| 0.10.0 | `EditorState::text_gutter_margin()` → `text_origin_offset()` | 未使用 |
| 0.11.0 | GPUI 给每个 `Element` 加 blanket `IntoElement`，要删掉自定义 `impl IntoElement` | 全仓 0 处自定义 `impl IntoElement for`（只有 `-> impl IntoElement` 返回类型） |
| 0.11.0 | `Path` 不再泛型、`FillOptions::tolerance` 移除 | 未使用 |
| 0.11.0 | Calendar / DatePicker / TimeField 改用 jiff | 未使用这些组件 |
| 0.11.0 | `gpui-kit/x11` 成为默认 feature | 本仓用 `default-features = true`，自动包含，无需改 |

### 4.4 工具链

0.11.0 绑定的 `gpui-pre` 0.3.14 在既有 `rust-toolchain.toml` 的 1.99.1 上编译通过，
不需要抬 `channel`。`rust-toolchain.toml` 的注释已从「0.3.10 需要
`Option::map_or_default`」改为「0.3.14 以 1.99.1 验证过」。

---

## 5. 实施

| 文件 | 改动 |
| --- | --- |
| `Cargo.toml` | `gpui-kit` 0.8.1 → 0.11.0；`reqwest_client` `=0.3.10` → `=0.3.14` |
| `Cargo.lock` | 重新解析（gpui-* 全家族 0.11.0 / 0.3.14，新增 jiff 1.0、plotters、perf-event 等传递依赖） |
| `crates/subtext-app/src/github.rs` | 新增：自带的最小 GitHub Releases 客户端（见 §4.1） |
| `crates/subtext-app/src/lib.rs` | 加 `pub mod github;` |
| `crates/subtext-app/src/update.rs` | import 从 `gpui_kit::http_client::github` 改为 `crate::github` |
| `crates/subtext-app/src/workspace.rs` | 6 处 `WindowBounds::centered` 补 `None` 首参 |
| `THIRD-PARTY-NOTICES.md` | `tools/generate-notices.py` 重新生成（875 crates） |
| `skills-lock.json` + `.agents/skills` | `npx skills add longbridge/gpui-kit#v0.11.0`；仅 3 个参考文件有内容更新 |
| `rust-toolchain.toml` / `AGENTS.md` | 版本注释与技能 tag 更新 |

---

## 6. 复现

```bash
# 换版本号
sed -i '' 's/version = "0.8.1", default-features = true/version = "0.11.0", default-features = true/' Cargo.toml
sed -i '' 's/gpui-pre-reqwest-client", version = "=0.3.10"/gpui-pre-reqwest-client", version = "=0.3.14"/' Cargo.toml

# 让 cargo 用可写的 CARGO_HOME（沙箱下 ~/.cargo 只读）
export CARGO_HOME="$PWD/target/cargo-home"
cargo fetch        # 解析并下载 0.3.14 快照
cargo check --workspace --all-targets   # 会报 §4.1 的两处 import

# 按 §5 修好后，跑全量闸门
bash tools/check.sh
```

---

## 7. 验证结果

`tools/check.sh` 一次通过（退出码 0）：

- `cargo fmt --all --check`：通过；
- `cargo test --workspace --locked`：通过；
- `cargo test -p subtext-app --features ui-tests --test ui --locked`：**49 条 UI 测试全过**；
- `cargo clippy --workspace --all-targets --locked -- -D warnings`：通过（仅剩依赖
  `block 0.1.6` 的 future-incompat 提示，不是 lint 错误）；
- `python3 tools/generate-notices.py --check`：`THIRD-PARTY-NOTICES.md is current`。

平台：macOS `aarch64-apple-darwin`，工具链 1.99.1。
