# SubText 0.7.5 发布说明

发布日期：2026-11-30（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.5

## 新增 / 修复

- **Edit › Indent with Tab key 生效**：关闭后 Tab 插入字面制表符，Shift-Tab 仍反缩进。
- **Window › Indent wrapped lines 宽度生效**：开启后按设定的字符数固定悬挂缩进。
- **Page guide** 改用编辑器上报的装订线宽度对齐（`line_number_width`）。
- **Link URLs 点击**改用鼠标位置→偏移命中（`index_for_mouse_position`），⌘点击更准确。

## 上游改动

本轮通过 gpui-kit 上游 PR 解决限制，并以 fork integration 分支接入（待上游合并后切回官方依赖）：
- #4241 `indent_with_tab` — https://github.com/longbridge/gpui-kit/pull/4241
- #4242 `index_for_mouse_position` — https://github.com/longbridge/gpui-kit/pull/4242
- #4243 `line_number_width` — https://github.com/longbridge/gpui-kit/pull/4243
- #4248 `WrappingIndent::Hanging` — https://github.com/longbridge/gpui-kit/pull/4248

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、SHA256SUMS。

## 验证

- tools/check.sh：fmt、342 lib、80 UI 测试、clippy、第三方声明全绿。
- Release 全 job 成功（Linux 首次因上游 Ubuntu 镜像不可达失败，重跑通过）。
- 全部 **9 个**产物的 GitHub 资产 SHA-256 digest 与 `SHA256SUMS` 逐一比对，全部一致。