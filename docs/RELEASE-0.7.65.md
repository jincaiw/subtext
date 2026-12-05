# SubText 0.7.65 发布说明

## 这一版：设置面板对账（第一轮）

## 方法

以上游每个面板的 `@AppStorage` 键为桥梁，逐个查：

1. SubText 的 `Settings` 结构里有没有对应字段
2. `settings_window.rs` 里**真的画了对应控件**没有

**字段存在但没控件 = 用户看不到、配不了，和没有一样。** 这是对账要找的核心问题。

## 面板结构：一致

上游 9 个面板，SubText 9 个，顺序完全相同：

```
general → appearance → window → edit → mode → format → snippets → shortcuts → integration
```

## 发现 2 个此前完全没记录的功能缺口

| 上游设置 | 结论 |
| --- | --- |
| `shouldAntialias` / `monospacedShouldAntialias` | ⚠️ 上游设 `NSGraphicsContext.current?.shouldAntialias`（AppKit 绘制上下文属性）；GPUI 用自己的渲染管线，对照 `gpui-base`/`gpui-pre` 源码无 antialias 配置项 |
| `syncsSettings`（设置 iCloud 同步） | ⚠️ 依赖 `NSUbiquitousKeyValueStore` / iCloud Drive，Apple 专有服务；本地 *Export…* / *Import…* 已实现 |

两项都是平台专有，已写进功能矩阵（⚠️ 从 3 项增至 5 项，共 186 行）。

## 一个方法教训：按标签逐字比对会大量误报

第一版对账脚本提取上游的字符串标签与 SubText 逐字匹配，报出 19 个「缺失」。逐个核查后发现
大部分是误判：

| 被误判为缺失 | 实际情况 |
| --- | --- |
| `saveUTF8BOM` | 字段 `save_utf8_bom` 存在，由编码选择器的 *with BOM* 项驱动，无独立控件 |
| `lineEndCharCode` | 对应 `default_line_ending`，有测试 |
| `File Drop`（11 个标签） | `subtext_core::filedrop` + 完整 UI（`FileDropRow`、`file_drop_format`） |
| `Create New Document` 等选项值 | 取自 `option.label()`，不在 settings_window.rs 里 |

**`@AppStorage` 桥梁法把这类误判全部排除了。** 字符串匹配适合查文案，不适合查功能。

## 验证

- `tools/check.sh --full` 全绿。
- 功能矩阵：158 完整 / 23 等价 / 5 平台受限，共 186 行。
