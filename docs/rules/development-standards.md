## 信任倒金字塔

遵循以下方式设计和维护仓库，防御层级按确定性从高到低、边际成本从低到高排列：

1. Codebase：通过 Domain Modeling Made Functional、VSA 与 CQRS 将架构与 API 设计为难以误用的确定性结构。
2. Static Analysis：通过 lint、ast-grep 配置规则静态分析，并附带修复提示。
3. Verification：按照 Testing Trophy 以验收测试驱动开发，依托 proptest、insta、cargo-mutants、Kani、Verus 等动态或形式化校验。
4. Prose：自然语言规则，例如 Skill、`AGENTS.md`、`docs/rules/` 等无法通过上述确定性工具表达时添加。

当开发过程中发生错误，也按照这个流程将缺陷提前拦截。

任何临时凑合的方案、反模式与废弃的代码都将可能会被下一个 Agent 原样照抄，被其当做项目的既定规范。

## 规则

- lint 规则并非一刀切。例如持有合理要求时可以在某个模块里使用 `unsafe_code`，并通过 `miri` 验证。
- 引入依赖不要手动写版本号，请使用工具添加以确保引入的是最新版本。

## 验证

遵循 Testing Trophy 分配工作量，一般项目测试代码量要比功能代码量高出数倍。

- 遵循测试先行。
- 自动化测试闭环，绝不要依赖人类测试，视觉能力也要控制关键时刻使用，将确定性测试做到极致。
