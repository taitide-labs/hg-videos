//! Settings page for appearance, cache stats & clearing, dislike/tag filters, and online updates.

use hg_client_entities::store::ToastBanner;
use hg_client_features::updater::check_for_app_update;
use hg_client_shared::ui::controls::{
    ButtonVariant, ControlSize, TabItem, glass_button, glass_tabs,
};
use hg_client_shared::ui::surfaces::grouped_card;
use hg_client_shared::ui::tokens::{RADIUS_SM, apply_appearance, current_theme};
use hg_contracts_library::ThemeMode;
use hg_contracts_media::CacheStats;
use nsh_core::prelude::*;

use crate::state::{AppState, format_bytes, theme_mode_to_code};

/// Renders the Settings page with appearance, cache, filter management, and updater cards.
pub fn settings_page(state: AppState) -> impl IntoElement {
    let cache_stats = signal(CacheStats::default());
    let clearing_cache = signal(false);

    let load_gw = state.gateway.clone();
    drop(spawn(async move {
        if let Ok(stats) = load_gw.api().get_cache_stats().await {
            cache_stats.set(stats);
        }
    }));

    view()
        .flex_1()
        .w_full()
        .bg(move || current_theme().background)
        .child(
            scroll().flex_1().child(
                view()
                    .w_full()
                    .max_w(px(760.0))
                    .p_4()
                    .gap_4()
                    .child(
                        text("设置")
                            .text_xl()
                            .font_weight(FontWeight(600))
                            .text_color(move || current_theme().foreground),
                    )
                    .child(appearance_card(state.clone()))
                    .child(cache_card(&state, cache_stats, clearing_cache))
                    .child(filter_management_card(state))
                    .child(update_card()),
            ),
        )
}

fn appearance_card(state: AppState) -> impl IntoElement {
    grouped_card(
        view()
            .w_full()
            .gap_3()
            .child(
                text("外观主题")
                    .text_base()
                    .font_weight(FontWeight(600))
                    .text_color(move || current_theme().foreground),
            )
            .child(
                text("切换浅色、深色或跟随系统外观。")
                    .text_xs()
                    .text_color(move || current_theme().muted_foreground),
            )
            .child(dynamic(move || {
                let current = state.library.snapshot.with(|s| s.preferences.theme);
                let s1 = state.clone();
                let s2 = state.clone();
                let s3 = state.clone();

                glass_tabs(
                    "外观主题选择",
                    vec![
                        TabItem {
                            title: "跟随系统".into(),
                            selected: current == ThemeMode::System,
                            on_press: Box::new(move || select_theme(&s1, ThemeMode::System)),
                        },
                        TabItem {
                            title: "浅色".into(),
                            selected: current == ThemeMode::Light,
                            on_press: Box::new(move || select_theme(&s2, ThemeMode::Light)),
                        },
                        TabItem {
                            title: "深色".into(),
                            selected: current == ThemeMode::Dark,
                            on_press: Box::new(move || select_theme(&s3, ThemeMode::Dark)),
                        },
                    ],
                )
                .into_element()
            })),
    )
}

fn select_theme(state: &AppState, mode: ThemeMode) {
    apply_appearance(theme_mode_to_code(mode));
    state.persist_preferences(|prefs| {
        prefs.theme = mode;
    });
}

fn cache_card(
    state: &AppState,
    cache_stats: Signal<CacheStats>,
    clearing: Signal<bool>,
) -> impl IntoElement {
    let gw = state.gateway.clone();
    let toast_sig = state.library.toast;

    grouped_card(
        view()
            .w_full()
            .gap_3()
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text("本地缓存")
                            .text_base()
                            .font_weight(FontWeight(600))
                            .text_color(move || current_theme().foreground),
                    )
                    .child(glass_button(
                        "清空缓存",
                        ButtonVariant::Secondary,
                        ControlSize::Sm,
                        move || {
                            if clearing.get() {
                                return;
                            }
                            clearing.set(true);
                            let api_gw = gw.clone();
                            drop(spawn(async move {
                                let res = api_gw.api().clear_cache().await;
                                clearing.set(false);
                                if let Ok(next) = res {
                                    cache_stats.set(next);
                                    toast_sig.set(Some(ToastBanner {
                                        message: "已清空元数据与封面缓存".to_owned(),
                                        undo_kind: None,
                                    }));
                                }
                            }));
                        },
                    )),
            )
            .child(
                text("在线流式播放，不缓存视频文件。仅缓存剧集元数据与解密封面以加快浏览。")
                    .text_xs()
                    .text_color(move || current_theme().muted_foreground),
            )
            .child(dynamic(move || {
                let stats = cache_stats.get();
                view()
                    .w_full()
                    .gap_2()
                    .child(stat_row(
                        "元数据缓存",
                        format!(
                            "{}（{} 条）",
                            format_bytes(stats.metadata_bytes),
                            stats.metadata_entries
                        ),
                    ))
                    .child(stat_row(
                        "高清封面缓存",
                        format_bytes(stats.cover_full_bytes),
                    ))
                    .child(stat_row(
                        "缩略图缓存",
                        format_bytes(stats.cover_thumb_bytes),
                    ))
                    .child(stat_row(
                        "总计 / 配额",
                        format!(
                            "{} / {}",
                            format_bytes(stats.total_bytes()),
                            format_bytes(stats.max_quota_bytes)
                        ),
                    ))
                    .into_element()
            })),
    )
}

fn stat_row(label: &'static str, value: String) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            text(label)
                .text_sm()
                .text_color(move || current_theme().muted_foreground),
        )
        .child(
            text(value)
                .text_sm()
                .font_family("monospace")
                .text_color(move || current_theme().foreground),
        )
}

fn filter_management_card(state: AppState) -> impl IntoElement {
    grouped_card(
        view()
            .w_full()
            .gap_3()
            .child(
                text("追剧与屏蔽规则管理")
                    .text_base()
                    .font_weight(FontWeight(600))
                    .text_color(move || current_theme().foreground),
            )
            .child(dynamic(move || {
                let snap = state.library.snapshot.get();
                let followed_count = snap.followed.len();
                let disliked_ids = snap.dislikes.drama_ids;
                let tag_filters = snap.dislikes.tag_filters;

                let mut drama_col = view().w_full().gap_2();
                for drama_id in &disliked_ids {
                    let id = *drama_id;
                    let lib = state.library.clone();
                    drama_col = drama_col.child(rule_row(
                        format!("已屏蔽剧集 #{id}"),
                        "恢复",
                        move || lib.remove_dislike_drama(id),
                    ));
                }

                let mut tag_col = view().w_full().gap_2();
                for filter in &tag_filters {
                    let filter_id = filter.id.clone();
                    let label = format!("标签组合：{}", filter.tags.join(" + "));
                    let lib = state.library.clone();
                    tag_col = tag_col.child(rule_row(label, "移除", move || {
                        lib.remove_dislike_tag_filter(filter_id.clone());
                    }));
                }

                view()
                    .w_full()
                    .gap_3()
                    .child(stat_row("已追剧数量", format!("{followed_count} 部")))
                    .child(
                        text("不喜欢的剧集")
                            .text_sm()
                            .font_weight(FontWeight(500))
                            .text_color(move || current_theme().foreground),
                    )
                    .when(disliked_ids.is_empty(), |col| {
                        col.child(
                            text("暂无屏蔽的剧集")
                                .text_xs()
                                .text_color(move || current_theme().muted_foreground),
                        )
                    })
                    .when(!disliked_ids.is_empty(), |col| col.child(drama_col))
                    .child(
                        text("标签组合屏蔽规则")
                            .text_sm()
                            .font_weight(FontWeight(500))
                            .text_color(move || current_theme().foreground),
                    )
                    .when(tag_filters.is_empty(), |col| {
                        col.child(
                            text("暂无标签组合屏蔽规则")
                                .text_xs()
                                .text_color(move || current_theme().muted_foreground),
                        )
                    })
                    .when(!tag_filters.is_empty(), |col| col.child(tag_col))
                    .into_element()
            })),
    )
}

fn rule_row(
    label: String,
    action_label: &'static str,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .w_full()
        .px_3()
        .py_2()
        .rounded(px(RADIUS_SM))
        .bg(move || current_theme().muted)
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            text(label)
                .text_sm()
                .text_color(move || current_theme().foreground),
        )
        .child(glass_button(
            action_label,
            ButtonVariant::Ghost,
            ControlSize::Sm,
            on_press,
        ))
}

fn update_card() -> impl IntoElement {
    let version = format!("当前版本 v{}", env!("CARGO_PKG_VERSION"));
    grouped_card(
        view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                view()
                    .gap_1()
                    .child(
                        text("应用更新")
                            .text_base()
                            .font_weight(FontWeight(600))
                            .text_color(move || current_theme().foreground),
                    )
                    .child(
                        text(version)
                            .text_xs()
                            .font_family("monospace")
                            .text_color(move || current_theme().muted_foreground),
                    ),
            )
            .child(glass_button(
                "检查更新",
                ButtonVariant::Primary,
                ControlSize::Md,
                check_for_app_update,
            )),
    )
}
