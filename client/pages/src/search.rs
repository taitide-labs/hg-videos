//! 搜索页：防 CJK 组合抢搜输入框、热门词/热门标签、实时联想与搜索结果。

use std::rc::Rc;

use client_entities::catalog_store::{CatalogStore, LoadState};
use client_entities::video_card::video_card;
use client_shared::tokens::is_desktop_layout;
use client_shared::ui::button::{ButtonVariant, action_button};
use client_shared::ui::chip::filter_chip;
use client_shared::ui::input::text_input;
use client_shared::ui::state_panel::{empty_state, error_state};
use client_shared::ui::surface::{card_container, section_header};
use contracts_catalog::queries::SearchHotResponse;
use contracts_catalog::types::VideoSummary;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::OpenDetailCallback;

/// 构建搜索页视图。
pub fn search_page(store: CatalogStore, on_open_detail: OpenDetailCallback) -> impl IntoElement {
    view()
        .flex_1()
        .min_h(px(0.0))
        .p_4()
        .gap_3()
        .child(section_header(
            "搜索",
            Some("检索短剧、漫剧标题、简介与标签".into()),
        ))
        .child(search_input_bar(store))
        .child(
            scroll().flex_1().child(
                view()
                    .w_full()
                    .gap_4()
                    .child(hot_section(store))
                    .child(suggestions_section(store))
                    .child(results_section(store, on_open_detail)),
            ),
        )
}

fn search_input_bar(store: CatalogStore) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(view().flex_1().min_w(px(0.0)).child(text_input(
            "输入剧名或标签关键词",
            store.search_query,
            "搜索关键词输入框",
            move |q| store.update_search_suggest(q),
            move |q| store.search_videos(q),
        )))
        .child(action_button("搜索", ButtonVariant::Primary, move || {
            let q = store.search_query.get_untracked();
            store.search_videos(&q);
        }))
}

fn hot_section(store: CatalogStore) -> impl IntoElement {
    view()
        .test_id("search-hot")
        .w_full()
        .gap_2()
        .child(dynamic(move || {
            let state = store.search_hot_state.get();
            untracked(move || render_hot_state(store, state))
        }))
}

fn render_hot_state(store: CatalogStore, state: LoadState<SearchHotResponse>) -> AnyElement {
    match state {
        LoadState::Idle | LoadState::Loading => view().into_element(),
        LoadState::Error(problem) => {
            error_state(&problem, move || store.load_search_hot()).into_element()
        }
        LoadState::Ready(hot) => {
            let mut kw_row = view().flex_row().flex_wrap().items_center().gap_2();
            for kw in hot.hot_keywords {
                let kw_label = kw.clone();
                let kw_sig = signal(kw.clone());
                kw_row = kw_row.child(filter_chip(
                    kw_label,
                    move || kw_sig.with(|target| store.search_query.with(|q| q == target)),
                    move || store.search_videos(&kw),
                ));
            }

            let mut tag_row = view().flex_row().flex_wrap().items_center().gap_2();
            for tag in hot.hot_tags {
                let tag_label = tag.clone();
                let tag_sig = signal(tag.clone());
                tag_row = tag_row.child(filter_chip(
                    tag_label,
                    move || tag_sig.with(|target| store.search_query.with(|q| q == target)),
                    move || store.search_videos(&tag),
                ));
            }

            card_container()
                .w_full()
                .gap_2()
                .child(
                    text("热门搜索")
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().muted_foreground),
                )
                .child(kw_row)
                .child(
                    text("热门标签")
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || theme().muted_foreground),
                )
                .child(tag_row)
                .into_element()
        }
    }
}

fn suggestions_section(store: CatalogStore) -> impl IntoElement {
    view().w_full().child(dynamic(move || {
        let suggestions = store.search_suggestions.get();
        untracked(move || {
            if suggestions.is_empty() {
                return view().into_element();
            }
            let mut list = card_container().w_full().gap_2().child(
                text("搜索联想")
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || theme().muted_foreground),
            );
            let mut row = view().flex_row().flex_wrap().gap_2();
            for item in suggestions {
                let label = item.clone();
                row = row.child(action_button(label, ButtonVariant::Secondary, move || {
                    store.search_videos(&item)
                }));
            }
            list = list.child(row);
            list.into_element()
        })
    }))
}

fn results_section(store: CatalogStore, on_open_detail: OpenDetailCallback) -> impl IntoElement {
    view()
        .test_id("search-results")
        .w_full()
        .gap_2()
        .child(dynamic(move || {
            let desktop = is_desktop_layout();
            let now_secs = store.now_secs();
            let state = store.search_results_state.get();
            let on_open = Rc::clone(&on_open_detail);
            untracked(move || render_results_state(store, state, now_secs, desktop, &on_open))
        }))
}

fn render_results_state(
    store: CatalogStore,
    state: LoadState<contracts_core::PageResponse<VideoSummary>>,
    now_secs: u64,
    desktop: bool,
    on_open: &OpenDetailCallback,
) -> AnyElement {
    match state {
        LoadState::Idle => card_container()
            .w_full()
            .child(
                text("输入关键词或点击热门词、标签开始搜索")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        LoadState::Loading => card_container()
            .w_full()
            .child(
                text("正在检索作品…")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        LoadState::Error(problem) => error_state(&problem, move || {
            let q = store.search_query.get_untracked();
            store.search_videos(&q);
        })
        .into_element(),
        LoadState::Ready(page) if page.items.is_empty() => empty_state(
            "未找到匹配作品",
            "可尝试缩短关键词或点击上方热门搜索词。",
            "清空搜索",
            move || {
                store.search_query.set(String::new());
                store.search_suggestions.set(Vec::new());
                store.search_results_state.set(LoadState::Idle);
            },
        )
        .into_element(),
        LoadState::Ready(page) => {
            let mut grid = if desktop {
                view().w_full().flex_row().flex_wrap().gap_3()
            } else {
                view().w_full().gap_3()
            };
            for item in &page.items {
                let cb = Rc::clone(on_open);
                let card = video_card(item, now_secs, None, move |id| cb(id, None, 0));
                let wrapped = if desktop {
                    view().w(px(276.0)).child(card)
                } else {
                    view().w_full().child(card)
                };
                grid = grid.child(wrapped);
            }
            view()
                .w_full()
                .gap_2()
                .child(section_header(
                    "搜索结果",
                    Some(format!("共 {} 部", page.total).into()),
                ))
                .child(grid)
                .into_element()
        }
    }
}
