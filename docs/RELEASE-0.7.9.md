# SubText 0.7.9 发布说明

发布日期：2026-12-02（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.9

## 修复

- **文本编辑命令里「按词移动」真的按词移动了**：0.7.7 的表把 *Move Word Forward*
  与 *Move Word Backward* 误映射到字符移动（`MoveRight`/`MoveLeft`），用户把这两条
  命令改到别的键上时得到的是逐字符步进而非逐词步进。现改为框架的
  `MoveToNextWord`/`MoveToPreviousWord`，并加了回归测试。

## 新增

- **Shortcuts 面板的文本编辑命令补齐到 25 条**：新增 *Move Word Left/Right* 及全部
  「按词修改选择范围」（⌃⌥⇧F/B、⇧⌥←/→）等；面板现在列出**每一条已绑定的命令**
  （此前 19 条绑定中有 9 条不在面板上，用户看不到也改不了）。上游 50 条里框架动作集
  装不下的（transpose/yank、6 条滚动、line-end/paragraph 移动、
  deleteToBeginningOfParagraph、paragraph 选择对）如实缺席并注明原因。

## 已知差异（记账，不阻塞）

- 词移动不把 `.` `,` `:` 当额外分隔符：上游 ⌥→ 在 `foo.bar` 停于 `foo`，SubText 依
  UAX #29 把 `foo.bar` 当一个词。改它要么动 gpui-base fork（新上游 PR）、要么在
  workspace 层自算边界（只看得见主光标，多光标退化为单光标）。0.7.9 选择保留多光标。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、941 lib 测试、100 项 UI 测试、clippy `-D warnings`、
  第三方声明核对。
- 新增测试：`word_commands_carry_word_actions`（词命令映射到真词动作）、
  面板覆盖全部绑定命令的断言。
- Release 全 job 成功（Linux/Windows/macOS×2 + Check + Publish），CI 三平台全绿；
  全部 **9 个**产物的 GitHub 资产 SHA-256 digest 与 `SHA256SUMS` 逐一比对一致。
