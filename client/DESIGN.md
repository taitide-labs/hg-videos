# HG Videos 设计系统规范（Apple Liquid Glass）

本规范是 `client/*` 的唯一视觉与交互事实源，严格遵循 [ADR-0001](../docs/adr/0001-visual-language-liquid-glass.md)、NSH Design Guides 与仓库 UI/UX 指南。所有业务页面与切片只能组合 `client/shared` 提供的无业务基础控件与语义令牌，严禁引入原始颜色字面量或直接样式化 `nsh-base` 控件。

## 1. 设计原则与平台定位

- **内容让渡优先**：短剧与漫剧海报本身色彩极度饱和，界面画布保持低饱和中性色，仅在悬浮导航、播控浮层与弹层上克制使用 Liquid Glass 半透明分层与细腻高光边线，绝不与封面争夺注意力。
- **拒绝廉价感与冗余信息**：不做首页海报轮播图，不堆砌解释性副标题与重复入口，不给每张卡片加厚重投影，不用红绿裸色或纯文本字符（`▾ ✕ ☰`）替代图标。
- **三端分层适配**：
  - **桌面端（macOS / Windows）**：键鼠与快捷键优先，自绘融合式无系统色条标题栏（保留原生窗口控制按钮安全区与拖拽区）、持久左侧精简导航栏（最小 184pt、默认 216pt、窗口收窄自动折叠为图标栏）、悬停微洗色、右键菜单与 macOS 完整应用菜单栏。
  - **移动端（Android）**：原生底部 Tab 栏与 `NavStack` 栈式导航，全部可触控热区严格 `>= 48 × 48dp`，长按呼出底部 `Sheet` 菜单，手势强制轴向锁定，完整响应 Android 系统返回键与安全区（`p_safe_area`）。

## 2. OKLCH 语义令牌与对比度护栏

全部主题色在 `client/shared/src/ui/tokens.rs` 中由 OKLCH 空间精确换算并集中注册到 NSH `Theme`：

| 语义角色 | Light (OKLCH) | Dark (OKLCH) | 用途与护栏 |
| --- | --- | --- | --- |
| `background` | `oklch(0.985 0.004 250)` | `oklch(0.135 0.008 255)` | 主画布底色，中性微冷，压住高饱和封面 |
| `foreground` | `oklch(0.185 0.012 255)` | `oklch(0.955 0.006 250)` | 主正文与标题，与 `background` 对比度 `>= 12:1` |
| `card` | `oklch(0.996 0.002 250)` | `oklch(0.178 0.010 255)` | 海报卡片与设置分组底面 |
| `glass_surface` | `oklch(0.985 0.005 250 / 0.78)` | `oklch(0.190 0.012 255 / 0.74)` | Liquid Glass 浮层（播控条、浮窗、标题栏） |
| `glass_border` | `oklch(0.99 0.002 250 / 0.55)` | `oklch(0.95 0.005 250 / 0.14)` | 1px 玻璃高光描边 |
| `muted` | `oklch(0.945 0.006 250)` | `oklch(0.225 0.010 255)` | 悬停洗色、次级按钮、骨架屏基底 |
| `muted_foreground` | `oklch(0.455 0.012 255)` | `oklch(0.695 0.010 250)` | 辅助元数据，对比度严格 `>= 4.5:1`（WCAG 2.2 AA） |
| `primary` | `oklch(0.565 0.195 255)` | `oklch(0.665 0.185 252)` | 唯一主强调色（苹果蓝系），单屏主按钮不超过 1 处 |
| `primary_foreground` | `oklch(0.99 0.002 250)` | `oklch(0.14 0.010 255)` | 主强调底面文字，对比度 `>= 4.5:1` |
| `destructive` | `oklch(0.575 0.215 25)` | `oklch(0.655 0.205 25)` | 清空缓存、删除过滤规则等破坏性操作 |
| `badge_new` | `oklch(0.585 0.165 155)` | `oklch(0.675 0.155 155)` | 「新片」角标（辅以文字，不单靠色彩） |
| `badge_original` | `oklch(0.565 0.180 285)` | `oklch(0.685 0.170 285)` | 「原创」角标 |
| `badge_hot` | `oklch(0.605 0.200 35)` | `oklch(0.705 0.190 38)` | 「热播」角标 |
| `scrim_bottom` | `oklch(0.10 0.008 255 / 0.82)` | `oklch(0.08 0.008 255 / 0.86)` | 海报底部渐变护栏，保障任意亮色封面上的白字对比度 `>= 7:1` |
| `scrim_badge` | `oklch(0.14 0.008 255 / 0.72)` | `oklch(0.12 0.008 255 / 0.78)` | 海报角标与进度胶囊背板，不受海报亮暗影响 |

### 自适应海报对比度护栏

- 所有叠加在封面图上的文字（集数状态、评分、观看进度、「有更新」胶囊）必须置于 `scrim_bottom` 渐变层或 `scrim_badge` 半透明暗底胶囊之上，严禁直接将浅色或深色裸字叠放于未知海报像素上。
- 海报角标最多同时展示「新片」「原创」「热播」三枚紧凑胶囊，统一采用圆角与等高字号，固定位于左上角对齐脊线。

## 3. 排版、同心圆角与空间节奏

- **字阶**：`text-xs` (12pt 元数据/角标)、`text-sm` (14pt 卡片标题/控件标签)、`text-base` (16pt 正文与移动端基础字号)、`text-lg` (18pt 区块标题)、`text-xl` (20pt 页面标题)。全界面不使用低于 12pt 的阅读文字。
- **等宽数字（Tabular Numerals）**：播放时间码（`01:24 / 03:45`）、倍速指示（`1.5x`）、评分（`9.2`）、集数（`第 12 集`）、排名序号（`01`）、缓存占用字节数一律使用等宽数字字体（`font_mono` / `tabular_nums`），杜绝数字变动引起布局抖动。
- **同心圆角阶梯**：遵循 `inner_radius = max(0, outer_radius - gap)`：
  - 外层浮窗 / 面板 / 底部抽屉：`16pt`（`radius_xl`）
  - 剧集海报卡片外框：`12pt`（`radius_lg`），内嵌角标与按钮距外边 `8pt` 时取 `6pt`（`radius_sm`）或 `rounded_full` 胶囊
  - 标准控件（按钮、输入框、分段控制器外框）：`10pt`（`radius_md`），分段控制器内部滑块距外框 `2pt` 时取 `8pt`（`radius_inset`）
- **统一图标族**：全部图标由 `client/shared/src/ui/icons.rs` 内置单一套 24×24 线性 SVG（统一 1.75px 描边，继承 `currentColor`），覆盖播放、暂停、音量、静音、全屏、画中画、倍速、搜索、筛选、追剧、不喜欢、返回、设置、更新、清空、展开、警告与刷新。

## 4. `client/shared` 无业务基础控件层

以下控件全部封装自 `nsh-base` 对应原语，仅暴露语义 `variant`、`size`、状态与插槽，不接受颜色或字号覆盖：

| 控件 | 底层 `nsh-base` 原语 | 语义变体与职责 |
| --- | --- | --- |
| `GlassButton` / `GlassIconButton` | `button()` | `Primary` / `Secondary` / `Ghost` / `Outline` / `Danger`；`Sm` (28pt) / `Md` (32pt 桌面、48dp 移动) / `Lg` (40pt)；自带按压缩放与焦点环 |
| `GlassTabs` / `SegmentedControl` | `tabs()` + `tab()` | 发现页类别/排序切换、榜单切换、播放页侧栏（简介/选集/评论） |
| `GlassInput` | `input()` | 搜索输入与防抖清除按钮、焦点外环 |
| `GlassSwitch` | `switch()` | 设置页开关项 |
| `GlassSlider` | `slider()` | 播放进度条与音量条（支持 1:1 指针跟随与磁吸微调） |
| `GlassContextMenu` / `GlassMenu` | `context_menu()` / `menu()` | 桌面右键 / 移动长按呼出「追剧」「不喜欢此剧」「按标签组合屏蔽」 |
| `GlassSheet` / `GlassDialog` | `sheet()` / `dialog()` | 移动端底部选集/倍速/过滤抽屉、桌面端标签组合屏蔽与缓存清空确认 |
| `GlassBadge` | 语义容器 | `Neutral` / `New` / `Original` / `Hot` / `Update` / `Accent` |
| `UiStackView` | 五态容器 | 统一承载 Loading（脉冲骨架屏）、Empty（引导操作）、Sparse（内容 + 提示）、Error（可重试 RFC 9457 文案）与 Ideal 态 |

## 5. 全屏动效清单（Motion Inventory）

动效令牌统一定义于 `client/shared/src/ui/motion.rs`：`instant = 120ms`、`fast = 180ms`、`base = 240ms`、`slow = 340ms`；弹簧参数 `SPRING_STRUCTURAL`（临界阻尼 `damping_ratio = 0.92`）、`SPRING_PLAYFUL`（轻回弹 `damping_ratio = 0.72`）。当 `reduce_motion()` 为真时，所有位移/缩放/脉冲降级为即时切换或极短淡入淡出。

| 界面 / 交互 | 状态变化 | 动效工具与令牌 | `reduce_motion` 降级 |
| --- | --- | --- | --- |
| 全局控件 | 悬停洗色 / 按压反馈 | `transition_colors` (`instant`, ease-out) + `transition_transform` (`fast`, `scale(0.97)`，图标按钮 `0.95`) | 保留颜色即时变化，取消缩放 |
| 全局导航与分段器 | 当前选中项切换 | `transition_colors` + 滑动选中指示器 (`base`, ease-in-out) | 即时切换选中背景 |
| 弹层（菜单/浮窗/对话框） | 打开与关闭 | `popup_starting_style` / `popup_ending_style`（缩放 `0.97 -> 1.0` + 透明度，`fast` 出 / `base` 进） | 即时显现与隐藏 |
| 移动端底部抽屉 | 拖拽与松手回弹 | `pan_values` 1:1 跟随 + 松手 `spring(SPRING_STRUCTURAL)`，随时可中断 | 即时落位 |
| 发现页 / 榜单卡片 | 桌面悬停意图延迟触发预览 | 320ms 意图延迟后封面微缩放 `1.015` + 简介玻璃浮层淡入（`base`）；滚动立刻取消 | 无缩放，即时显现简介浮层 |
| 发现页 / 榜单 / 搜索 | 骨架屏到真实内容过渡 | 骨架屏 `animate_pulse` 缓慢呼吸，真实数据到达时交叉淡入（`fast`） | 静态骨架占位，即时切换 |
| 追剧 / 屏蔽反馈 | 追剧星标切换与轻提示 | 追剧图标轻回弹 `SPRING_PLAYFUL`；底部 `Toast` 滑入并附带「撤销」按钮（`base`） | 无回弹，即时显示轻提示 |
| 播放页播控覆层 | 显隐与倍速/进度手势 | 静置 3 秒后播控栏透明度淡出（`base`）；点击/移动即时唤醒；双击/长按倍速徽章淡入（`instant`） | 即时显隐 |
| 播放页竖屏短剧切集 | 上下拖拽切换上一集/下一集 | 垂直轴向锁定拖拽 1:1 跟随，超过阈值后 `spring(SPRING_STRUCTURAL)` 吸附切集 | 按钮/手势即时切集 |
| 选集列表与评论区 | 切集高亮与评论加载 | 当前集胶囊颜色过渡（`fast`）；按集切换评论区淡入骨架屏后替换 | 即时切换 |

## 6. UI Stack 五态与渐进式加载策略

- **加载态（Loading）**：超过 120ms 才显式展示骨架屏以规避极快本地缓存命中时的闪烁；发现/榜单/搜索使用与真实卡片同比例的 2:3 竖版海报骨架网格，播放页先渲染首帧海报与标题骨架再挂载视频流。
- **空态（Empty）**：区分「上游无结果」与「已被本地不喜欢/标签规则全部隐藏」；后者明确显示被过滤条数并提供一键跳转过滤管理或撤销入口。
- **稀疏态（Sparse）**：当过滤后首屏不足时，由后端有界自动补页（`max_refill_pages`）补齐；若上游已耗尽且条目稀少，保持正常网格对齐并在底部给出「已显示全部结果（已过滤 N 部）」提示。
- **错误态（Error）**：统一展示 RFC 9457 归一后的平实中文说明（区分网络异常与上游数据异常），可重试错误提供主按钮「重试」。
- **理想态（Ideal）**：虚拟滚动列表回收零状态残留，顶部保留滚动锚定，跨页返回精准恢复原滚动位置。
