---
name: init-project-env
description: 初始化本地工具链、Git Hooks 与 GitHub 仓库治理配置；新创建或克隆的仓库时使用。
disable-model-invocation: true
---

## 1. 本地前置校验

- 确认本地已安装 `mise`、`gh` 与 `bun`。
- 确认 `gh` 激活的账号有效。
- 当 `.github/ruleset.json` 启用 `required_signatures` 时，校验 `git config --get commit.gpgsign` 是否为 `true`。

## 2. 激活工具链与 Git Hooks

在仓库根目录执行锁定安装并挂载静默 Git Hooks：

```sh
mise install --locked && mise run hooks
```

## 3. 同步 GitHub 仓库治理

执行 `./scripts/sync-github-env.ts --help` 确认使用方式。先执行 `--dry-run` 验证，判断是否执行同步。
