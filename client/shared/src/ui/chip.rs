//! 分类、排序与热门标签筛选胶囊控件。

use nsh_base::{button, theme};
use nsh_core::prelude::*;

use crate::tokens::{DESKTOP_CONTROL_HEIGHT_PX, MOBILE_TOUCH_TARGET_PX};

/// 构造可切换选中态的筛选胶囊。
pub fn filter_chip(
    label: impl IntoReactive<SharedString>,
    selected: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let height = if is_desktop() {
        DESKTOP_CONTROL_HEIGHT_PX
    } else {
        MOBILE_TOUCH_TARGET_PX
    };
    button()
        .selected(selected)
        .on_press(on_press)
        .h(px(height))
        .px_3()
        .items_center()
        .justify_center()
        .rounded(px(999.0))
        .border_1()
        .border_color(move || {
            if selected() {
                theme().primary
            } else {
                theme().border
            }
        })
        .bg(move || {
            if selected() {
                theme().primary
            } else {
                theme().card
            }
        })
        .hover(|s| s.opacity(0.9))
        .active(|s| s.opacity(0.75))
        .focus_visible(|s| s.outline(px(2.0)).outline_color(move || theme().ring))
        .child(text(label).text_sm().text_color(move || {
            if selected() {
                theme().primary_foreground
            } else {
                theme().card_foreground
            }
        }))
}
