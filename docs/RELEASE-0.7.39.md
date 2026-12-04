# SubText 0.7.39 发布说明

## 新增

- **`tools/check-feature-matrix.py`**：功能矩阵里标 ✅ 的行，其中列的反引号标识符必须
  能在源码里找到，否则 `tools/check.sh` 失败。这拦的是「模块改名或删除后文档还写着
  完成」——只有几个月后读文档的人才会发现的那种错。

  - 上游 API 名（`NSTextView`、`terminate:`、`SettingsWindowController`）按形状识别后
    跳过：它们不在本仓库里，检查它们等于每行都失败。
  - 本项目的 `snake_case` 函数名**不**豁免。第一版豁免过，结果注入的假名字照样通过——
    反向验证暴露了这个洞，已修正。

## 修复

- **功能矩阵 5 行写了不存在或对不上的标识符**：`set_font(None)`、
  `set_font(mono_font())`、`bump_font(±1.0)`、`set_font`+`set_font_size`、
  `select_previous/next_outline_item` 都不是本仓库的函数名（前四个连上游 7.2.0 里
  都没有）。改为真实函数：`set_font_standard`、`set_font_monospaced`、`scale_font`、
  `reset_font`、`select_previous_outline_item` / `select_next_outline_item`。

## 核实

- **上游 `TextKeyBindingCommand` 全 50 条逐条比对通过**：命令名、顺序、默认键位与
  上游 7.2.0 **零差异**。方法：脚本从 `TextKeyBindingCommand.swift` 提取 50 条 `label`
  与 21 条默认键位，与本项目 `TEXT_BINDINGS` 逐条对照，0 处不符。
  这也确认了目标前半部分（50 条文本编辑命令）确实完成，不是文档自称。

## 验证

- `tools/check.sh --full` 全绿。
- 矩阵守卫反向验证过：注入一个不存在的标识符 → 精确报出行号；恢复 → 通过。
