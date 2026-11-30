# SubText 0.7.4 发布说明

发布日期：2026-11-30（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.4

## 新增

- **Mode › Automatic symbol balancing 生效**：关闭后输入左括号/引号不再自动补全右括号/引号；
  开启（默认，保持此前行为）继续自动闭合；按文档语法的 Mode 生效。
- **Link URLs in document** 的 URL 识别测试补强（ftp://、词边界）。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、
SHA256SUMS；三平台均由 CI 构建并测试。

## 验证

- tools/check.sh --full：fmt、342 lib、79 UI 测试、clippy、第三方声明、Linux/Windows core 交叉全绿。
- Release 全部 job 成功；下载 SubText-0.7.4-arm64.zip，shasum -a 256 -c 通过，
  subtext --version → SubText 0.7.4。

## 上游协作（进行中）

- gpui-kit PR #4241（Tab 插入字面制表符）、#4242（公开鼠标位置→偏移）、#4243（公开装订线宽度）已提交，
  合并发布后将在 SubText 接线对应功能。
