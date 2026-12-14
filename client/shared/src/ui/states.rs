//! UI Stack 5-state views: Loading skeletons, Empty, Sparse, and Error states.

use nsh_base::theme;
use nsh_core::prelude::*;

use super::controls::{ButtonVariant, ControlSize, glass_button};
use super::icons::{IconName, icon};
use super::tokens::{RADIUS_LG, RADIUS_SM};

/// 2:3 poster skeleton card matching real drama card geometry.
pub fn poster_skeleton_card() -> impl IntoElement {
    let pulse = !reduce_motion();
    view()
        .gap_2()
        .child(
            view()
                .w_full()
                .h(px(220.0))
                .rounded(px(RADIUS_LG))
                .bg(move || theme().muted)
                .when(pulse, Styled::animate_pulse),
        )
        .child(
            view()
                .w(px(132.0))
                .h(px(14.0))
                .rounded(px(RADIUS_SM))
                .bg(move || theme().muted)
                .when(pulse, Styled::animate_pulse),
        )
        .child(
            view()
                .w(px(88.0))
                .h(px(12.0))
                .rounded(px(RADIUS_SM))
                .bg(move || theme().muted)
                .when(pulse, Styled::animate_pulse),
        )
}

/// Grid of poster skeletons shown during initial loading.
pub fn loading_grid_skeleton(count: usize) -> impl IntoElement {
    let mut row = view().flex_row().flex_wrap().gap_4().p_4();
    for _ in 0..count {
        row = row.child(view().w(px(164.0)).child(poster_skeleton_card()));
    }
    row
}

/// Empty state view distinguishing upstream-empty from filter-hidden states.
pub fn empty_state_view(
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    action_label: Option<SharedString>,
    on_action: impl Fn() + 'static,
) -> impl IntoElement {
    let title_str: SharedString = title.into();
    let detail_str: SharedString = detail.into();
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p_8()
        .gap_3()
        .child(icon(IconName::Filter, 32.0, move || {
            theme().muted_foreground
        }))
        .child(
            text(title_str)
                .text_base()
                .font_weight(FontWeight(600))
                .text_color(move || theme().foreground),
        )
        .child(
            text(detail_str)
                .text_sm()
                .text_color(move || theme().muted_foreground),
        )
        .when_some(action_label, |v, lbl| {
            v.child(glass_button(
                lbl,
                ButtonVariant::Primary,
                ControlSize::Md,
                on_action,
            ))
        })
}

/// Normalized RFC 9457 error state with retry action.
pub fn error_state_view(
    message: impl Into<SharedString>,
    retryable: bool,
    on_retry: impl Fn() + 'static,
) -> impl IntoElement {
    let msg: SharedString = message.into();
    view()
        .flex_1()
        .items_center()
        .justify_center()
        .p_8()
        .gap_3()
        .child(icon(IconName::AlertTriangle, 32.0, move || {
            theme().destructive
        }))
        .child(
            text("加载遇到问题")
                .text_base()
                .font_weight(FontWeight(600))
                .text_color(move || theme().foreground),
        )
        .child(
            text(msg)
                .text_sm()
                .text_color(move || theme().muted_foreground),
        )
        .when(retryable, |v| {
            v.child(glass_button(
                "重试",
                ButtonVariant::Primary,
                ControlSize::Md,
                on_retry,
            ))
        })
}

/// Sparse-state footer hint when local filters hid items and upstream is exhausted.
pub fn sparse_footer_hint(filtered_out_count: usize) -> impl IntoElement {
    let label = if filtered_out_count > 0 {
        format!("已显示全部内容（已按屏蔽规则隐藏 {filtered_out_count} 部）")
    } else {
        "已显示全部内容".to_owned()
    };
    view()
        .w_full()
        .py_4()
        .items_center()
        .justify_center()
        .child(
            text(label)
                .text_xs()
                .text_color(move || theme().muted_foreground),
        )
}
