//! Discover page with same-page ShortDrama/ComicDrama toggle, sort tabs, and virtualized poster grid.

use std::time::Duration;

use hg_client_entities::drama_card::drama_card_view;
use hg_client_shared::ui::controls::{TabItem, glass_tabs};
use hg_client_shared::ui::motion::LOADING_DELAY_MS;
use hg_client_shared::ui::states::{
    empty_state_view, error_state_view, loading_grid_skeleton, sparse_footer_hint,
};
use hg_client_shared::ui::tokens::current_theme;
use hg_contracts_catalog::{CategoryKind, DiscoverQuery, DiscoverSort, DramaCard};
use hg_contracts_core::PageRequest;
use hg_contracts_library::NavSection;
use nsh_core::prelude::*;

use crate::state::{AppState, responsive_grid_columns};

const PAGE_SIZE: u32 = 24;
const TARGET_VISIBLE_COUNT: usize = 16;
const MAX_REFILL_PAGES: u32 = 3;

#[derive(Clone, Copy)]
struct DiscoverFeedState {
    items: Signal<Vec<DramaCard>>,
    next_page: Signal<u32>,
    exhausted: Signal<bool>,
    filtered_out: Signal<usize>,
    loading: Signal<bool>,
    show_skeleton: Signal<bool>,
    loading_more: Signal<bool>,
    error: Signal<Option<(String, bool)>>,
    request_gen: Signal<u64>,
    retry_tick: Signal<u64>,
}

impl DiscoverFeedState {
    fn new() -> Self {
        Self {
            items: signal(Vec::new()),
            next_page: signal(1),
            exhausted: signal(false),
            filtered_out: signal(0),
            loading: signal(false),
            show_skeleton: signal(false),
            loading_more: signal(false),
            error: signal(None),
            request_gen: signal(0),
            retry_tick: signal(0),
        }
    }
}

/// Renders the Discover page with primary category & sort controls and a virtualized poster grid.
pub fn discover_page(state: AppState) -> impl IntoElement {
    let feed = DiscoverFeedState::new();
    let list_ref = element_ref();

    attach_discover_fetch_effect(&state, &feed, list_ref);

    let header = discover_toolbar(state.clone());
    let body = discover_body(state, feed, list_ref);

    view()
        .flex_1()
        .w_full()
        .bg(move || current_theme().background)
        .child(header)
        .child(body)
}

fn attach_discover_fetch_effect(state: &AppState, feed: &DiscoverFeedState, list_ref: ElementRef) {
    let fx_state = state.clone();
    let fx_feed = *feed;
    effect(move || {
        let category = fx_state.discover_category.get();
        let sort = fx_state.discover_sort.get();
        let _lib_ver = fx_state.library.version.get();
        let _retry = fx_feed.retry_tick.get();

        let next_gen = fx_feed.request_gen.get_untracked().saturating_add(1);
        fx_feed.request_gen.set(next_gen);
        fx_feed.loading.set(true);
        fx_feed.loading_more.set(false);
        fx_feed.error.set(None);
        fx_feed.show_skeleton.set(false);

        schedule_delayed_skeleton(
            fx_feed.loading,
            fx_feed.show_skeleton,
            fx_feed.request_gen,
            next_gen,
        );

        let gateway = fx_state.gateway.clone();
        let hover = fx_state.hover_preview.clone();
        let scroll_key = discover_scroll_key(category, sort);
        let saved_offset = fx_state.scroll_offset_for(&scroll_key);
        let feed_handle = fx_feed;

        drop(spawn(async move {
            let query = DiscoverQuery {
                category,
                sort,
                page: PageRequest {
                    page: 1,
                    size: PAGE_SIZE,
                },
                target_visible_count: TARGET_VISIBLE_COUNT,
                max_refill_pages: MAX_REFILL_PAGES,
            };
            let result = gateway.api().list_discover(query).await;
            if feed_handle.request_gen.get() != next_gen {
                return;
            }
            feed_handle.loading.set(false);
            feed_handle.show_skeleton.set(false);

            match result {
                Ok(page) => {
                    let ids: Vec<i64> = page.items.iter().map(|c| c.id).collect();
                    feed_handle.items.set(page.items);
                    feed_handle
                        .next_page
                        .set(page.page_info.page.saturating_add(1));
                    feed_handle
                        .exhausted
                        .set(page.exhausted || !page.page_info.has_more());
                    feed_handle.filtered_out.set(page.filtered_out_count);
                    hover.prefetch_batch(&ids);
                    if saved_offset > 1.0 {
                        list_ref.scroll_to_offset(px(saved_offset), false);
                    }
                }
                Err(err) => {
                    feed_handle
                        .error
                        .set(Some((err.user_message().to_owned(), err.is_retryable())));
                }
            }
        }));
    });
}

fn schedule_delayed_skeleton(
    loading: Signal<bool>,
    show_skeleton: Signal<bool>,
    request_gen: Signal<u64>,
    expected_gen: u64,
) {
    drop(set_timeout(
        Duration::from_millis(LOADING_DELAY_MS),
        move || {
            if request_gen.get() == expected_gen && loading.get() {
                show_skeleton.set(true);
            }
        },
    ));
}

fn discover_toolbar(state: AppState) -> impl IntoElement {
    let cat_state = state.clone();
    let sort_state = state;

    view()
        .w_full()
        .px_4()
        .py_3()
        .flex_row()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_3()
        .border_b_1()
        .border_color(move || current_theme().border)
        .child(dynamic(move || {
            let active_cat = cat_state.discover_category.get();
            let s1 = cat_state.clone();
            let s2 = cat_state.clone();
            glass_tabs(
                "频道分类",
                vec![
                    TabItem {
                        title: CategoryKind::ShortDrama.label().into(),
                        selected: active_cat == CategoryKind::ShortDrama,
                        on_press: Box::new(move || {
                            s1.set_discover_category(CategoryKind::ShortDrama);
                        }),
                    },
                    TabItem {
                        title: CategoryKind::ComicDrama.label().into(),
                        selected: active_cat == CategoryKind::ComicDrama,
                        on_press: Box::new(move || {
                            s2.set_discover_category(CategoryKind::ComicDrama);
                        }),
                    },
                ],
            )
            .into_element()
        }))
        .child(dynamic(move || {
            let active_sort = sort_state.discover_sort.get();
            let s1 = sort_state.clone();
            let s2 = sort_state.clone();
            glass_tabs(
                "排序方式",
                vec![
                    TabItem {
                        title: DiscoverSort::Latest.label().into(),
                        selected: active_sort == DiscoverSort::Latest,
                        on_press: Box::new(move || {
                            s1.set_discover_sort(DiscoverSort::Latest);
                        }),
                    },
                    TabItem {
                        title: DiscoverSort::HotWindow.label().into(),
                        selected: active_sort == DiscoverSort::HotWindow,
                        on_press: Box::new(move || {
                            s2.set_discover_sort(DiscoverSort::HotWindow);
                        }),
                    },
                ],
            )
            .into_element()
        }))
}

fn discover_body(
    state: AppState,
    feed: DiscoverFeedState,
    list_ref: ElementRef,
) -> impl IntoElement {
    let cols_memo = computed(move || {
        let width: f32 = window().width.into();
        responsive_grid_columns(width)
    });

    view().flex_1().w_full().child(dynamic(move || {
        let is_loading = feed.loading.get();
        let show_skel = feed.show_skeleton.get();
        let is_empty = feed.items.with(Vec::is_empty);

        if is_loading && is_empty {
            if show_skel {
                return loading_grid_skeleton(8).into_element();
            }
            return view().flex_1().into_element();
        }

        if let Some((msg, retryable)) = feed.error.get()
            && is_empty
        {
            let retry_sig = feed.retry_tick;
            return error_state_view(msg, retryable, move || {
                retry_sig.update(|t| *t = t.saturating_add(1));
            })
            .into_element();
        }

        if is_empty {
            let hidden = feed.filtered_out.get();
            return discover_empty_view(state.clone(), hidden).into_element();
        }

        let cols = cols_memo.get();
        discover_grid_list(&state, feed, list_ref, cols).into_element()
    }))
}

fn discover_empty_view(state: AppState, hidden: usize) -> AnyElement {
    if hidden > 0 {
        empty_state_view(
            "当前筛选下暂无可展示内容",
            format!("已按你的屏蔽规则隐藏 {hidden} 部剧集，可在设置中调整屏蔽规则。"),
            Some("管理屏蔽规则".into()),
            move || state.switch_section(NavSection::Settings),
        )
        .into_element()
    } else {
        empty_state_view(
            "暂时没有更多内容",
            "请稍后重试或切换其他频道与排序方式。",
            None,
            || {},
        )
        .into_element()
    }
}

fn discover_grid_list(
    state: &AppState,
    feed: DiscoverFeedState,
    list_ref: ElementRef,
    cols: u32,
) -> impl IntoElement {
    let items_sig = feed.items;
    let key_items = feed.items;
    let row_state = state.clone();
    let load_more_state = state.clone();
    let load_more_feed = feed;
    let drag_hover = state.hover_preview.clone();
    let end_hover = state.hover_preview.clone();
    let scroll_state = state.clone();
    let footer_exhausted = feed.exhausted;
    let footer_filtered = feed.filtered_out;

    list(
        move || items_sig.with(Vec::len),
        move |at| {
            let cell_state = row_state.clone();
            dynamic(move || {
                let idx = at.index();
                let Some(card) = items_sig.with(|list| list.get(idx).cloned()) else {
                    return view().into_element();
                };
                render_discover_card(&cell_state, &card).into_element()
            })
        },
    )
    .key_at(move |idx| key_items.with(|list| list.get(idx).map_or(idx as i64, |c| c.id)))
    .columns(cols)
    .row_gap(px(16.0))
    .column_gap(px(16.0))
    .content_padding(px(16.0))
    .estimated_item_size(px(310.0))
    .footer(dynamic(move || {
        if footer_exhausted.get() {
            sparse_footer_hint(footer_filtered.get()).into_element()
        } else {
            view().h(px(16.0)).into_element()
        }
    }))
    .on_load_more(move || {
        trigger_load_more(&load_more_state, &load_more_feed);
    })
    .on_scroll_drag_start(move |_: &Point<Points>| {
        drag_hover.on_scroll_start();
    })
    .on_scroll_end(move |pt: &Point<Points>| {
        end_hover.on_scroll_end();
        let key = discover_scroll_key(
            scroll_state.discover_category.get(),
            scroll_state.discover_sort.get(),
        );
        scroll_state.set_scroll_offset(&key, pt.y.into());
    })
    .flex_1()
    .element_ref(&list_ref)
}

fn render_discover_card(state: &AppState, card: &DramaCard) -> AnyElement {
    let progress = state.library.progress_for(card.id);
    let is_followed = state.library.is_followed(card.id);
    let preview_url = state.hover_preview.active_url_for(card.id);

    let open_state = state.clone();
    let open_card = card.clone();
    let enter_hover = state.hover_preview.clone();
    let leave_hover = state.hover_preview.clone();
    let follow_lib = state.library.clone();
    let dislike_lib = state.library.clone();
    let tag_lib = state.library.clone();

    drama_card_view(
        card,
        progress.as_ref(),
        is_followed,
        preview_url,
        move |_| open_state.open_player_from_card(&open_card),
        move |hovered| enter_hover.on_hover_enter(&hovered),
        move |id| leave_hover.on_hover_leave(id),
        move |target| follow_lib.toggle_follow(&target),
        move |target| dislike_lib.dislike_drama(&target),
        move |target| tag_lib.open_tag_filter(target),
    )
    .into_element()
}

fn trigger_load_more(state: &AppState, feed: &DiscoverFeedState) {
    if feed.loading.get() || feed.loading_more.get() || feed.exhausted.get() {
        return;
    }
    feed.loading_more.set(true);
    let expected_gen = feed.request_gen.get();
    let category = state.discover_category.get();
    let sort = state.discover_sort.get();
    let page_num = feed.next_page.get();
    let gateway = state.gateway.clone();
    let hover = state.hover_preview.clone();
    let feed_handle = *feed;

    drop(spawn(async move {
        let query = DiscoverQuery {
            category,
            sort,
            page: PageRequest {
                page: page_num,
                size: PAGE_SIZE,
            },
            target_visible_count: TARGET_VISIBLE_COUNT,
            max_refill_pages: MAX_REFILL_PAGES,
        };
        let result = gateway.api().list_discover(query).await;
        if feed_handle.request_gen.get() != expected_gen {
            return;
        }
        feed_handle.loading_more.set(false);
        if let Ok(page) = result {
            let new_ids: Vec<i64> = page.items.iter().map(|c| c.id).collect();
            feed_handle.items.update(|existing| {
                for card in page.items {
                    if !existing.iter().any(|item| item.id == card.id) {
                        existing.push(card);
                    }
                }
            });
            feed_handle
                .next_page
                .set(page.page_info.page.saturating_add(1));
            feed_handle
                .exhausted
                .set(page.exhausted || !page.page_info.has_more());
            feed_handle
                .filtered_out
                .update(|c| *c = c.saturating_add(page.filtered_out_count));
            hover.prefetch_batch(&new_ids);
        }
    }));
}

fn discover_scroll_key(category: CategoryKind, sort: DiscoverSort) -> String {
    format!("discover:{}:{}", category.route(), sort.query_value())
}
