//! 页面通用容器、区块标题、页签栏、分割线与进度条控件。

use nsh_base::{button, progress, tab, tabs, theme};
use nsh_core::prelude::*;

use crate::tokens::{MOTION_FAST_F32, control_height_px};

/// 构造带语义化 `Header` 角色的区块标题栏。
pub fn section_header(
    title: impl IntoReactive<SharedString>,
    subtitle: Option<SharedString>,
) -> impl IntoElement {
    let mut header = view()
        .role(AccessibilityRole::Header)
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            text(title)
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().foreground),
        );
    if let Some(sub) = subtitle {
        header = header.child(
            text(sub)
                .text_xs()
                .text_color(move || theme().muted_foreground),
        );
    }
    header
}

/// 构造统一样式的只读卡片容器。
#[must_use]
pub fn card_container() -> View {
    view()
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .p_3()
        .gap_2()
}

/// 构造可点击的视频或历史条目卡片按钮（封装 `nsh_base::button` 与微交互动效）。
pub fn interactive_card(
    accessibility_label: impl Into<SharedString>,
    on_press: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl IntoElement {
    let base = button()
        .accessibility_label(accessibility_label.into())
        .on_press(on_press)
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().border)
        .bg(move || theme().card)
        .p_3()
        .gap_2()
        .hover(|s| s.bg(move || theme().accent))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring));

    if reduce_motion() {
        base.active(|s| s.opacity(0.85)).child(content)
    } else {
        base.transition_colors()
            .duration(MOTION_FAST_F32)
            .active(|s| s.opacity(0.85).scale(0.98))
            .child(content)
    }
}

/// 构造样式化页签按钮，配合 [`tab_bar`] 使用。
pub fn tab_button(
    label: impl IntoReactive<SharedString>,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> AnyElement {
    let height = control_height_px();
    tab()
        .selected(selected)
        .on_press(move |_: &()| on_press())
        .h(px(height))
        .px_3()
        .items_center()
        .justify_center()
        .rounded(move || theme().radius)
        .hover(|s| s.bg(move || theme().accent))
        .active(|s| s.opacity(0.8))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .selected_style(|s| s.bg(move || theme().background))
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if selected() {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
        .into_element()
}

/// 构造带背景指示条的横向页签容器。
pub fn tab_bar(
    accessibility_label: impl Into<SharedString>,
    children: impl IntoIterator<Item = AnyElement>,
) -> impl IntoElement {
    tabs()
        .accessibility_label(accessibility_label.into())
        .flex_row()
        .self_start()
        .gap_1()
        .p_1()
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .indicator_style(|s| {
            s.top_1()
                .bottom_1()
                .rounded(move || theme().radius)
                .bg(move || theme().background)
        })
        .children(children)
}

/// 构造 1px 水平分割线。
#[must_use]
pub fn divider() -> View {
    view().h(px(1.0)).w_full().bg(move || theme().border)
}

/// 构造样式化线性进度条（0.0 - 100.0）。
pub fn progress_bar(
    percent: impl Fn() -> f32 + Copy + 'static,
    accessibility_label: impl Into<SharedString>,
) -> impl IntoElement {
    progress()
        .value(percent)
        .accessibility_label(accessibility_label.into())
        .w_full()
        .track_style(|s| {
            s.h(px(6.0))
                .w_full()
                .rounded_full()
                .bg(move || theme().muted)
                .overflow_hidden()
        })
        .indicator_style(|s| s.h(px(6.0)).rounded_full().bg(move || theme().primary))
}
