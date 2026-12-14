---
name: project-explore-guide
description: 项目探索指南；描述仓库架构，提高检索效率，当需要熟悉仓库、或了解某项功能时使用。
---

## 检索原则

1. 优先列出目录，批量阅读文件，避免使用关键词搜索或分段读。该架构是基于 Domain Modeling Made Functional、VSA、CQRS 设计的，信噪比已非常高，只获取你需要的上下文。
2. 优先阅读文档。你可以完全信任文档，文档必须是先于代码修改的，保证永不过时。

项目的基本结构（仅描述核心，若有更好的设计请在任务开始前或完成后汇报关键决策）：

```text
.
├── mise.toml                                 # 统一命令网关
├── context-map.md                            # 上下文地图
├── docs/adr/                                 # 架构决策记录
├── rules/                                    # ast-grep 架构约束
├── contracts/                                # 南北向跨端契约
│   ├── core/                                 # [Cargo: lib] Request、Response、Stream Trait、ReleaseFlag 与通用错误码
│   └── <context>/                            # [Cargo: lib] 业务上下文契约
│       └── src/
│           ├── types.rs                      # 上下文共享 DTO、状态枚举与外显错误码
│           ├── commands/
│           │   └── <cmd>.rs                  # 写操作 Request 与 Response DTO
│           ├── queries/
│           │   └── <qry>.rs                  # 读操作 Request 与 Response DTO
│           └── streams/                      # [按需] 流式契约
│               └── <stream>.rs
├── gateway/                                  # 客户端通信边界
│   ├── port/                                 # [Cargo: lib] Gateway Port Trait 与抽象句柄，仅依赖 contracts/core
│   ├── transports/                           # [Cargo: lib] 客户端传输适配器，仅由二进制入口装配
│   │   └── src/
│   │       ├── router.rs                     # 按上下文分流的 Composite Router
│   │       ├── http.rs                       # [按需] HTTP 与 SSE 传输适配器
│   │       ├── rpc.rs                        # [按需] RPC 传输适配器
│   │       ├── ipc.rs                        # [按需] IPC 传输适配器
│   │       ├── inproc.rs                     # [按需] [feature: inproc] In-Proc 直连后端桥接
│   │       └── fake.rs                       # [feature: dev-fakes] 内存 Fake 分发器与故障注入
│   └── fakes/                                # [Cargo: lib] [feature: dev-fakes] 客户端开发态契约 Fake
│       └── src/
│           ├── contexts/<context>/
│           │   ├── state.rs                  # 上下文内存状态
│           │   ├── commands/
│           │   │   └── <cmd>.rs              # 写契约 Stateful Fake
│           │   ├── queries/
│           │   │   └── <qry>.rs              # 读契约 Stateful Fake
│           │   └── streams/                  # [按需] 推送流 Fake
│           │       └── <stream>.rs
│           └── seeds/
│               └── <scenario>.rs             # 联调 Seed 剧本
├── apps/                                     # 可执行二进制入口
│   ├── app/                                  # [Cargo: bin] [按需] NSH 跨平台客户端入口
│   │   └── src/
│   │       ├── main.rs                       # 进程入口
│   │       ├── composition.rs                # Composition Root，装配 Gateway、Router 与 Flag 源
│   │       └── wiring.rs                     # 传输路由与 Fake 装配配置
│   ├── cli/                                  # [Cargo: bin] [按需] CLI 入口
│   │   └── src/
│   │       ├── main.rs
│   │       └── commands/                     # 子命令实现
│   └── server/                               # [Cargo: bin] [按需] 独立后端服务入口
│       └── src/
│           └── main.rs
├── backend/                                  # 后端服务库
│   ├── db/
│   │   ├── migrations/                       # sqlx 增量迁移脚本
│   │   └── seeds/
│   │       └── <scenario>.sql                # 开发与容器测试 Seed
│   ├── platform/                             # 后端技术底座
│   │   ├── core/                             # [Cargo: lib] 无 I/O 原语，含 ID、Clock Trait、FlagReader Trait、分页
│   │   └── infra/                            # [Cargo: lib] sqlx 连接池、Event Bus、Tracing 与外部客户端
│   ├── app/                                  # [Cargo: lib] 后端应用装配层
│   │   └── src/
│   │       ├── composition.rs                # 全局 Composition Root（收口注册）
│   │       └── wiring.rs                     # 上游 Fake 与运行期装配配置
│   ├── transports/                           # [Cargo: lib] Inbound Transport 薄壳
│   │   └── src/
│   │       ├── http/                         # [按需] HTTP、SSE 与 WebSocket 路由分发
│   │       ├── rpc/                          # [按需] RPC 端点分发
│   │       ├── ipc/                          # [按需] IPC 端点分发
│   │       ├── inproc/                       # [按需] In-Proc 调用入口
│   │       └── mq/                           # [按需] MQ 消费者
│   └── contexts/<context>/                   # Bounded Context
│       ├── context.md                        # Ubiquitous Language 与上下文职责边界
│       ├── public/                           # [Cargo: lib] [按需] Published Language，东西向跨上下文契约
│       │   └── src/
│       │       ├── api.rs                    # [按需] 跨上下文同步调用契约
│       │       └── events.rs                 # [按需] 跨上下文 Domain Events
│       ├── domain/                           # [Cargo: lib] 无 I/O 领域内核
│       │   ├── src/
│       │   │   ├── primitives.rs             # Constrained Types、Smart Constructor 与校验错误
│       │   │   ├── <aggregate>.rs            # Aggregate 状态机 ADT、不变量与 Domain Error
│       │   │   └── <policy>.rs               # [按需] 跨切片无状态 Domain Policy
│       │   └── tests/                        # 领域测试（proptest / insta）
│       ├── features/                         # [Cargo: lib] 业务垂直切片
│       │   └── src/
│       │       ├── commands/<cmd>/           # CQRS 写切片（Worker 独占）
│       │       │   ├── endpoint.rs           # 协议无关契约入口与 DTO 边界映射
│       │       │   ├── types.rs              # Command、Workflow 状态 ADT、Error 与 Outbound Port Trait
│       │       │   ├── workflow.rs           # Functional Core，纯函数 Workflow 管道
│       │       │   ├── handler.rs            # Imperative Shell，编排 Port 与事务
│       │       │   └── tests.rs              # 单元测试
│       │       ├── queries/<qry>/            # CQRS 读切片，绕过领域模型直读（Worker 独占）
│       │       │   ├── endpoint.rs           # 协议无关契约入口与 DTO 边界映射
│       │       │   ├── types.rs              # Query、Read Model、Error 与读 Port Trait
│       │       │   ├── handler.rs            # Imperative Shell，编排只读查询
│       │       │   └── tests.rs              # 单元测试
│       │       └── streams/<stream>/         # [按需] 实时推送流切片
│       └── adapters/                         # [Cargo: lib] Outbound Adapters 与上下文装配
│           ├── src/
│           │   ├── persistence/
│           │   │   ├── repositories/
│           │   │   │   └── <aggregate>.rs    # sqlx Aggregate Repository（共享冻结）
│           │   │   └── queries/
│           │   │       └── <qry>.rs          # sqlx Read Model 查询实现（读切片 Worker 独占）
│           │   ├── upstreams/                # [按需] 外部服务与上游上下文 ACL（共享冻结）
│           │   │   └── <upstream>.rs
│           │   ├── fakes/                    # [按需] [feature: dev-fakes] 外部服务 Outbound Port Fake（共享冻结）
│           │   │   ├── upstreams/
│           │   │   │   └── <upstream>.rs     # 端口级 Stateful Fake 与故障注入
│           │   │   └── seeds/
│           │   │       └── <scenario>.rs     # 外部上游 Seed 剧本
│           │   └── composition.rs            # 上下文 Composition Root（收口注册）
│           └── tests/                        # 验收测试
└── client/                                   # NSH 跨平台界面库
    ├── DESIGN.md                             # 设计规范、交互约定与动效清单
    ├── pages/                                # [Cargo: lib] 页面路由与布局拼装
    │   └── src/
    │       └── <page>.rs
    ├── features/                             # [Cargo: lib] 写交互业务切片，对应 contracts/commands
    │   └── src/
    │       └── <feature>/
    │           ├── model.rs                  # Functional Core，交互状态机 ADT 与纯状态转移
    │           ├── api.rs                    # Imperative Shell，经 Gateway Port 发送写契约并映射 UI Error
    │           ├── ui.rs                     # NSH 交互组件与 Signal 绑定
    │           └── tests.rs                  # 单元测试
    ├── entities/                             # [Cargo: lib] 只读实体展示层，对应 contracts/queries 与 streams
    │   └── src/
    │       └── <entity>/
    │           ├── model.rs                  # Read Model
    │           ├── api.rs                    # 经 Gateway Port 拉取与订阅只读契约
    │           ├── store.rs                  # Signal 实体读缓存与失效管理
    │           ├── ui.rs                     # 纯展示组件
    │           └── tests.rs                  # 单元测试
    └── shared/                               # [Cargo: lib] 无业务设计系统与工具
        └── src/
            ├── flags/                        # 响应式 ReleaseFlag 只读上下文
            ├── ui/
            │   ├── tokens.rs                 # 语义化 Theme Tokens
            │   └── <primitive>.rs            # 无业务基础控件
            └── utils/                        # 纯工具函数
```
