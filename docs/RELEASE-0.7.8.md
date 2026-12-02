# SubText 0.7.8 发布说明

发布日期：2026-12-02（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.8
上游基线：CotEditor 7.2.0 + main（7.2.1 未发布周期，含 SRT/WebVTT 语法）

## 新增

- **接口语言新增 Magyar（匈牙利语）**：上游 7.2.0 的新本地化（Torma Zsolt）。
  471 条按上游 `.xcstrings` 目录逐条对译，未覆盖的串落回英文；General 面板的
  语言单选变成三项。
- **Mode 面板：语法行右键 *Restore***（上游 7.1.0）：移除语法自己的 mode，
  General 的选项重新生效。
- **Format 面板：用户语法右键 *Import…* / *Delete***：导入 `.cotsyntax` 文件夹到
  用户 Syntaxes 目录 / 删除用户目录里的语法包；内置语法不可删（上游 `isBundled`
  的同一界线）。上游的拖拽删除依赖跨应用拖拽通道，暂缺，右键菜单是替代路径。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、940 lib 测试、100 项 UI 测试、clippy `-D warnings`、
  第三方声明核对。
- 新增测试：Mode 右键 Restore（UI）、用户语法删除（UI）、匈牙利语表完整性
  （localization 单测）。
- Release 全 job 成功（Linux/Windows/macOS×2 + Check + Publish），CI 三平台全绿；
  全部 **9 个**产物的 GitHub 资产 SHA-256 digest 与 `SHA256SUMS` 逐一比对一致。
