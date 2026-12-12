//! 样式化操作按钮变体，自动适配桌面与移动端触控高度。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::tokens::{DESKTOP_CONTROL_HEIGHT_PX, MOBILE_TOUCH_TARGET_PX};

/// 按钮视觉层级变体。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    /// 主操作按钮。
    Primary,
    /// 次级容器按钮。
    Secondary,
    /// 轻量幽灵按钮。
    Ghost,
}

/// 构造统一视觉与交互反馈的应用按钮。
pub fn action_button(
    label: impl IntoReactive<SharedString>,
    variant: ButtonVariant,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let height = if is_desktop() {
        DESKTOP_CONTROL_HEIGHT_PX
    } else {
        MOBILE_TOUCH_TARGET_PX
    };
    let bg = move || match variant {
        ButtonVariant::Primary => theme().primary,
        ButtonVariant::Secondary => theme().secondary,
        ButtonVariant::Ghost => theme().background,
    };
    let fg = move || match variant {
        ButtonVariant::Primary => theme().primary_foreground,
        ButtonVariant::Secondary => theme().secondary_foreground,
        ButtonVariant::Ghost => theme().foreground,
    };
    button()
        .on_press(on_press)
        .h(px(height))
        .px_4()
        .items_center()
        .justify_center()
        .rounded(move || theme().radius)
        .bg(bg)
        .hover(|s| s.opacity(0.92))
        .active(|s| s.opacity(0.78))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.45))
        .child(text(label).text_sm().text_color(fg))
}
