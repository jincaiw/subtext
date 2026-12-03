# SubText 0.7.22 发布说明

## 新增

- **语法高亮支持 ICU 专有正则**。CotEditor 用 `NSRegularExpression`（ICU）编译 `.cotsyntax` 里的规则，而 Rust 的 `regex` 不接受 look-around、原子组、占有量词等语法。此前这些规则被静默丢弃，SVG、Fortran、Ada、AsciiDoc 等 43 个语法的部分着色因此缺失。
- 现在规则双引擎：能编译的仍走 `regex`（线性时间，长文稿不卡），只有 `regex` 拒绝的才交给 `fancy-regex` 回溯引擎；ICU 的 `\R`（任意换行序列）按其定义展开成等价字符类。
- 12556 条随包发布的规则中，可编译的从 11519 条增加到 12387 条，剩余 169 条使用变长 look-behind——`regex` 与 `fancy-regex` 都不支持，这些规则不生效，其余规则不受影响。

## 说明

- 回溯引擎只在必要时运行，且单次匹配失败按「此处无匹配」处理，不会让整篇文稿失去着色。
- 新增两条测试：一条遍历全部 73 个语法包统计可编译规则数（把 169 这个上限钉住，防止回退），一条验证 Ada 的 `'Access` 前瞻规则确实能着色。

## 验证

- `tools/check.sh --full` 全绿。
- `subtext-syntax` 61 条测试通过，其中包含上述两条新测试。
