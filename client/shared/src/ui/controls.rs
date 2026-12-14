//! Liquid Glass controls wrapping `nsh_base` primitives with semantic variants and motion.

use nsh_base::{
    button, context_menu, input, menu_item, menu_separator, slider, switch, tab, tabs, theme,
};
use nsh_core::prelude::*;

use super::icons::{IconName, icon};
use super::motion::{FAST_MS, INSTANT_MS};
use super::tokens::{
    CONTROL_H_DESKTOP, CONTROL_H_MOBILE, RADIUS_INSET, RADIUS_LG, RADIUS_MD, RADIUS_SM, palette,
};

/// Semantic button visual hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Principal commitment action (at most one per surface).
    Primary,
    /// Secondary muted surface button.
    Secondary,
    /// Bordered low-emphasis action.
    Outline,
    /// Quiet toolbar or inline action.
    Ghost,
    /// Destructive confirmation action.
    Danger,
}

/// Control size scale adapting across desktop and mobile touch targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSize {
    /// Compact desktop toolbar button.
    Sm,
    /// Standard button (`32pt` desktop, `48dp` mobile).
    Md,
    /// Prominent decision button.
    Lg,
}

impl ControlSize {
    fn height(self) -> f32 {
        if !is_desktop() {
            return CONTROL_H_MOBILE;
        }
        match self {
            Self::Sm => 28.0,
            Self::Md => CONTROL_H_DESKTOP,
            Self::Lg => 40.0,
        }
    }

    fn px_pad(self) -> f32 {
        match self {
            Self::Sm => 10.0,
            Self::Md => 14.0,
            Self::Lg => 18.0,
        }
    }

    fn icon_size(self) -> f32 {
        match self {
            Self::Sm => 14.0,
            Self::Md => 16.0,
            Self::Lg => 18.0,
        }
    }
}

fn button_bg(variant: ButtonVariant) -> AdaptiveColor {
    let t = theme();
    match variant {
        ButtonVariant::Primary => t.primary,
        ButtonVariant::Secondary => t.muted,
        ButtonVariant::Outline | ButtonVariant::Ghost => AdaptiveColor::TRANSPARENT,
        ButtonVariant::Danger => t.destructive,
    }
}

fn button_fg(variant: ButtonVariant) -> AdaptiveColor {
    let t = theme();
    match variant {
        ButtonVariant::Primary => t.primary_foreground,
        ButtonVariant::Secondary | ButtonVariant::Outline | ButtonVariant::Ghost => t.foreground,
        ButtonVariant::Danger => palette().destructive_foreground,
    }
}

/// Styled Liquid Glass button built strictly on `nsh_base::button()`.
pub fn glass_button(
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    size: ControlSize,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let label_str: SharedString = label.into();
    let h = size.height();
    let pad_x = size.px_pad();
    let has_border = matches!(variant, ButtonVariant::Outline);

    button()
        .accessibility_label(label_str.clone())
        .on_press(on_press)
        .min_h(px(h))
        .px(px(pad_x))
        .rounded(px(RADIUS_MD))
        .flex_row()
        .items_center()
        .justify_center()
        .gap_2()
        .bg(move || button_bg(variant))
        .when(has_border, |b| {
            b.border_1().border_color(move || theme().border)
        })
        .transition_colors()
        .duration(INSTANT_MS)
        .ease_out()
        .hover(move |s| {
            let hover_bg = match variant {
                ButtonVariant::Primary => theme().primary.opacity(0.9),
                ButtonVariant::Danger => theme().destructive.opacity(0.9),
                ButtonVariant::Secondary | ButtonVariant::Outline | ButtonVariant::Ghost => {
                    theme().muted
                }
            };
            s.bg(hover_bg)
        })
        .active(move |s| {
            let s = s.opacity(0.86);
            if reduce_motion() { s } else { s.scale(0.97) }
        })
        .focus_visible(|s| s.ring(px(2.0)).ring_color(move || theme().ring))
        .child(
            text(label_str)
                .text_sm()
                .font_weight(FontWeight(500))
                .text_color(move || button_fg(variant)),
        )
}

/// Square icon-only button with mandatory accessibility name and 48dp mobile hit target.
pub fn glass_icon_button(
    icon_name: IconName,
    a11y_label: impl Into<SharedString>,
    variant: ButtonVariant,
    size: ControlSize,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let h = size.height();
    let icon_sz = size.icon_size();
    let label_str: SharedString = a11y_label.into();

    button()
        .accessibility_label(label_str)
        .on_press(on_press)
        .size(px(h))
        .rounded(px(RADIUS_MD))
        .items_center()
        .justify_center()
        .bg(move || button_bg(variant))
        .transition_colors()
        .duration(INSTANT_MS)
        .ease_out()
        .hover(move |s| s.bg(theme().muted))
        .active(move |s| {
            let s = s.opacity(0.84);
            if reduce_motion() { s } else { s.scale(0.95) }
        })
        .focus_visible(|s| s.ring(px(2.0)).ring_color(move || theme().ring))
        .child(icon(icon_name, icon_sz, move || button_fg(variant)))
}

/// Single tab descriptor for `glass_tabs`.
pub struct TabItem {
    /// Tab display title.
    pub title: SharedString,
    /// Whether this tab is currently active.
    pub selected: bool,
    /// Callback fired when the tab is pressed.
    pub on_press: Box<dyn Fn() + 'static>,
}

/// Liquid Glass segmented tab bar wrapping `nsh_base::tabs()`.
pub fn glass_tabs(a11y_label: impl Into<SharedString>, items: Vec<TabItem>) -> impl IntoElement {
    let mut bar = tabs()
        .accessibility_label(a11y_label.into())
        .flex_row()
        .items_center()
        .p(px(2.0))
        .gap_1()
        .rounded(px(RADIUS_MD))
        .bg(move || theme().muted)
        .border_1()
        .border_color(move || theme().border);

    for TabItem {
        title,
        selected,
        on_press,
    } in items
    {
        let tab_h = if is_desktop() { 28.0 } else { 40.0 };
        bar = bar.child(
            tab()
                .selected(selected)
                .accessibility_label(title.clone())
                .on_press(on_press)
                .min_h(px(tab_h))
                .px_3()
                .rounded(px(RADIUS_INSET))
                .items_center()
                .justify_center()
                .transition_colors()
                .duration(FAST_MS)
                .ease_in_out()
                .bg(move || {
                    if selected {
                        theme().card
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                })
                .focus_visible(|s| s.ring(px(2.0)).ring_color(move || theme().ring))
                .child(
                    text(title)
                        .text_sm()
                        .font_weight(FontWeight(500))
                        .text_color(move || {
                            if selected {
                                theme().foreground
                            } else {
                                theme().muted_foreground
                            }
                        }),
                ),
        );
    }
    bar
}

/// Styled text input wrapping `nsh_base::input()`.
pub fn glass_input(
    value: Signal<String>,
    placeholder: impl Into<String>,
    on_submit: impl Fn(String) + 'static,
) -> impl IntoElement {
    let h = if is_desktop() { 36.0 } else { 48.0 };
    let ph: String = placeholder.into();
    input()
        .value(value)
        .placeholder(ph)
        .on_change(move |next: &str| value.set(next.to_owned()))
        .on_submit(move |submitted: &str| on_submit(submitted.to_owned()))
        .flex_1()
        .min_h(px(h))
        .px_3()
        .rounded(px(RADIUS_MD))
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .text_sm()
        .text_color(move || theme().foreground)
        .focus_visible(|s| s.ring(px(2.0)).ring_color(move || theme().ring))
}

/// Styled immediate-effect switch wrapping `nsh_base::switch()`.
pub fn glass_switch(
    label: impl Into<SharedString>,
    checked: Signal<bool>,
    on_toggle: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let label_str: SharedString = label.into();
    switch()
        .checked(checked)
        .accessibility_label(label_str.clone())
        .on_change(move |next: &bool| {
            checked.set(*next);
            on_toggle(*next);
        })
        .flex_row()
        .items_center()
        .gap_3()
        .track_style(|s| {
            s.w(px(44.0))
                .h(px(24.0))
                .p(px(2.0))
                .rounded_full()
                .bg(move || theme().muted)
                .transition_colors()
                .duration(FAST_MS)
                .checked(|c| c.bg(move || theme().primary))
        })
        .thumb_style(|s| {
            s.size(px(20.0))
                .rounded_full()
                .bg(move || theme().card)
                .shadow_sm()
                .transition_transform()
                .duration(FAST_MS)
                .checked(|c| c.translate_x(px(20.0)))
        })
        .child(
            text(label_str)
                .text_sm()
                .text_color(move || theme().foreground),
        )
}

/// Styled playback/volume slider wrapping `nsh_base::slider()`.
pub fn glass_slider(
    a11y_label: impl Into<SharedString>,
    value: Signal<f64>,
    min: f64,
    max: f64,
    step: f64,
    on_commit: impl Fn(f64) + 'static,
) -> impl IntoElement {
    let label_str: SharedString = a11y_label.into();
    slider()
        .accessibility_label(label_str)
        .min(min)
        .max(max)
        .step(step)
        .value(move || nsh_base::SliderValue::Single(value.get()))
        .on_change(move |v: &nsh_base::SliderValue| {
            if let nsh_base::SliderValue::Single(pos) = *v {
                value.set(pos);
            }
        })
        .on_change_end(move |v: &nsh_base::SliderValue| {
            if let nsh_base::SliderValue::Single(pos) = *v {
                value.set(pos);
                on_commit(pos);
            }
        })
        .flex_1()
        .h(px(if is_desktop() { 20.0 } else { 32.0 }))
        .items_center()
        .track_style(|s| s.h(px(4.0)).rounded_full().bg(move || theme().muted))
        .range_style(|s| s.h(px(4.0)).rounded_full().bg(move || theme().primary))
        .thumb_style(|s| {
            s.size(px(14.0))
                .rounded_full()
                .bg(move || theme().card)
                .border_2()
                .border_color(move || theme().primary)
                .shadow_sm()
        })
}

/// Action entry for `glass_context_menu`.
pub struct ContextAction {
    /// Menu label.
    pub label: SharedString,
    /// Leading icon.
    pub icon_name: IconName,
    /// Destructive styling flag.
    pub destructive: bool,
    /// Callback executed on selection.
    pub on_select: Box<dyn Fn() + 'static>,
}

/// Context menu wrapping `nsh_base::context_menu()` (right-click on desktop, 400ms hold on mobile).
pub fn glass_context_menu(
    trigger: impl IntoElement + 'static,
    actions: Vec<ContextAction>,
) -> impl IntoElement {
    let mut cm = context_menu().trigger(trigger).popup_style(|s| {
        s.min_w(px(208.0))
            .p_1()
            .rounded(px(RADIUS_LG))
            .border_1()
            .border_color(move || palette().glass_border)
            .bg(move || palette().glass_surface)
            .shadow_lg()
    });

    let last_idx = actions.len().saturating_sub(1);
    for (idx, act) in actions.into_iter().enumerate() {
        let destructive = act.destructive;
        let label = act.label;
        let icon_name = act.icon_name;
        let on_select = act.on_select;
        if destructive && idx == last_idx && idx > 0 {
            cm = cm.child(
                menu_separator()
                    .h(px(1.0))
                    .my_1()
                    .bg(move || theme().border),
            );
        }
        cm = cm.child(
            menu_item()
                .destructive(destructive)
                .accessibility_label(label.clone())
                .on_select(on_select)
                .flex_row()
                .items_center()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(px(RADIUS_SM))
                .hover(|s| s.bg(move || theme().muted))
                .active(|s| s.bg(move || theme().muted))
                .child(icon(icon_name, 15.0, move || {
                    if destructive {
                        theme().destructive
                    } else {
                        theme().foreground
                    }
                }))
                .child(text(label).text_sm().text_color(move || {
                    if destructive {
                        theme().destructive
                    } else {
                        theme().foreground
                    }
                })),
        );
    }
    cm
}
