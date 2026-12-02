# SubText 0.7.11 发布说明

发布日期：2026-12-02（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.11

## 修复

- **词移动把 `.` `,` `:` 当词分隔符，对齐 CotEditor**：上游 `EditorTextView.wordRange`
  把这三个标点当额外词分隔符，⌥→ 在 `foo.bar` 里停在 `foo` 处而非跳过整个点名。
  已在 gpui-base fork 的 `previous_start_of_word_at` / `next_end_of_word_at` 里移植
  上游 `nextWord(from:forward:delimiters:)` 的裁剪逻辑（fork 提交 `7d6aaa2d`）。
  因为改的是边界函数本身，光标移动、按词选择、按词删除以及多光标
  （`move_all_cursors`）全部一并生效，应用层无特判。

## 依赖

- `gpui-base` 的 `[patch.crates-io]` 修订从 `8debd317` 升到 `7d6aaa2d`
  （`jincaiw/gpui-kit` 的 `feat/word-word-delimiters` 分支）。这是原五个上游 PR
  之外的一个本地提交，已记录在 `docs/UPSTREAM-PRS.md`，待合适时机向上游提 PR。

## 已知差异（不阻塞）

- 上游 50 条文本命令里框架无对应动作的仍缺席：transpose/yank、6 条滚动、
  line-end 移动、deleteToBeginningOfParagraph、paragraph/line-end/page 选择变体。

## 产物

macOS arm64/x86_64（dmg+zip）、Linux x86_64（AppImage/deb/rpm/tar.gz）、Windows x86_64（zip）、SHA256SUMS。

## 验证

- `tools/check.sh` 全绿：fmt、941 lib 测试、101 项 UI 测试、clippy `-D warnings`、
  第三方声明核对。
- 新增 UI 测试 `word_movement_stops_at_the_coteditor_delimiters`（限 macOS，本机
  只能驱动 ⌥ 词移动键）：`foo.bar baz` 里 ⌥→ 走 0→3→4→7、⌥← 走 7→4→3→0，
  钉住与上游一致的逐步词边界。
- CI：Windows/Ubuntu 腿全绿（macOS 腿因托管 runner 容量被取消，非代码问题）；
  Release 全 job 成功（含 macOS×2/Check + Publish），全部 **9 个**产物 digest 与
  `SHA256SUMS` 逐一比对一致。
