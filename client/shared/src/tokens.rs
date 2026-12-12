//! 语义化动效、交互容差与平台尺寸令牌。

use nsh_core::prelude::{is_desktop, window};

/// 常规悬停与按压反馈过渡时长（毫秒）。
pub const MOTION_FAST_MS: u32 = 120;
/// 常规悬停与按压反馈过渡时长（浮点毫秒，供样式过渡使用）。
pub const MOTION_FAST_F32: f32 = 120.0;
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
/// 桌面端固定侧边栏宽度（逻辑像素）。
pub const DESKTOP_SIDEBAR_WIDTH_PX: f32 = 208.0;
/// 响应式宽屏布局切换阈值（逻辑像素）。
pub const DESKTOP_BREAKPOINT_PX: f32 = 720.0;

/// 判断当前是否应采用桌面端多栏宽屏布局。
#[must_use]
pub fn is_desktop_layout() -> bool {
    let width = window().width.0;
    if is_desktop() {
        width == 0.0 || width >= DESKTOP_BREAKPOINT_PX
    } else {
        width >= 768.0
    }
}

/// 按当前平台返回标准控件交互高度（桌面紧凑，移动保底 48dp）。
#[must_use]
pub fn control_height_px() -> f32 {
    if is_desktop() {
        DESKTOP_CONTROL_HEIGHT_PX
    } else {
        MOBILE_TOUCH_TARGET_PX
    }
}
