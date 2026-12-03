# SubText 0.7.38 发布说明

## 新增

- **自动拼写纠正真正生效。** 上游设 `NSTextView.isAutomaticSpellingCorrectionEnabled`，
  由 AppKit 在文本变化时纠正。GPUI 的 `autocorrect` 只是构造期的平台提示——它不改变
  任何文本，也没有运行期 setter——所以这里从编辑器已有的变更通知自己实现：

  - `subtext_core::spelling::word_just_finished` 判定「词刚结束」：光标前必须有边界符
    （空格、标点）。正在输入中的词不纠正，否则会与读者抢字。
  - 系统词典判为拼错后，替换为词典的第一个候选。没有候选就原样保留——不删除，
    也不换成任意的东西。
  - 数字与下划线组成的串不算词，词典对它们没有意见。
  - 命令 *ToggleAutomaticSpellingCorrection* 现在真的切换这个开关。

- 平台受限项从 8 项降到 **4 项**：语法检查、垂直排版（横/纵）、AppleScript 字典。

## 验证

- `tools/check.sh --full` 全绿。
- 新增 3 条 core 单测：边界判定（空格/标点算结束、正在输入不算、空文本、纯数字）、
  范围不含边界符。
- 新增 2 条 UI 回归测试：`teh ` 被纠正成 `the ` 且边界不动；`teh`（无边界）保持原样。
