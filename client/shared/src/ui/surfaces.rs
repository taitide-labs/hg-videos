//! Liquid Glass surfaces, badges, scrims, sheets, and toast banners.

use nsh_base::{sheet, theme};
use nsh_core::prelude::*;

use super::controls::{ButtonVariant, ControlSize, glass_button};
use super::motion::BASE_MS;
use super::tokens::{RADIUS_LG, RADIUS_MD, RADIUS_SM, RADIUS_XL, palette};

/// Semantic badge tones (always accompanied by text, never color alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeTone {
    /// Neutral metadata pill.
    Neutral,
    /// Coexisting "新片" badge.
    New,
    /// Coexisting "原创" badge.
    Original,
    /// Coexisting "热播" badge.
    Hot,
    /// Watch progress "有更新" badge.
    Update,
    /// Poster-overlaid dark scrim badge.
    PosterScrim,
}

/// Compact semantic badge with guaranteed WCAG 2.2 AA contrast.
pub fn glass_badge(label: impl Into<SharedString>, tone: BadgeTone) -> impl IntoElement {
    let text_val: SharedString = label.into();
    let (bg_color, fg_color) = match tone {
        BadgeTone::Neutral => (theme().muted, theme().muted_foreground),
        BadgeTone::New => (palette().badge_new, palette().on_scrim),
        BadgeTone::Original => (palette().badge_original, palette().on_scrim),
        BadgeTone::Hot => (palette().badge_hot, palette().on_scrim),
        BadgeTone::Update => (palette().badge_update, palette().on_scrim),
        BadgeTone::PosterScrim => (palette().scrim_badge, palette().on_scrim),
    };

    view()
        .px_2()
        .py(px(2.0))
        .rounded(px(RADIUS_SM))
        .bg(bg_color)
        .items_center()
        .justify_center()
        .child(
            text(text_val)
                .text_xs()
                .font_weight(FontWeight(500))
                .text_color(fg_color),
        )
}

/// Translucent Liquid Glass floating panel with hairline specular border.
pub fn glass_panel(content: impl IntoElement + 'static) -> impl IntoElement {
    view()
        .rounded(px(RADIUS_LG))
        .bg(move || palette().glass_surface)
        .border_1()
        .border_color(move || palette().glass_border)
        .p_4()
        .child(content)
}

/// Solid grouped card surface for settings and sidebars.
pub fn grouped_card(content: impl IntoElement + 'static) -> impl IntoElement {
    view()
        .rounded(px(RADIUS_LG))
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .p_4()
        .child(content)
}

/// Flex-expanding grouped surface for full-height sidebars and detail panels.
pub fn grouped_panel(content: impl IntoElement + 'static) -> impl IntoElement {
    view()
        .flex_1()
        .min_h_0()
        .w_full()
        .rounded(px(RADIUS_LG))
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .p_4()
        .child(content)
}

/// Adaptive dark bottom scrim over poster imagery guaranteeing >= 7:1 text legibility.
pub fn poster_bottom_scrim(content: impl IntoElement + 'static) -> impl IntoElement {
    view()
        .w_full()
        .px_2()
        .py_2()
        .bg(move || palette().scrim_bottom)
        .child(content)
}

/// Mobile bottom sheet / desktop side sheet wrapping `nsh_base::sheet()`.
pub fn glass_sheet(
    open: Signal<bool>,
    title: impl Into<SharedString>,
    content: impl IntoElement + 'static,
) -> impl IntoElement {
    let title_str: SharedString = title.into();
    let side = if is_desktop() {
        Placement::Right
    } else {
        Placement::Bottom
    };

    sheet()
        .open(move || Some(open.get()))
        .side(side)
        .close_on_escape(true)
        .close_on_backdrop_press(true)
        .close_on_swipe(!is_desktop())
        .grabber(!is_desktop())
        .accessibility_label(title_str.clone())
        .on_close(move || open.set(false))
        .backdrop_style(|s| s.bg(palette().scrim_bottom.opacity(0.55)))
        .popup_style(|s| {
            s.rounded(px(RADIUS_XL))
                .bg(move || palette().glass_surface)
                .border_1()
                .border_color(move || palette().glass_border)
                .p_4()
                .gap_3()
                .shadow_lg()
        })
        .child(
            view()
                .w_full()
                .gap_3()
                .child(
                    text(title_str)
                        .text_lg()
                        .font_weight(FontWeight(600))
                        .text_color(move || theme().foreground),
                )
                .child(content),
        )
}

/// Floating undo/status toast capsule.
pub fn glass_toast(
    message: impl Into<SharedString>,
    action_label: Option<SharedString>,
    on_action: impl Fn() + 'static,
    on_dismiss: impl Fn() + 'static,
) -> impl IntoElement {
    let msg: SharedString = message.into();
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .rounded(px(RADIUS_MD))
        .bg(move || palette().glass_surface)
        .border_1()
        .border_color(move || palette().glass_border)
        .shadow_lg()
        .transition_opacity()
        .duration(BASE_MS)
        .child(text(msg).text_sm().text_color(move || theme().foreground))
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .when_some(action_label, |v, act_lbl| {
                    v.child(glass_button(
                        act_lbl,
                        ButtonVariant::Secondary,
                        ControlSize::Sm,
                        on_action,
                    ))
                })
                .child(glass_button(
                    "关闭",
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    on_dismiss,
                )),
        )
}
