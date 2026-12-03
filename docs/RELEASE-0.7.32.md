# SubText 0.7.32 发布说明

## 新增

- **变长 look-behind 规则现在生效。** `fancy-regex` 只接受定长 look-behind，
  Rust 的 `regex` 完全不支持 look-around，而 ICU——CotEditor 实际交给
  `.cotsyntax` 的引擎——接受变长形式。所以上游有 169 条规则在本项目里不生效。

  新增 `rewrite_lookbehind`：把 `(?<=A)B` 改写成 `(?:A)(B)`。断言变成匹配，
  `Pattern::find_at` 取捕获组 1 作为 token 范围，于是画出来的仍然只是 `B`，
  而不是用来定位它的上下文。改写支持出现在模式中间（YAML 的布尔规则正是
  `(?=…)(?<!…)(?<=…|…)(?i:yes|no)(?=…)`）以及嵌套。

- **不可编译规则从 169 条降到 43 条**（12513 / 12556 生效，修复 126 条）。

  剩下的 43 条不是本项目的缺口：它们是上游数据里本来就不是合法正则的条目——
  Haskell 的 `\NUL` 类控制字符转义、Scheme 与 AppleScript 的裸 `*` / `+` 规则、
  `\LaTeX`、`<![CDATA[` 这类字面量，以及少数负向变长 look-behind（断言“不存在”，
  捕获组无法表达）。ICU 在 CotEditor 里对同一批模式同样报错，所以编译不过是对等，
  不是缺失。

## 验证

- `tools/check.sh --full` 全绿。
- 守卫测试的上限从 169 收紧到 43，新增规则会立刻暴露。
- 新增 3 条语法单测：变长 look-behind 只画 token 不画上下文、负向变长
  look-behind 仍被如实报告为不可编译、YAML 布尔规则（双 look-behind + 双 look-ahead）
  能编译。
