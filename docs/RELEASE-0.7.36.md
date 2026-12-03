# SubText 0.7.36 发布说明

## 修复

- **macOS 双架构发布仍然只有一个能完成。** 0.7.35 给 matrix 设了
  `max-parallel: 1`，但 v0.7.35 上 arm64 依旧没拿到 runner（`runner_name` 为空、
  `steps` 为空）被取消，反倒是 x86_64 建成了。账户只有一个 `macos-latest` 槽位，
  matrix 的两个 job 无论怎么排都会在排队时互相卡住。

  改成**一个 job 内依次构建两个架构**：`package-macos.sh --target aarch64-apple-darwin`
  跑完再跑 `--target x86_64-apple-darwin`，两个架构的 zip/dmg 一起作为单个 `macos`
  产物上传。一个 job 不会和自己抢 runner。

## 验证

- `tools/check.sh --full` 全绿。
- `release.yml` 用 Ruby YAML 解析器验证：`jobs` 为
  `[prepare, macos, windows, linux, publish]`，`publish.needs` 不变。
