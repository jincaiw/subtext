# SubText 0.7.35 发布说明

## 修复

- **发布流程的 macOS 构建互相抢同一个 runner。** 这个账户的 `macos-latest` 并发
  只有一个槽位，而 `release.yml` 的 macOS matrix（arm64 与 x86_64）默认并行启动：
  一个拿到槽位，另一个排队到 15 分钟后被 GitHub 取消，整个 run 判失败，
  `Publish the release` 被跳过。

  v0.7.32、v0.7.33、v0.7.34 连续三次都是这个原因。实测证据：
  `macOS (x86_64)` 有 `runner_name`（拿到了机器），`macOS (arm64)` 的
  `runner_name` 为空且 `steps` 为空（从未分配到机器），两者都在启动后恰好
  15 分钟结束。

  matrix 现在设 `max-parallel: 1`：arm64 先建，x86_64 再建。多花几分钟，
  但能真正完成。

## 验证

- `tools/check.sh --full` 全绿。
- `release.yml` 的 `jobs.macos.strategy` 用 Ruby YAML 解析器验证为
  `{fail-fast: true, max-parallel: 1, matrix: {...}}`。
