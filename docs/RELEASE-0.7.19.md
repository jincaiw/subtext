# SubText 0.7.19 发布说明

## 新增

- **Edit ▸ Speech ▸ Start Speaking / Stop Speaking** 现在真的会朗读。有选区时读选区，没有选区时读整篇文稿，行为与 `NSTextView.startSpeaking(_:)` 一致；Stop 立即停止。
- 朗读文本通过标准输入交给系统语音命令：macOS 用 `say`，Windows 用 PowerShell 的 `System.Speech.Synthesis`，Linux/FreeBSD 用 Speech Dispatcher 的 `spd-say`。文稿内容不进命令行、不经剪贴板，也不会出现在进程参数里。
- 菜单项按 AppKit 的实测结果启停：空文稿时「开始朗读」禁用；朗读进行中「停止朗读」才可用。切换标签页、关闭正在朗读的文稿都会停止朗读，避免窗口已经换了内容却还在读上一篇。

## 说明

- 音色与语速跟随系统语音设置，SubText 不提供自己的语音选择界面——上游也没有。
- 朗读是可注入的引擎，UI 测试用录音替身验证「读哪段文本」与启停门控，不发出声音。

## 已知差异

- Windows / Linux 的朗读后端只经过编译检查与单元测试，未在真实桌面上听过效果。
- 文本替换、拼写检查、AppleScript 字典等系统服务仍是平台受限项，见 `docs/FEATURE-MATRIX.md`。

## 验证

- `tools/check.sh --full` 全绿：应用单元测试、核心/语法/主题测试、UI 测试、clippy `-D warnings`、第三方声明核对、Linux/Windows 交叉编译。
- 新增 3 条 UI 回归测试：读选区与读全文、空文稿禁用、切换标签页停止朗读。
- 新增 2 条语音后端单元测试：三平台命令选择、空闲时 Stop 无害。
