# 上下文地图（Context Map）

本仓库采用纯 Rust NSH 0.9.0 单体工作区，严格按 DMMF + VSA + CQRS 分层，表现层与本地业务底座通过强类型契约和网关端口解耦。

```mermaid
flowchart LR
    subgraph Client["客户端表现层 (client/*)"]
        App["client/app (Composition Root)"]
        Pages["client/pages"]
        Features["client/features"]
        Entities["client/entities"]
        Shared["client/shared (Liquid Glass UI)"]
    end

    subgraph Boundary["契约与网关边界"]
        Contracts["contracts/* (Commands / Queries / DTO)"]
        GwPort["gateway/port"]
        GwTrans["gateway/transports (inproc / fake)"]
        GwFakes["gateway/fakes (Stateful Fakes)"]
    end

    subgraph Backend["本地业务与媒体底座 (backend/*)"]
        Catalog["backend/contexts/catalog (上游 ACL / SWR 缓存 / 过滤补页)"]
        Media["backend/contexts/media (回环代理 / 混淆解码 / 封面解密 LRU)"]
        Library["backend/contexts/library (追剧 / 不喜欢 / 双轨进度 / 偏好)"]
        Updater["backend/contexts/updater (签名更新编排)"]
        Platform["backend/platform (core / infra)"]
    end

    App --> Pages
    App --> GwTrans
    Pages --> Features
    Pages --> Entities
    Pages --> Shared
    Features --> Shared
    Entities --> Shared
    Features --> GwPort
    Entities --> GwPort
    GwPort --> Contracts
    GwTrans --> GwPort
    GwTrans --> GwFakes
    GwTrans --> Catalog
    GwTrans --> Media
    GwTrans --> Library
    GwTrans --> Updater
    Catalog --> Platform
    Media --> Platform
    Library --> Platform
    Updater --> Platform
```

## 限界上下文职责

| 上下文 | 核心职责 | 持久化策略 |
| --- | --- | --- |
| `catalog` | 上游 `dx150-edge-v1` 加密握手、明文快路径与直连白名单；发现、榜单、搜索、详情、分集与按集评论读模型；SWR 元数据缓存；本地过滤与有界自动补页（Filter-Refill） | SQLite / 文件配额 LRU 元数据缓存（可清空） |
| `media` | 5/30 分钟播放桶调度、`.v1` 清单解码、HEVC/H.264 选核、CDN 鉴权头注入、3600s 临期热换源、Windows 按需无转码 fMP4 重封装；AES-128-CBC 封面解密、RIFF 截断与满分辨率原件 + 按需缩略图双层 LRU 缓存 | 仅缓存解密封面图片，**严禁落盘任何视频流文件** |
| `library` | 免登录本地追剧、单/多标签组合不喜欢过滤、双轨观影进度（精确秒数 + 历史最高集数 + 更新水位）、主题与窗口/滚动位置状态记忆 | 本地结构化持久化（随应用留存） |
| `updater` | GitHub Release 签名更新清单检查、桌面端下载安装重启、Android 端更新跳转 | 无持久化 |

## 架构硬边界（由 `rules/arch/` 静态拦截）

1. `client/pages`、`client/features`、`client/entities` 与 `client/shared` 严禁直接依赖任何 `backend_*` Crate。
2. 业务视图层（`client/pages`、`client/features`、`client/entities`）严禁直接引入 `nsh_base` 控件，必须组合 `client/shared` 的 Liquid Glass 基础控件。
3. 业务视图层严禁硬编码原始颜色构造函数，统一消费语义 Theme Tokens。
4. `backend/contexts/*/domain` 严禁引入网络、文件系统或异步运行时 I/O 依赖。
