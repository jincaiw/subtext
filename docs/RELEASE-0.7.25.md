# SubText 0.7.25 发布说明

## 修复

- **Windows 上的 CI 失败**（0.7.23 引入）。`tools/check-cfg-guards.py` 用
  `Path.read_text()` 读源码，而 Python 在 Windows 上默认按本地代码页（cp1252）
  解码，遇到源码里的中文注释直接抛 `UnicodeDecodeError`，整条 Windows 腿失败。
  已显式指定 `encoding="utf-8"`。
- `tools/generate-notices.py` 的读写也一并固定为 UTF-8。它在 CI 里只在 macOS 跑，
  但同一个坑不该留在代码里等下一次。

## 验证

- `tools/check.sh --full` 全绿（387 app + 473 core + 61 syntax + 121 UI + clippy +
  第三方声明 + Linux/Windows core cross check + cfg 守卫）。
- 两个脚本在本地各跑一次确认 exit 0。
