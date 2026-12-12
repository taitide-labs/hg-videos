//! 榜单页：热播榜、推荐榜与飙升榜切换展示。

use std::rc::Rc;

use client_entities::catalog_store::{CatalogStore, LoadState};
use client_entities::video_card::video_card;
use client_shared::tokens::is_desktop_layout;
use client_shared::ui::state_panel::{empty_state, error_state};
use client_shared::ui::surface::{card_container, section_header, tab_bar, tab_button};
use contracts_catalog::types::{RankKind, VideoSummary};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::OpenDetailCallback;

/// 构建榜单页视图。
pub fn ranks_page(store: CatalogStore, on_open_detail: OpenDetailCallback) -> impl IntoElement {
    let tabs = RankKind::all().into_iter().map(|kind| {
        tab_button(
            kind.label(),
            move || store.ranks_kind.get() == kind,
            move || store.set_ranks_kind(kind),
        )
    });

    view()
        .flex_1()
        .min_h(px(0.0))
        .p_4()
        .gap_3()
        .child(section_header(
            "排行榜",
            Some("按热度、推荐与飙升维度实时排序".into()),
        ))
        .child(tab_bar("榜单分类", tabs))
        .child(
            scroll()
                .flex_1()
                .child(view().w_full().gap_3().child(dynamic(move || {
                    let desktop = is_desktop_layout();
                    let now_secs = store.now_secs();
                    let state = store.ranks_state.get();
                    let on_open = Rc::clone(&on_open_detail);
                    untracked(move || render_ranks_state(store, state, now_secs, desktop, &on_open))
                }))),
        )
}

fn render_ranks_state(
    store: CatalogStore,
    state: LoadState<Vec<VideoSummary>>,
    now_secs: u64,
    desktop: bool,
    on_open: &OpenDetailCallback,
) -> AnyElement {
    match state {
        LoadState::Idle | LoadState::Loading => card_container()
            .child(
                text("正在加载榜单…")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        LoadState::Error(problem) => {
            error_state(&problem, move || store.load_ranks()).into_element()
        }
        LoadState::Ready(items) if items.is_empty() => empty_state(
            "暂无榜单数据",
            "当前剧目目录为空，可点击刷新重试。",
            "刷新榜单",
            move || store.load_ranks(),
        )
        .into_element(),
        LoadState::Ready(items) => {
            let mut list_view = if desktop {
                view().w_full().flex_row().flex_wrap().gap_3()
            } else {
                view().w_full().gap_3()
            };
            for (idx, item) in items.iter().enumerate() {
                let cb = Rc::clone(on_open);
                let card = video_card(item, now_secs, Some(idx + 1), move |id| cb(id, None, 0));
                let wrapped = if desktop {
                    view().w(px(276.0)).child(card)
                } else {
                    view().w_full().child(card)
                };
                list_view = list_view.child(wrapped);
            }
            list_view.into_element()
        }
    }
}
