## 信任倒金字塔

在设计阶段、代码错误或用户提及而你的代码没拦住时，按照以下顺序解决：

1. Codebase：通过 Domain Modeling Made Functional、VSA 与 CQRS 将架构与 API 设计为难以误用的确定性结构。
2. Static Analysis：通过 lint、ast-grep 配置规则静态分析，并附带修复提示。
3. Verification：按照 Testing Trophy，依托属性、快照、形式化验证等动态校验拦截。
4. Prose：自然语言规则，例如 Skill、`AGENTS.md`、`docs/rules/` 等无法通过上述确定性工具表达时添加。

## 规则

- lint 规则并非一刀切。例如持有合理要求时可以在某个模块里使用 `unsafe_code`，并通过 `miri` 验证。
