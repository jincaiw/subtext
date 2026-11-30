# SubText 0.7.2 发布说明

发布日期：2026-11-30（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.2

## 新增 / 修复

- **View › Page guide**：在 Appearance 里设置的列宽处绘制竖向细线。位置由光标 bounds 反推
  文本原点后按字体逐字度量列宽得到（不依赖未公开的装订线宽度），随窗口/字号/设置重算。
- **Window › Indent wrapped lines**：该开关此前无效。开启时续行沿用首行缩进
  （`WrappingIndent::Same`），关闭时顶格（`None`）。宽度（字符数）仍无法设置，
  因为 gpui-base 0.11.0 的 `WrappingIndent` 只有 `None`/`Same`。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、
SHA256SUMS。三平台均由 CI 构建与测试。

## 验证

- `tools/check.sh`：fmt、全量单测、73 条 UI 测试、clippy、第三方声明全绿。
- Release 全 job 成功（含 Windows Test、Linux 构建、macOS 双架构）。
- 发布后本地复核：下载 `SubText-0.7.2-arm64.zip`，`shasum -a 256 -c` 通过，
  `subtext --version` → `SubText 0.7.2`。

## 已知限制

`indent_with_tab_key`、`auto_link_detection` 的点击、悬挂缩进宽度、原生窗口外观仍受上游接口限制。
