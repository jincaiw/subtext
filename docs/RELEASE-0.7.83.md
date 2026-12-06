# SubText 0.7.83 发布说明

## 修复连续 ⌃K 后 ⌃Y 只恢复最后一次

上游 `deleteToEndOfParagraphKeepsKillBufferWithCRLF`：CRLF 文档里连按两次 ⌃K（先删行尾、再删换行符），⌃Y 应恢复两次删除合起来的 `"abc def\r\nghi"`。

SubText 实测只恢复第二次的 `"\r\n"`。`remember_kill` 每次直接覆盖 `kill_buffer`，没有累积——Emacs 与 AppKit 的连续 kill 都是累积的。

## 修复

fork `jincaiw/gpui-kit` 分支 `fix/soft-tab-backspace`，commit `2702394`：新增 `kill_run` 标志。`replace_text_in_range` 在入口清掉它（任何编辑都结束一轮），两个 kill 命令在删除后重新置位。

## 验证

- `consecutive_paragraph_kills_accumulate_for_yank`：两次 ⌃K 后 ⌃Y 恢复全文
- `an_edit_between_kills_ends_the_run`：两次删除之间插入一个字符，⌃Y 只恢复最后一次删除的换行，不会把两段拼接起来
- `paragraph_delete_keeps_a_caret_at_the_document_end`：文档末尾的光标不被推走

三条用例都直接触发编辑器动作，因此在 Linux 和 Windows 上同样运行。
- `tools/check.sh --full` 全绿
