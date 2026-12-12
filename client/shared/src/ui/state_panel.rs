//! 统一的空态与 RFC 9457 错误重试状态面板。

use contracts_core::ProblemDetails;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::ui::badge::{BadgeTone, pill_badge};
use crate::ui::button::{ButtonVariant, action_button};

/// 构造统一空态引导面板。
pub fn empty_state(
    title: impl IntoReactive<SharedString>,
    description: impl IntoReactive<SharedString>,
    action_label: impl IntoReactive<SharedString>,
    on_action: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_1()
        .p_6()
        .items_center()
        .justify_center()
        .gap_3()
        .child(text(title).text_lg().text_color(move || theme().foreground))
        .child(
            text(description)
                .text_sm()
                .text_color(move || theme().muted_foreground),
        )
        .child(action_button(
            action_label,
            ButtonVariant::Secondary,
            on_action,
        ))
}

/// 构造基于 RFC 9457 `ProblemDetails` 的错误反馈面板。
pub fn error_state(problem: &ProblemDetails, on_retry: impl Fn() + 'static) -> impl IntoElement {
    let status_tag = format!("HTTP {}", problem.status);
    let title = problem.title.clone();
    let detail = problem.detail.clone();
    let retryable = problem.retryable;

    let mut container = view()
        .flex_1()
        .p_6()
        .items_center()
        .justify_center()
        .gap_3()
        .child(pill_badge(status_tag, BadgeTone::Destructive))
        .child(text(title).text_lg().text_color(move || theme().foreground))
        .child(
            text(detail)
                .text_sm()
                .text_color(move || theme().muted_foreground),
        );

    if retryable {
        container = container.child(action_button("重新加载", ButtonVariant::Primary, on_retry));
    }

    container
}
