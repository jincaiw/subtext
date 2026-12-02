# SubText 0.7.7 发布说明

发布日期：2026-12-02（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.7
上游基线：CotEditor 7.2.0 + main（含 7.2.1 未发布周期的 SRT/WebVTT 语法）

## 新增

- **Shortcuts 面板的文本编辑命令**（上游 `TextKeyBindingCommand`/`TextKeyBindingMap`）：
  面板新增 *Text Editing* 区，列出移动光标、修改选择范围、删除等不在菜单里的命令
  （⌃F/⌃B/⌃P/⌃N、⌃K、⌥⌫、⌘⌫ 等）及生效快捷键；与菜单命令同一对话框改键、单项
  恢复、全部恢复、撤销。契约与上游一致：覆盖替换默认、空串停用、同默认视为未自定义、
  被显式占用的键拒绝、与菜单默认共享的键放行。框架动作集装不下的上游命令
  （transpose/yank、scroll 系列、deleteToBeginningOfParagraph）如实缺席并注明。
- **SRT 与 WebVTT 语法**：上游 7.2.1 新增的字幕格式，`.cotsyntax` 包原样收入。

## 核对记录

- Delete 仅删自动插入的括号、文件夹搜索正则 `^`/`$` 逐行匹配均已实现且有测试。
- 词移动把 `.` `,` `:` 当分隔仍缺（分词在 gpui-base fork 内，待上游 PR），
  见 `docs/PLAN.md` 缺口表。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、938 lib 测试（378 app + 449 core + 59 syntax + 7 theme 等）、
  98 项 UI 测试、clippy `-D warnings`、第三方声明核对。
- 新增测试：keymap 两张表的互证（表↔默认、默认无冲突 + 共享键豁免，macOS 上
  断言，其他平台只查文本表自身）、覆盖契约（UI 测试）、面板 Text Editing 区
  渲染（UI 测试）、字幕语法装载（syntax）。
- 0.7.7 首个 tag 的 Linux 测试暴露了三处只在非 macOS 编译时失败的平台假设
  （文本默认键与翻译后的菜单键相撞×3 处、表↔默认的平台差异、UI 契约测试硬编码
  ⌃K），均已改为默认键仅在 macOS 绑定、测试平台感知，并重新打 tag
  （`14d45cc` → `b3a6039` → `a594301` → `b0907d5`）。
- 最终 Release 全 job 成功（Linux/Windows/macOS×2 + Check），CI 三平台全绿；
  全部 **9 个**产物的 GitHub 资产 SHA-256 digest 与 `SHA256SUMS` 逐一比对一致。
