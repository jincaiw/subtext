# SubText 0.7.34 发布说明

## 修复

- **发布仍会被 macOS runner 配额卡住。** 0.7.33 让 CI 跳过 tag push，但一次
  `git push --atomic origin main refs/tags/...` 会同时产生**分支 push 与 tag push**，
  CI 仍被分支 push 触发，于是和 Release 在同一秒启动。两者都需要 `macos-latest`，
  账户配额不够，三个 macOS 任务（CI 的 test、Release 的 arm64 与 x86_64）全部
  排队到 15 分钟后被 GitHub 取消——`runner_name` 为空，即从未分配到机器。

  现在两个工作流共用一个 concurrency 组 `subtext-macos-runners`，
  `cancel-in-progress: false`：后启动的排队等待，而不是和对方抢。已经开始的 run
  会跑完，因为那是值得完成的工作。

## 验证

- `tools/check.sh --full` 全绿。
- 两个工作流的 YAML 用 Ruby 解析器验证，`concurrency` 均为
  `{group: subtext-macos-runners, cancel-in-progress: false}`。
