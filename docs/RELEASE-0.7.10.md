# SubText 0.7.10 发布说明

发布日期：2026-12-02（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.10

## 修复

- **文本编辑命令的选择类命名对齐上游 7.2**：*Move Forward Extending Selection* 等
  12 条选择命令此前用旧写法「… and Modify Selection」，与 CotEditor 7.2 的
  「… Extending Selection」不一致；面板现与上游同名。

## 新增

- **文本编辑命令补齐到 29 条**：新增 *Move Page Up/Down*（⌥⇞ / ⌥⇟ →
  `MovePageUp` / `MovePageDown`）与 *Move to Beginning/End of Paragraph*
  （⌃A / ⌃E → `MoveHome` / `MoveEnd`）。
- **Shortcuts 面板按上游分类分组**：文本编辑命令分成 *Movement* / *Selection* /
  *Deletion* 三个小标题，与上游 `TextKeyBindingCommand.Category` 一致。

## 已知差异（记账，不阻塞）

- 词移动不把 `.` `,` `:` 当额外分隔符（上游 `foo.bar` 停于 `foo`）：框架 `MoveToNextWord`
  用 UAX #29。改它要动 gpui-base fork 或退化多光标，见 `docs/PLAN.md` 缺口表。
- 上游 50 条文本命令里框架无对应动作的仍缺席：transpose/yank、6 条滚动、
  line-end 移动、deleteToBeginningOfParagraph、paragraph/line-end/page 选择变体。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、941 lib 测试、100 项 UI 测试、clippy `-D warnings`、
  第三方声明核对。
- Shortcuts 面板测试新增断言：分类小标题（Movement/Selection/Deletion）渲染，
  且每条绑定命令都有可点击行。
- Release 全 job 成功（Linux/Windows/macOS×2 + Check + Publish）；macOS（x86_64）
  runner 因 GitHub 托管容量限制被取消三次，第四次重跑通过。CI 三平台全绿。
- 全部 **9 个**产物的 GitHub 资产 SHA-256 digest 与 `SHA256SUMS` 逐一比对一致。
