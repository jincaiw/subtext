# SubText 0.7.69 发布说明

## 这一版：修正上一轮的一个错误结论

0.7.65 我把「字体抗锯齿」记成「上游有、我们无字段，平台受限」。

**错了。**

## 实际是什么

| 我上轮写的 | 真相 |
| --- | --- |
| 无字段 | `standard_antialias` / `monospaced_antialias` 都在 |
| — | Appearance 面板有两个开关 |
| — | 菜单有 *Format ▸ Font ▸ Antialias* |
| — | `toggle_antialias` 有完整实现 |

真正的问题更窄：**开关存了，但不改变渲染**。

## 为什么 ligature 能生效、antialias 不能

```rust
fn font_spec(&self, settings: &Settings) -> (&Option<String>, f32, bool) {
    //                                          family      size  ligature
}
```

`ligature` 在这个返回元组里，所以 `toggle_ligatures` 翻转后重绘时会被读到，字体真的变。

`antialias` 不在里面。`toggle_antialias` 翻转标志、存盘、状态栏回「Antialiasing on/off」，
然后没有任何东西读这个标志去影响绘制。

对照 `gpui-pre` 源码：没有 antialias / font-smoothing 配置项。要修得先在 gpui-pre 里加 API。

## 顺带核了所有 toggle

| toggle | 施加？ | 途径 |
| --- | --- | --- |
| `editable` | ✅ | 文档状态 |
| `substitution` | ✅ | 推入编辑器 |
| `split_orientation` | ✅ | 布局 |
| `auto_expand_tabs` | ✅ | `refresh_active_tab_size` |
| `continuous_spell_checking` | ✅ | `check_spelling` |
| `ligatures` | ✅ | `font_spec()` 返回值 |
| **`antialias`** | **❌** | 无消费方 |

只有 antialias 一项不生效。

## 教训：同一个错误犯了第二次

上一轮的「无字段」来自把 `@AppStorage` 键名转 snake_case 后查字段：`shouldAntialias` →
`should_antialias`，而实际字段叫 `standard_antialias`。**名字对不上就报「缺失」。**

这和 0.7.65 那轮「按标签逐字比对，报出 19 个缺失、大部分是误判」是同一个错误。

这次靠逐个读 `toggle_*` 函数才发现。结论：**按名字匹配只能用来找线索，判断必须靠读代码。**

## 验证

- `tools/check.sh --full` 全绿。
- 矩阵该行已改为准确描述。
