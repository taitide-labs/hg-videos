# 全局视觉语言选用 Apple Liquid Glass

Status: accepted

面向 macOS、Windows 与 Android 的短剧平台以高饱和海报墙和沉浸式视频播放为核心场景，需要视觉界面退居幕后而非与剧集封面争夺注意力。我们确立 Apple Liquid Glass 作为唯一贯穿三端的视觉语言，以 OKLCH 中性低饱和画布、克制的半透明分层表面、同心圆角与弹簧物理动效托举内容。

## 备选方案

- **Material 3 Expressive**：动态色阶与大圆角容器在 Android 端亲和度高，但在桌面大屏高密度海报网格中容易与高饱和短剧封面形成色彩冲突，增加视觉噪音。

## 影响

- `client/DESIGN.md` 必须定义完整的 OKLCH 语义令牌、自适应海报底色的 WCAG 2.2 AA 对比度护栏、同心圆角阶梯及 `reduce_motion` 降级策略。
- 业务界面严禁出现原始色值或直接样式化 `nsh-base` 控件，统一通过 `client/shared` 提供的无业务 Liquid Glass 基础控件层组合。
