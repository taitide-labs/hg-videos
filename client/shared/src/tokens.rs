//! 语义化动效、交互容差与平台尺寸令牌。

/// 常规悬停与按压反馈过渡时长（毫秒）。
pub const MOTION_FAST_MS: u32 = 120;
/// 联想词与轻量浮层展开过渡时长（毫秒）。
pub const MOTION_OVERLAY_MS: u32 = 160;
/// 播控栏自动隐藏与唤起过渡时长（毫秒）。
pub const MOTION_PLAYER_BAR_MS: u32 = 200;
/// 桌面端悬停意图触发预览前的防抖延迟（毫秒）。
pub const HOVER_PREVIEW_DELAY_MS: u32 = 350;
/// 移动端手势消歧触摸容差（逻辑像素）。
pub const GESTURE_SLOP_PX: f32 = 10.0;
/// 移动端最小主交互触控高度（逻辑像素，对齐 Android 48dp）。
pub const MOBILE_TOUCH_TARGET_PX: f32 = 48.0;
/// 桌面端标准紧凑按钮高度（逻辑像素）。
pub const DESKTOP_CONTROL_HEIGHT_PX: f32 = 34.0;
