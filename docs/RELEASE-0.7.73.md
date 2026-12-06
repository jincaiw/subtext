# SubText 0.7.73 发布说明

## 编辑区对账第三轮：软换行下的上下移动

## 软换行移动的实现

**上游**：`moveUp`/`moveDown` 在多插入点时自己实现，用 `upperInsertionLocation` /
`lowerInsertionLocation` —— 拿字形的边界矩形、向上或向下偏移一个点，再反查字符索引。
注释写明「This API requires TextKit 1」，是纯几何做法。

**gpui-base**：`move_vertical` 用 `column_anchor` / `preferred_column` 记住列。

## 实测确认

320px 窗口里 `"word "` 重复 60 次，按 ↓ 后光标从字节位置 6 移到同一逻辑行的下一视觉行，落在字节位置 29。

**后续验证更正**：原测试用光标移动距离推算行宽，取模相等无法独立证明列位置相同。后续版本的测试使用等宽字体、关闭悬挂缩进，从布局读取下一视觉行同列的预期位置，并验证按 ↑ 会回到起点。

## 验证

- `tools/check.sh --full` 全绿。
- 144 UI 测试（+1）/ 494 core / 401 app / 64 syntax。
