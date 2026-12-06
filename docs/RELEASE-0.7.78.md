# SubText 0.7.78 发布说明

## 补齐「选择单词」的追加选区语义

上游 `selectWord(_:)` 分两种情形：空选区时选中每个光标处的词；已有选区时**追加**下一处相同文本的选区，到文末从头找，并跳过已选范围。

SubText 之前总是重选当前词，无法一次选中多处并统一替换。

## 修复

- `Workspace::select_word` 按上游规则查找下一个未选中的匹配：先向后，找不到回到开头。
- gpui-base fork（`772df07`）新增 `add_selection_and_activate` / `selection_ranges`。前者把新选区放到活动位并保留旧选区；后者让应用层判断哪些位置已选中。此前的 `add_selection` 只追加、不改变活动项，所以看不到跳转。

## 验证

`select_word_extends_an_existing_selection` 从中间的 `foo` 开始，依次追加末尾与开头的匹配；全部选中后再次执行不会重复添加；最后输入 `X` 一次替换三处。

`tools/check.sh --full` 全绿。
