//! 发现页：分类胶囊、排序筛选、原创开关与响应式视频卡片列表。

use std::rc::Rc;

use client_entities::catalog_store::{CatalogStore, LoadState};
use client_entities::video_card::video_card;
use client_shared::tokens::is_desktop_layout;
use client_shared::ui::chip::filter_chip;
use client_shared::ui::state_panel::{empty_state, error_state};
use client_shared::ui::surface::{card_container, section_header};
use contracts_catalog::types::{VideoCategory, VideoSort, VideoSummary};
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::OpenDetailCallback;

/// 构建发现页视图。
pub fn discover_page(store: CatalogStore, on_open_detail: OpenDetailCallback) -> impl IntoElement {
    view()
        .flex_1()
        .min_h(px(0.0))
        .p_4()
        .gap_3()
        .child(section_header(
            "发现",
            Some("短剧与漫剧免登录即点即看".into()),
        ))
        .child(filter_toolbar(store))
        .child(discover_body(store, on_open_detail))
}

fn filter_toolbar(store: CatalogStore) -> impl IntoElement {
    let mut category_row = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_2()
        .child(filter_chip(
            "全部",
            move || store.discover_category.get().is_none(),
            move || store.set_discover_category(None),
        ));

    for cat in VideoCategory::all() {
        category_row = category_row.child(filter_chip(
            cat.label(),
            move || store.discover_category.get() == Some(cat),
            move || store.set_discover_category(Some(cat)),
        ));
    }

    category_row = category_row.child(filter_chip(
        "原创",
        move || store.discover_original_only.get(),
        move || store.toggle_discover_original(),
    ));

    let mut sort_row = view().flex_row().flex_wrap().items_center().gap_2();
    for sort in VideoSort::all() {
        sort_row = sort_row.child(filter_chip(
            sort.label(),
            move || store.discover_sort.get() == sort,
            move || store.set_discover_sort(sort),
        ));
    }

    view()
        .test_id("discover-filters")
        .gap_2()
        .child(category_row)
        .child(sort_row)
}

fn discover_body(store: CatalogStore, on_open_detail: OpenDetailCallback) -> impl IntoElement {
    scroll()
        .flex_1()
        .child(view().w_full().gap_3().child(dynamic(move || {
            let desktop = is_desktop_layout();
            let now_secs = store.now_secs();
            let state = store.discover_state.get();
            let on_open = Rc::clone(&on_open_detail);
            untracked(move || render_discover_state(store, state, now_secs, desktop, &on_open))
        })))
}

fn render_discover_state(
    store: CatalogStore,
    state: LoadState<contracts_core::PageResponse<VideoSummary>>,
    now_secs: u64,
    desktop: bool,
    on_open: &OpenDetailCallback,
) -> AnyElement {
    match state {
        LoadState::Idle | LoadState::Loading => card_container()
            .child(
                text("正在加载作品列表…")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        LoadState::Error(problem) => {
            error_state(&problem, move || store.load_discover()).into_element()
        }
        LoadState::Ready(page) if page.items.is_empty() => empty_state(
            "暂无相关作品",
            "当前筛选条件或剧本下暂无可展示内容，可尝试重置筛选。",
            "重置筛选",
            move || {
                store.discover_category.set(None);
                store.discover_original_only.set(false);
                store.discover_sort.set(VideoSort::HotWindow);
                store.load_discover();
            },
        )
        .into_element(),
        LoadState::Ready(page) => render_cards_grid(&page.items, now_secs, desktop, on_open),
    }
}

fn render_cards_grid(
    items: &[VideoSummary],
    now_secs: u64,
    desktop: bool,
    on_open: &OpenDetailCallback,
) -> AnyElement {
    let mut container = if desktop {
        view().w_full().flex_row().flex_wrap().gap_3()
    } else {
        view().w_full().gap_3()
    };

    for item in items {
        let cb = Rc::clone(on_open);
        let card = video_card(item, now_secs, None, move |id| cb(id, None, 0));
        let wrapped = if desktop {
            view().w(px(276.0)).child(card)
        } else {
            view().w_full().child(card)
        };
        container = container.child(wrapped);
    }

    container.into_element()
}
