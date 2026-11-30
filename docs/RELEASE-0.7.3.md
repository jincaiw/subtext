# SubText 0.7.3 发布说明

发布日期：2026-11-30（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.3

## 新增

- **Edit › Link URLs in document 生效**：自动识别 http/https/ftp 与 `www.` 链接并加下划线；
  **Command-click（Windows/Linux 为 Ctrl-click）打开链接**。URL 范围在重高亮时缓存，逐帧不重扫。
- **View › Page guide**：在指定列绘制竖向细线（文本色），位置按字体逐字度量；Window 面板开关与列宽
  步进即时应用。
- **Window › Indent wrapped lines**：开启时续行沿用首行缩进（Same），关闭时顶格（None）；宽度仍受
  gpui-base 的 `WrappingIndent` 限制。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、
SHA256SUMS。三平台均由 CI 构建与测试。

## 验证

- `tools/check.sh`：fmt、342 lib 单测、77 UI 测试、clippy、第三方声明全绿。
- Release 全部 job 成功；发布后下载 `SubText-0.7.3-arm64.zip`，`shasum -a 256 -c` 通过，
  `subtext --version` → `SubText 0.7.3`。
- 全部 **9 个**发布产物（macOS 双架构 dmg/zip、Linux AppImage/deb/rpm/tar.gz、Windows zip）
  均与 `SHA256SUMS` 逐一比对，`shasum -a 256 -c` 全部 `OK`。

## 已知限制

`indent_with_tab_key`、悬挂缩进宽度、原生窗口外观、打印/页面设置、抗锯齿/竖排等仍受上游或平台限制。
