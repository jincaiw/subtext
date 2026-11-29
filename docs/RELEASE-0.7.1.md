# SubText 0.7.1 发布说明

发布日期：2026-11-30（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.1

0.7.1 在 0.7.0 的基础上完成 rmate 远程编辑子系统，并首次通过仓库 CI 在
macOS（arm64 / x86_64）、Linux（x86_64）、Windows（x86_64）三个平台构建、测试并发布二进制。

## 新增

- **rmate 远程编辑**：Integration 面板开启后在 127.0.0.1:52698 监听；远程文件作为文档打开，
  保存经 `save`/`data` 握手写回远程主机；断连给出状态提示。（协议层有回环单测，UI 有端到端保存测试）
- 其余 0.7.0 内容见 `docs/RELEASE-0.7.0.md`。

## 发布产物（v0.7.1）

| 平台 | 产物 |
| --- | --- |
| macOS arm64 | `SubText-0.7.1-arm64.dmg`、`SubText-0.7.1-arm64.zip` |
| macOS x86_64 | `SubText-0.7.1-x86_64.dmg`、`SubText-0.7.1-x86_64.zip` |
| Linux x86_64 | `...AppImage`、`.deb`、`.rpm`、`.tar.gz` |
| Windows x86_64 | `SubText-0.7.1-windows-x86_64.zip` |
| 校验 | `SHA256SUMS` |

## 测试与验证

- 本仓库门禁 `tools/check.sh --full` 全绿：fmt、全量单测、72 条 UI 测试、clippy、第三方声明，
  再加 `subtext-core` 的 Linux/Windows 交叉编译检查。
- Release 工作流全部 job 通过：macOS Check、macOS arm64/x86_64 打包、Linux 构建打包、Windows
  构建打包（含 Test 步骤）、Publish。
- 发布后本地复核：下载 `SubText-0.7.1-arm64.zip`，`shasum -a 256 -c` 通过，运行
  `subtext --version` 输出 `SubText 0.7.1`。

## 已知限制（与 0.7.0 相同）

- 少数功能仍受上游 gpui-base/gpui-kit 0.11.0 接口限制：page guide 的文本区坐标、`indent_with_tab_key`、
  `auto_link_detection` 的点击命中、自定义悬挂缩进宽度、原生窗口外观逐窗设置。
- 仅 macOS 由作者本机人工验证；Linux/Windows 由 CI 构建与运行测试覆盖。
