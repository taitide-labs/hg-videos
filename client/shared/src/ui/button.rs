//! 样式化操作按钮与导航按钮变体，自动适配桌面与移动端触控高度。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::tokens::{MOTION_FAST_F32, control_height_px};
use crate::ui::icon::{IconKind, icon_tinted};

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
    let height = control_height_px();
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
    let btn = button()
        .on_press(on_press)
        .h(px(height))
        .px_4()
        .items_center()
        .justify_center()
        .rounded(move || theme().radius)
        .bg(bg)
        .hover(|s| s.opacity(0.92))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .disabled_style(|s| s.opacity(0.45))
        .child(text(label).text_sm().text_color(fg));

    if reduce_motion() {
        btn.active(|s| s.opacity(0.78))
    } else {
        btn.transition_colors()
            .duration(MOTION_FAST_F32)
            .active(|s| s.opacity(0.78).scale(0.97))
    }
}

/// 构造带图标与文案的导航栏按钮，支持持久选中态。
pub fn nav_button(
    label: impl IntoReactive<SharedString>,
    icon_kind: IconKind,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let height = control_height_px();
    button()
        .selected(selected)
        .on_press(on_press)
        .h(px(height))
        .px_3()
        .flex_row()
        .items_center()
        .gap_2()
        .rounded(move || theme().radius)
        .bg(move || {
            if selected() {
                theme().accent
            } else {
                theme().background
            }
        })
        .hover(|s| s.bg(move || theme().muted))
        .active(|s| s.opacity(0.8))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(icon_tinted(icon_kind, 16.0, move || {
            if selected() {
                theme().accent_foreground
            } else {
                theme().muted_foreground
            }
        }))
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if selected() {
                        theme().accent_foreground
                    } else {
                        theme().foreground
                    }
                }),
        )
}

/// 构造带 SVG 图标与无障碍名称的紧凑控制按钮（用于播控栏与工具条）。
pub fn icon_action_button(
    label: impl IntoReactive<SharedString>,
    icon_kind: IconKind,
    accessibility_label: impl Into<SharedString>,
    variant: ButtonVariant,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let height = control_height_px();
    let bg = move || match variant {
        ButtonVariant::Primary => theme().primary,
        ButtonVariant::Secondary => theme().secondary,
        ButtonVariant::Ghost => theme().card,
    };
    let fg = move || match variant {
        ButtonVariant::Primary => theme().primary_foreground,
        ButtonVariant::Secondary => theme().secondary_foreground,
        ButtonVariant::Ghost => theme().foreground,
    };
    button()
        .accessibility_label(accessibility_label.into())
        .on_press(on_press)
        .h(px(height))
        .px_3()
        .flex_row()
        .items_center()
        .justify_center()
        .gap_1p5()
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().border)
        .bg(bg)
        .hover(|s| s.opacity(0.9))
        .active(|s| s.opacity(0.75))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(icon_tinted(icon_kind, 15.0, fg))
        .child(text(label).text_xs().text_color(fg))
}
