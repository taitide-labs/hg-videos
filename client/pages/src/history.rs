//! 观看历史页：展示本地续播进度并支持一键直达详情断点续播。

use std::rc::Rc;

use client_entities::catalog_store::{CatalogStore, LoadState};
use client_shared::format::format_duration;
use client_shared::ui::badge::{BadgeTone, pill_badge};
use client_shared::ui::state_panel::{empty_state, error_state};
use client_shared::ui::surface::{card_container, interactive_card, progress_bar, section_header};
use contracts_playback::types::WatchProgress;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::{GoDiscoverCallback, OpenDetailCallback};

/// 构建观看历史页视图。
pub fn history_page(
    store: CatalogStore,
    on_open_detail: OpenDetailCallback,
    on_go_discover: GoDiscoverCallback,
) -> impl IntoElement {
    view()
        .flex_1()
        .min_h(px(0.0))
        .p_4()
        .gap_3()
        .child(section_header(
            "观看历史",
            Some("本地续播锚点，支持一键恢复播放".into()),
        ))
        .child(
            scroll()
                .flex_1()
                .child(view().w_full().gap_3().child(dynamic(move || {
                    let state = store.history_state.get();
                    let on_open = Rc::clone(&on_open_detail);
                    let on_go = Rc::clone(&on_go_discover);
                    untracked(move || render_history_state(store, state, &on_open, on_go))
                }))),
        )
}

fn render_history_state(
    store: CatalogStore,
    state: LoadState<Vec<WatchProgress>>,
    on_open: &OpenDetailCallback,
    on_go_discover: GoDiscoverCallback,
) -> AnyElement {
    match state {
        LoadState::Idle | LoadState::Loading => card_container()
            .child(
                text("正在加载本地历史…")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        LoadState::Error(problem) => {
            error_state(&problem, move || store.load_history()).into_element()
        }
        LoadState::Ready(items) if items.is_empty() => empty_state(
            "暂无观看记录",
            "播放任意剧集后，续播位置会自动保存至此。",
            "去发现内容",
            move || on_go_discover(),
        )
        .into_element(),
        LoadState::Ready(items) => {
            let mut list_view = view().w_full().gap_3();
            for item in &items {
                let cb = Rc::clone(on_open);
                list_view = list_view.child(history_row(store, item, cb));
            }
            list_view.into_element()
        }
    }
}

fn history_row(
    store: CatalogStore,
    item: &WatchProgress,
    on_open: OpenDetailCallback,
) -> impl IntoElement {
    let video_id = item.video_id;
    let ep = item.ep;
    let position_seconds = item.position_seconds;
    let title = store.video_title(video_id);
    let ep_badge = format!("第 {} 集", ep.0);
    let time_label = format!(
        "续播至 {} / {}",
        format_duration(position_seconds),
        format_duration(item.duration_seconds)
    );
    let percent = if item.duration_seconds == 0 {
        0.0
    } else {
        (position_seconds as f32 / item.duration_seconds as f32) * 100.0
    };
    let accessible = format!("{title}，{ep_badge}，{time_label}");

    interactive_card(
        accessible,
        move || on_open(video_id, Some(ep), position_seconds),
        view()
            .w_full()
            .gap_2()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        text(title)
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .number_of_lines(1)
                            .flex_1()
                            .text_color(move || theme().card_foreground),
                    )
                    .child(pill_badge(ep_badge, BadgeTone::Primary)),
            )
            .child(progress_bar(move || percent, "已观看进度"))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text(time_label)
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(pill_badge("继续播放", BadgeTone::Accent)),
            ),
    )
}
