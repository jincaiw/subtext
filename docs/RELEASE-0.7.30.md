# SubText 0.7.30 发布说明

## 修复

- **发布流程与 CI 抢 macOS runner，导致发布被取消。** `release.yml` 里的
  `Check (macOS)` 任务与 `ci.yml` 在同一提交上跑完全相同的 fmt / workspace 测试 /
  UI 测试 / clippy / 第三方声明检查，而 GitHub 账户的 `macos-latest` 并发槽位有限。
  v0.7.28 上 arm64 构建先拿到槽位，重复的 check 与 x86_64 构建排队到 15 分钟后被
  GitHub 取消（`runner_name` 与 `steps` 都为空——即从未分配到机器），整个 run 判失败，
  `Publish the release` 被跳过，于是 0.7.21 之后的版本一个都没发出去。

  删掉重复的 `check` 任务，`publish` 的依赖同步更新。CI 是门禁，发布流程负责构建
  它已经通过的那个提交——tag 指向的就是那个 commit。

## 验证

- `tools/check.sh --full` 全绿。
- 工作流 YAML 用 Ruby 的 YAML 解析器验证过：`jobs` 为 prepare / macos / windows /
  linux / publish，`publish.needs` 为 `[prepare, macos, windows, linux]`。
