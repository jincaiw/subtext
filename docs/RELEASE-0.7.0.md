# SubText 0.7.0 — 发布说明

SubText 是用 GPUI Kit 重写的跨平台纯文本编辑器，**以 CotEditor 7.2.0 为规格**。

## 主要变化（相对 0.6.x）

- 升级到 **gpui-kit 0.11.0**（gpui-pre 0.3.14）。
- 语法/高亮/大纲查询同步到 **CotEditor 7.2.0**（26 个语法包、13 语言查询）；新增 C#/PHP 语法与查询。
- 菜单与快捷键与 7.2.0 逐条对齐（258 条菜单记录、206 条快捷键），并支持**命令快捷键自定义**。
- 设置面板 9/9 与 7.2.0 对齐；新增：
  - **设置导入/导出**（General 面板，可移植 JSON）。
  - **Highlight instances of selected text**（选中文本全部实例高亮）。
  - **Current line: Change background color** 生效。
  - **保存时自动去除行尾空白**（含仅空白行）。
  - **Appearance System/Light/Dark** 生效（组件主题模式）。
  - **注释插入选项**（Insert after indent / Add a space）生效，默认对齐 CE。
  - **Reopen windows from last session**（会话恢复）。
  - **Enable Auto Save with Versions**（去抖原地保存）。
  - **文档被其他程序修改**（Keep / Update / Ask）保存时处理。
  - **启动行为三选项**（Create New / Show Open Dialog / Do Nothing），支持零文档窗口。
  - **按语法 Mode**（字体/缩进/补全，Mode 面板模式列表）。
  - **打开时检测缩进**（按文档推断，空格取缩进宽度 gcd）。
  - **Highlight braces**、**Auto indent** 开关生效。
  - **行尾不一致提示**受 General 开关控制（状态栏提示）。
  - **内嵌语言高亮**（tree-sitter injections）：HTML `<script>`/`<style>`、PHP（含 combined）、
    Makefile 配方、Rust 宏体按子语言着色。
  - **Open documents in tabs: Never**：再打开文档进新窗口。
  - **rmate 远程编辑**：接收远程文件并打开，保存写回远程主机。

## 测试

- `tools/check.sh --full`：fmt + 全量单测 + **72 条 UI 测试** + clippy + 第三方声明，
  并含 `subtext-core` 的 **Linux / Windows 交叉编译检查**。

## 平台状态

- **macOS**：本机实测，发布 `.app` / `.zip`（ad-hoc 签名，可本地运行）。
- **Linux / Windows**：仅对纯逻辑 crate 做 `cfg` 交叉编译检查；**运行未经实测**，不宣称支持。
- DMG 需 `hdiutil`，受限环境会优雅跳过（`SUBTEXT_REQUIRE_DMG=1` 可强制）。

## 已知限制（受 gpui 编辑器内核能力约束）

- Link URL 点击、拼写/替换类开关、原生窗口外观强制、page guide、hanging indent 自定义宽度
  （开关已映射到 Same/None，宽度无法设置）、
  其它标签页模式（Always/Respect/Automatically 现走标签页）：需上游 gpui-kit 能力。
- macOS 专属：iCloud 文档、rMate/SSH、Services、AppleScript 等按项目非目标处理。

## 产物

- `dist/SubText.app`
- `dist/SubText-0.7.0-arm64.zip`（arm64）
