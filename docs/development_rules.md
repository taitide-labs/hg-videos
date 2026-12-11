# 开发规范

## 补充必要上下文

- 当仓库存在 `context.md` 或 `context-map.md` 时，先读取定位模块边界，再按需阅读对应 crate 文档。
- 当仓库存在 `docs/adr/` 时，先列出文件名并按需读取。
- 列出 `rules/` 下的 `ast-grep` 规则文件名并按需读取。
- 查看 `mise.toml` 查看已有命令；仅当需要修改规则时再读取内部配置细节，以避免浪费上下文。

## 编码规范

- 严禁编写代码注释，应当通过命名与类型表达意图，以避免注释过期污染上下文；仅当同时满足不归属 ADR 且存在隐藏约束、微妙不变量、外部已知缺陷或反直觉行为时，允许添加简短注释。配置文件允许注释。
- 当发生异常或审查到代码越界时，优先新增 lint 规则而非补充自然语言规则，必要时两者配合，避免引入临时规则。

## 命令规范

- 当需要引入新命令时，必须先接入 `mise` 或 `hk` 作为统一入口，仅当命令专属于本地或一次性使用时可独立执行；接入的命令应当保持静默执行，仅当发生异常时输出日志，以避免污染上下文。
- 当本次修改需要提交代码时，避免提前手动执行 `mise` 检查命令，交由 Git Hook 自动执行。
- 当提交 PR 后仅需完成入队时，先执行 `gh pr merge --auto`，再通过 `gh event listen --resource <PR_URL> --event com.github.pull_request.check_suite.status.changed.v1` 配合 `gh pr checks` 确认检查全部通过后结束本轮任务，避免轮询刷屏与阻塞等待队列合入。
- 当开启不依赖未合入 PR 的新任务时，应当直接基于 `origin/main` 切新分支开发。
- 当新任务强依赖未合入的前置 PR 时，应当基于前置分支切新分支继续开发，通过 `gh event listen --resource <前置PR_URL> --event com.github.pull_request.state.changed.v1` 等待合入；确认前置 PR 已合入 `main` 后，执行 `git fetch -q origin main && git rebase --onto origin/main <前置分支>` 并以 `git push -q --force-with-lease` 推送。
- 使用 `gh event listen` 时，建连后必须立即读取一次 PR 当前状态以防建连前事件漏报；任务结束后及时执行 `gh event subscription delete <ID>` 释放账号订阅配额。
- 执行 `git push`、`git fetch`、`git pull` 时附加 `-q`，避免对象压缩进度条刷屏上下文。
