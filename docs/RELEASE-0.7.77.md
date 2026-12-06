# SubText 0.7.77 发布说明

## 「选择单词」命令的标点行为

## 缺陷

上游 `wordRange(at:)` 与 ⌥←/⌥→ 共用 `additionalWordSeparators = ".,:"`：

- 光标落在 `.`/`,`/`:` 上时**只选这个分隔符**
- 光标在词上时，词在分隔符处截断

SubText 的 `select_word` 只按「字母数字或下划线」向两边扩。光标在 `"foo.bar"` 的 `.` 上时
选中了 `"foo"`（0..3），应为只选 `"."`（3..4）——选词与词移动用了不同的边界。

## 修复

`Workspace::select_word` 先判断光标下的字符是不是这三个分隔符，是就只选该字符。

测试 `select_word_at_a_punctuation_separator` 覆盖三种分隔符各自单独选，以及三个词在分隔符
处截断。反向验证：撤销修复后，`left: 0..3 right: 3..4`。

## 验证

- `tools/check.sh --full` 全绿
