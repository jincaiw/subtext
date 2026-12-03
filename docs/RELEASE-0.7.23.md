# SubText 0.7.23 发布说明

## 修复

- **Linux 与 Windows 构建失败**（0.7.21 引入）。`text_replacements` 用了
  `if cfg!(target_os = "macos") { return macos_replacements(); }`，但
  `macos_replacements` 只在 macOS 上定义。`cfg!` 是运行期布尔值，里面的调用
  仍然要在每个 target 上通过类型检查，于是非 macOS 报「cannot find function」。
  已改为 `#[cfg(target_os = "macos")]` / `#[cfg(not(...))]` 两个分支。
- 同一版本的 `tools/check.sh --full` 之所以没抓到：它的 cross check 只编译
  `subtext-core`，而 `subtext-app` 需要本地没有的交叉 C 工具链。macOS 本地全绿
  并不代表另外两个平台能编译。

## 新增

- `tools/check-cfg-guards.py`：源码级检查「只在某个平台定义的函数被无门控代码
  调用」。它已接入 `tools/check.sh` 与 CI 的 macOS/Ubuntu/Windows 三条腿，并在
  `AGENTS.md` 里说明为什么需要这一层。脚本对「成对定义」（同一函数分别用
  `#[cfg(target_os = "x")]` 和 `#[cfg(not(target_os = "x"))]` 实现）不报错，只报
  真正的单向定义。
- 该脚本经过反向验证：把 0.7.21 的写法放回去，它报出
  `substitutions.rs:32: calls macos_replacements, which is defined under
  #[cfg(target_os = "macos")]`，与 CI 的报错一致。

## 验证

- `tools/check.sh --full` 全绿（385 app + 468 core + 61 syntax + 120 UI + clippy +
  第三方声明 + Linux/Windows core cross check + cfg 守卫）。
- 新增的 cfg 守卫在修复前后各跑一次：修复后 exit 0，还原缺陷后 exit 1。
