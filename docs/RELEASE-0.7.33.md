# SubText 0.7.33 发布说明

## 修复

- **发布仍会被 CI 抢 macOS runner。** 0.7.30 删掉了发布流程里重复的 `Check (macOS)`
  任务，但 `ci.yml` 本身在 tag push 时也会跑一遍三平台测试——和发布流程的 macOS
  构建抢同一批 `macos-latest` 槽位。

  v0.7.32 上就发生了：CI 的 `Test (macos-latest)` 与发布的 `macOS (arm64)` 互相
  排队，两个都在 15 分钟后被 GitHub 取消（`runner_name` 与 `steps` 均为空，即从未
  分配到机器）。Linux、Windows、macOS x86_64 都构建成功，但整个 run 判失败，
  `Publish the release` 被跳过。

  CI 现在跳过 `v*.*.*` tag push。tag 是发布流程要构建的东西，而发布流程自己会在
  每个平台构建并测试——在同一个提交上再跑一遍不会多验证任何东西，只会抢槽位。

## 验证

- `tools/check.sh --full` 全绿。
- 工作流 YAML 用 Ruby 的 YAML 解析器验证：`on.push` 为
  `{branches: [main], tags-ignore: [v*.*.*], paths-ignore: [...]}`。
