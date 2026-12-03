# SubText 0.7.27 发布说明

## 新增

- **File ▸ Print…** 现在真的会打印。上游用 AppKit 的 `NSPrintOperation` 加
  `PrintTextView` 排版；GPUI 既不暴露打印面板也没有页面模型——但打印面板只是界面，
  排版与绘制完全可以交回 AppKit：离屏 `NSTextView`（编辑器字体、用
  `textContainerInset` 让出边距）、系统 `NSPrintInfo` 的纸张与可打印区域、系统打印面板。
- **File ▸ Page Setup…** 读系统页面几何，在状态栏报告可打印尺寸、每页行数与列数。
- 分页逻辑放在 `subtext_core::pagination`：纸张、边距、行高与字宽决定每页行数；
  页与页的字节范围严格平铺（不重不漏）；空文稿给一张空白页。这部分是纯函数，
  6 条单元测试覆盖退化页面、无尾换行、空文稿与平铺性质。

## 说明

- 边距取自 `NSPrintInfo.imageablePageBounds`，不是四个 margin 属性：后者在未启动
  `NSApplication` 的进程里返回 0，实测同一对象的 bounds 仍正确（576×734 @ (18,40)）。
- 打印面板无法在测试里驱动，AppKit 也拒绝在非主线程建文本视图（GPUI 的测试环境
  正是非主线程）。因此验证走 `NSView.dataWithPDFInsideRect:`——与打印同一套排版——
  并由一个真实进程（`subtext --write-print-pdf <path>`）生成 PDF 后检查页面上的文字。

## 验证

- `tools/check.sh --full` 全绿。
- 新增 6 条 core 分页单测、2 条 app 单测（页面几何来自系统、纸张尺寸合理）。
- 新增 1 条 UI 回归测试：子进程生成 PDF，解压内容流后确认两行文字都在页面上。
