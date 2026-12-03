# SubText 0.7.15 发布说明

发布日期：2026-12-03（Asia/Shanghai）
发布页：https://github.com/jincaiw/subtext/releases/tag/v0.7.15

## 新增

- **实时检测外部文稿改动**：沿用应用的 2 秒轮询，按文档修改时间与文件长度检查本地文件。
  General ▸ *When document is changed by another application* 的三种策略现在在改动发生时生效：
  - *Keep SubText's version*：保留当前缓冲区，不打断编辑。
  - *Update to modified version*：自动从磁盘重载。
  - *Ask how to resolve*：弹出 Keep/Update 对话框；选择 Keep 后下一次 Save 会覆盖磁盘版本。
- 保存前保留一次冲突检查，覆盖轮询间隙里刚发生的外部写入。

## 验证

- `tools/check.sh` 全绿：379 app 单元、458 core、59 syntax、7 theme、111 UI 测试，clippy `-D warnings`，
  第三方声明核对。
- UI 回归测试覆盖 live Update 重载、Ask 对话框与 Keep，以及 Ask 后第二次 Save 覆盖。
- GitHub CI（47023764354）与 Release（47023789708）通过。已下载 `SHA256SUMS`，其 SHA-256 与 GitHub 记录一致，表内 9 个二进制产物的摘要也逐项与 GitHub 记录一致。

## 已知限制

- GPUI 没有 `NSFilePresenter`/文件系统 watcher；SubText 每 2 秒轮询本地文件修改时间和长度。
  相同时间戳、相同长度的原位覆盖可能无法被文件系统元数据检测到；保存前的冲突检查也使用同一元数据口径。
- 对话框与自动重载只面向本地文稿；rmate 远程文稿仍由协议自己的保存握手管理。
