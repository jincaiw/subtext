# SubText 0.7.28 发布说明

## 修复

- **Windows 与 Linux 构建失败**（0.7.27 引入）。打印功能里读 PDF 的 `inflate` 用了
  `#[link(name = "z")]` 链接系统 zlib；Windows 没有 `z.lib`，链接器直接
  `LNK1181: cannot open input file 'z.lib'`。这是**链接期**错误，macOS 上
  `cargo check` 完全看不出来——所以本地全绿、CI 才炸。已把该函数和它的两个帮手
  一起门控到 macOS：PDF 本来就是 AppKit 页面机制的产物。

- **`tools/check-cfg-guards.py` 补上两个洞**：
  - 之前只扫 `crates/*/src/`，漏掉 `tests/`。UI 测试里 `if available()` 包着的
    macOS-only 调用在 Windows 上同样编译不过——0.7.27 的打印测试正是这个形状。
  - 新增 `#[link]` 检查：没有包在 `#[cfg(target_os = …)]` 里的链接属性会让非目标
    平台的链接器去找不存在的库。反向验证过：把 0.7.26 的形状放回去，脚本精确报出
    那一行。

## 验证

- `tools/check.sh --full` 全绿。
- 守卫脚本对两个形状都反向验证过：去掉门控 → 报错并指出行号；恢复 → 通过。
