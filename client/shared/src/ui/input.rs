//! 样式化文本输入控件，内置 CJK 输入法组合态保护（组合期内不触发抢搜）。

use nsh_base::{input, theme};
use nsh_core::prelude::*;

use crate::tokens::control_height_px;

/// 构造受控、符合 CJK 组合态安全的单行文本输入框。
pub fn text_input(
    placeholder: impl IntoReactive<String>,
    value: Signal<String>,
    accessibility_label: impl Into<SharedString>,
    on_committed_change: impl Fn(&str) + 'static,
    on_submit: impl Fn(&str) + 'static,
) -> impl IntoElement {
    let composing = signal(false);
    let height = control_height_px();
    let on_change_cb = std::rc::Rc::new(on_committed_change);
    let on_comp_cb = std::rc::Rc::clone(&on_change_cb);

    input()
        .value(move || value.get())
        .placeholder(placeholder)
        .placeholder_color(|| color(theme().muted_foreground))
        .caret_color(|| color(theme().primary))
        .label(accessibility_label.into())
        .return_key_type(ReturnKeyType::Search)
        .submit_behavior(SubmitBehavior::Submit)
        .on_composition_change(move |comp: &Composition| {
            let was_composing = composing.get_untracked();
            composing.set(comp.composing);
            if was_composing && !comp.composing {
                let committed = value.get_untracked();
                on_comp_cb(&committed);
            }
        })
        .on_change(move |text: &str| {
            value.set(text.to_owned());
            if !composing.get_untracked() {
                on_change_cb(text);
            }
        })
        .on_submit(move |text: &str| on_submit(text))
        .h(px(height))
        .min_w(px(0.0))
        .px_3()
        .text_sm()
        .text_color(move || theme().foreground)
        .bg(move || theme().card)
        .rounded(move || theme().radius)
        .border_1()
        .border_color(move || theme().input)
        .focus(|s| s.border_color(move || theme().ring))
}
