//! Cross-platform Liquid Glass application shell with desktop sidebar, mobile tab bar, and overlays.

use hg_client_features::dislike_sheet::tag_combo_dislike_sheet;
use hg_client_shared::ui::icons::{IconName, icon};
use hg_client_shared::ui::motion::INSTANT_MS;
use hg_client_shared::ui::surfaces::glass_toast;
use hg_client_shared::ui::tokens::{
    CONTROL_H_MOBILE, RADIUS_MD, apply_appearance, current_theme, install_liquid_glass_theme,
    palette,
};
use hg_contracts_library::NavSection;
use hg_gateway_port::GatewayHandle;
use nsh_core::element::desktop::title_bar;
use nsh_core::prelude::*;

use crate::discover::discover_page;
use crate::player::player_page;
use crate::rank::rank_page;
use crate::search::search_page;
use crate::settings::settings_page;
use crate::state::{AppRoute, AppState, theme_mode_to_code};

const NAV_ITEMS: [(NavSection, &str, IconName); 4] = [
    (NavSection::Discover, "发现", IconName::Discover),
    (NavSection::Rank, "排行榜", IconName::Rank),
    (NavSection::Search, "搜索", IconName::Search),
    (NavSection::Settings, "设置", IconName::Settings),
];

/// Mounts the complete HG Videos Liquid Glass application shell wired to `gateway`.
pub fn hg_videos_shell(gateway: GatewayHandle) -> impl IntoElement {
    install_liquid_glass_theme();

    let state = AppState::new(gateway);
    state.library.refresh();

    let hydrated = signal(false);
    let hydrate_state = state.clone();
    effect(move || {
        let prefs = hydrate_state
            .library
            .snapshot
            .with(|snap| snap.preferences.clone());
        apply_appearance(theme_mode_to_code(prefs.theme));
        if !hydrated.get_untracked() {
            hydrated.set(true);
            hydrate_state.hydrate_from_preferences(&prefs);
        }
    });

    if !is_desktop() {
        let back_state = state.clone();
        on_back_press(move || back_state.go_back());
    }

    let root_content = if is_desktop() {
        desktop_shell_layout(state.clone()).into_element()
    } else {
        mobile_shell_layout(state.clone()).into_element()
    };

    view()
        .flex_1()
        .size_full()
        .relative()
        .bg(move || current_theme().background)
        .text_color(move || current_theme().foreground)
        .child(root_content)
        .child(tag_combo_dislike_sheet(state.library.clone()))
        .child(global_toast_overlay(state))
}

fn desktop_shell_layout(state: AppState) -> impl IntoElement {
    let inset = title_bar();
    let top_inset: f32 = inset.top.into();
    let left_inset: f32 = inset.left.into();
    let right_inset: f32 = inset.right.into();
    let bar_h = top_inset.max(38.0);

    view()
        .flex_1()
        .size_full()
        .child(
            view()
                .w_full()
                .h(px(bar_h))
                .pl(px(left_inset.max(16.0)))
                .pr(px(right_inset.max(16.0)))
                .flex_row()
                .items_center()
                .justify_center()
                .bg(move || current_theme().sidebar)
                .border_b_1()
                .border_color(move || current_theme().sidebar_border)
                .window_drag(true)
                .child(
                    text("HG Videos")
                        .text_xs()
                        .font_weight(FontWeight(600))
                        .text_color(move || current_theme().muted_foreground),
                ),
        )
        .child(
            view()
                .flex_1()
                .w_full()
                .flex_row()
                .child(desktop_sidebar(&state))
                .child(route_workspace(state)),
        )
}

fn desktop_sidebar(state: &AppState) -> impl IntoElement {
    let mut nav_col = view().w_full().gap_1();
    for (section, label, icon_name) in NAV_ITEMS {
        nav_col = nav_col.child(sidebar_nav_item(state.clone(), section, label, icon_name));
    }

    view()
        .w(px(208.0))
        .h_full()
        .p_3()
        .gap_2()
        .bg(move || current_theme().sidebar)
        .border_r_1()
        .border_color(move || current_theme().sidebar_border)
        .child(nav_col)
}

fn sidebar_nav_item(
    state: AppState,
    section: NavSection,
    label: &'static str,
    icon_name: IconName,
) -> impl IntoElement {
    let route_sig = state.route;
    let click_state = state;

    view()
        .w_full()
        .min_h(px(36.0))
        .px_3()
        .py_2()
        .rounded(px(RADIUS_MD))
        .flex_row()
        .items_center()
        .gap_3()
        .transition_colors()
        .duration(INSTANT_MS)
        .ease_out()
        .bg(move || {
            if is_section_active(&route_sig.get(), section) {
                current_theme().sidebar_accent
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .hover(|s| s.bg(move || current_theme().sidebar_accent))
        .on_press(move || click_state.switch_section(section))
        .child(icon(icon_name, 16.0, move || {
            if is_section_active(&route_sig.get(), section) {
                current_theme().primary
            } else {
                current_theme().muted_foreground
            }
        }))
        .child(
            text(label)
                .text_sm()
                .font_weight(FontWeight(500))
                .text_color(move || {
                    if is_section_active(&route_sig.get(), section) {
                        current_theme().sidebar_accent_foreground
                    } else {
                        current_theme().sidebar_foreground
                    }
                }),
        )
}

fn mobile_shell_layout(state: AppState) -> impl IntoElement {
    let bar_state = state.clone();
    view()
        .flex_1()
        .size_full()
        .p_safe_area()
        .child(route_workspace(state))
        .child(dynamic(move || {
            if matches!(bar_state.route.get(), AppRoute::Player { .. }) {
                return view().into_element();
            }
            mobile_bottom_bar(&bar_state).into_element()
        }))
}

fn mobile_bottom_bar(state: &AppState) -> impl IntoElement {
    let mut row = view()
        .w_full()
        .min_h(px(CONTROL_H_MOBILE))
        .px_2()
        .py_1()
        .flex_row()
        .items_center()
        .justify_around()
        .bg(move || palette().glass_surface)
        .border_t_1()
        .border_color(move || palette().glass_border);

    for (section, label, icon_name) in NAV_ITEMS {
        let route_sig = state.route;
        let click_state = state.clone();
        row = row.child(
            view()
                .flex_1()
                .min_h(px(CONTROL_H_MOBILE))
                .items_center()
                .justify_center()
                .gap(px(2.0))
                .on_press(move || click_state.switch_section(section))
                .child(icon(icon_name, 18.0, move || {
                    if is_section_active(&route_sig.get(), section) {
                        current_theme().primary
                    } else {
                        current_theme().muted_foreground
                    }
                }))
                .child(text(label).text_xs().text_color(move || {
                    if is_section_active(&route_sig.get(), section) {
                        current_theme().primary
                    } else {
                        current_theme().muted_foreground
                    }
                })),
        );
    }

    row
}

fn route_workspace(state: AppState) -> impl IntoElement {
    view()
        .flex_1()
        .h_full()
        .child(dynamic(move || match state.route.get() {
            AppRoute::Section(NavSection::Discover) => discover_page(state.clone()).into_element(),
            AppRoute::Section(NavSection::Rank) => rank_page(state.clone()).into_element(),
            AppRoute::Section(NavSection::Search) => search_page(state.clone()).into_element(),
            AppRoute::Section(NavSection::Settings) => settings_page(state.clone()).into_element(),
            AppRoute::Player {
                drama_id,
                ep_num,
                title,
                ..
            } => player_page(state.clone(), drama_id, ep_num, title).into_element(),
        }))
}

fn global_toast_overlay(state: AppState) -> impl IntoElement {
    let toast_sig = state.library.toast;
    let undo_lib = state.library.clone();
    let dismiss_lib = state.library;

    view()
        .absolute()
        .bottom_4()
        .left_4()
        .right_4()
        .items_center()
        .child(dynamic(move || {
            let Some(banner) = toast_sig.get() else {
                return view().into_element();
            };
            let action_label = banner.undo_kind.map(|_| SharedString::from("撤销"));
            let on_undo = undo_lib.clone();
            let on_dismiss = dismiss_lib.clone();
            glass_toast(
                banner.message,
                action_label,
                move || on_undo.undo_toast(),
                move || on_dismiss.dismiss_toast(),
            )
            .into_element()
        }))
}

const fn is_section_active(route: &AppRoute, section: NavSection) -> bool {
    match route {
        AppRoute::Section(active) => matches!(
            (active, section),
            (NavSection::Discover, NavSection::Discover)
                | (NavSection::Rank, NavSection::Rank)
                | (NavSection::Search, NavSection::Search)
                | (NavSection::Settings, NavSection::Settings)
        ),
        AppRoute::Player { .. } => false,
    }
}
