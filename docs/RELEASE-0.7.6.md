# SubText 0.7.6 发布说明

发布日期：2026-12-01（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.6
上游基线：CotEditor 7.2.0 + main（截至 `c57f1c3`，即 7.2.1 未发布周期）

## 新增

- **文件浏览器侧栏重写为真浏览器**（对应上游 `FileBrowserViewController`）：
  活动文档所在目录的树（文件夹在前、Finder 式大小写不敏感 + 数字排序）、
  500 ms 防抖过滤（命中父级自动展开、无结果显示 *No Filter Results*）、
  "+" 按钮新建文件/文件夹、右键菜单（显示位置、新窗口打开、外部编辑器打开、
  移到废纸篓、复制、新建、显示隐藏文件）、双击/回车打开、方向键导航、
  ⌘C 复制纯文本路径；展开状态与隐藏文件开关持久化；目录读取全部在后台线程。
  Folder Find 结果行的 **Reveal in File Browser** 随之回归。
- **缩进检测对齐上游 `detectedIndentStyle`**：*Detect indent style on document
  opening* 逐行复刻上游语义（前 100 行、行首字符计数、3 行下限、2:1 多数决）；
  Tab 缩进的文件现在也能检出（此前只检空格还会猜宽度）。

## 变更 / 修复

- **Format ▸ Tab Width 是文档自己的状态**（对齐上游 `DocumentViewController.tabWidth`
  与 7.2.1 `f574a7a`）：宽度与 Tab/空格选择记在文档上、压过模式的 options；
  只有基线（模式 options 或 Edit 面板默认值）被编辑时才清除——改模式的其它选项
  不再误伤已选的宽度；换语法照 `applyMode` 无条件重放。
- **Integration 面板**：rmate 描述挪进开关标签（上游 7.2.0 `7edb3d0`），
  文案更新为已实现的说法。
- **Copy File Path**：确认与上游 7.2.1 `ca52497` 一致（纯文本，非文件 URL）。

## 与上游的刻意差异

- 文件浏览器：无内联重命名与 FSEvents 监视（外部改动在下一次加载时出现）；
  Space 不开 Quick Look；搜索框无 recents；点击只选中、双击/回车才打开；
  废纸篓在无 gio 的 Linux 上需要第二次确认后永久删除。
- 详见 `crates/subtext-app/src/file_browser.rs` 模块注释与 `docs/PLAN.md` 缺口表。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、836 lib 测试（376 app + 449 core + 58 syntax + 7 theme
  等多个目标）、96 项真实窗口 UI 测试、clippy `-D warnings`、第三方声明核对。
- 新增测试：缩进基线比较（模式改动不误伤/基线改动清除/换语法重放，UI 测试）、
  检测样式（Tab/空格/混合/不足 3 行，core + UI）、文件浏览器 12 条单元测试 +
  3 条 UI 测试（列出并选中当前文档、过滤、新建文件清过滤）、rmate 描述布局 1 条。
- 上游 7.2.0..main 的 20 条提交逐条核对，处置记录在
  `docs/analysis/coteditor-720-delta.md` §4b。
- Release 工作流全 job 成功（macOS runner 两次因 GitHub 容量不足未获取到而取消，
  第三次重跑通过；Windows/Linux/macOS x86_64 首轮即绿）。
- 全部 **9 个**产物的 GitHub 资产 SHA-256 digest 与 `SHA256SUMS` 逐一比对，全部一致。
