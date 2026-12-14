//! Ranking board page (`热播榜` / `潜力榜` / `推荐榜`) reusing `rank_card_view` and unified filtering.

use std::time::Duration;

use hg_client_entities::rank_card::rank_card_view;
use hg_client_shared::ui::controls::{TabItem, glass_tabs};
use hg_client_shared::ui::motion::LOADING_DELAY_MS;
use hg_client_shared::ui::states::{
    empty_state_view, error_state_view, loading_grid_skeleton, sparse_footer_hint,
};
use hg_client_shared::ui::tokens::current_theme;
use hg_contracts_catalog::{RankEntry, RankKind, RankQuery};
use hg_contracts_library::NavSection;
use nsh_core::prelude::*;

use crate::state::{AppState, responsive_grid_columns};

#[derive(Clone, Copy)]
struct RankBoardState {
    items: Signal<Vec<RankEntry>>,
    filtered_out: Signal<usize>,
    loading: Signal<bool>,
    show_skeleton: Signal<bool>,
    error: Signal<Option<(String, bool)>>,
    request_gen: Signal<u64>,
    retry_tick: Signal<u64>,
}

impl RankBoardState {
    fn new() -> Self {
        Self {
            items: signal(Vec::new()),
            filtered_out: signal(0),
            loading: signal(false),
            show_skeleton: signal(false),
            error: signal(None),
            request_gen: signal(0),
            retry_tick: signal(0),
        }
    }
}

/// Renders the Ranking page with segmented board tabs and a responsive virtualized grid.
pub fn rank_page(state: AppState) -> impl IntoElement {
    let board = RankBoardState::new();
    let list_ref = element_ref();

    attach_rank_fetch_effect(&state, &board, list_ref);

    view()
        .flex_1()
        .w_full()
        .bg(move || current_theme().background)
        .child(rank_toolbar(state.clone()))
        .child(rank_body(state, board, list_ref))
}

fn attach_rank_fetch_effect(state: &AppState, board: &RankBoardState, list_ref: ElementRef) {
    let fx_state = state.clone();
    let fx_board = *board;

    effect(move || {
        let kind = fx_state.rank_kind.get();
        let _lib_ver = fx_state.library.version.get();
        let _retry = fx_board.retry_tick.get();

        let next_gen = fx_board.request_gen.get_untracked().saturating_add(1);
        fx_board.request_gen.set(next_gen);
        fx_board.loading.set(true);
        fx_board.show_skeleton.set(false);
        fx_board.error.set(None);

        let skel_loading = fx_board.loading;
        let skel_show = fx_board.show_skeleton;
        let skel_gen = fx_board.request_gen;
        drop(set_timeout(
            Duration::from_millis(LOADING_DELAY_MS),
            move || {
                if skel_gen.get() == next_gen && skel_loading.get() {
                    skel_show.set(true);
                }
            },
        ));

        let gateway = fx_state.gateway.clone();
        let hover = fx_state.hover_preview.clone();
        let saved_offset = fx_state.scroll_offset_for(&rank_scroll_key(kind));
        let board_handle = fx_board;

        drop(spawn(async move {
            let result = gateway.api().list_rank(RankQuery { kind }).await;
            if board_handle.request_gen.get() != next_gen {
                return;
            }
            board_handle.loading.set(false);
            board_handle.show_skeleton.set(false);

            match result {
                Ok(resp) => {
                    let ids: Vec<i64> = resp.items.iter().map(|e| e.card.id).collect();
                    board_handle.items.set(resp.items);
                    board_handle.filtered_out.set(resp.filtered_out_count);
                    hover.prefetch_batch(&ids);
                    if saved_offset > 1.0 {
                        list_ref.scroll_to_offset(px(saved_offset), false);
                    }
                }
                Err(err) => {
                    board_handle
                        .error
                        .set(Some((err.user_message().to_owned(), err.is_retryable())));
                }
            }
        }));
    });
}

fn rank_toolbar(state: AppState) -> impl IntoElement {
    view()
        .w_full()
        .px_4()
        .py_3()
        .flex_row()
        .items_center()
        .justify_between()
        .border_b_1()
        .border_color(move || current_theme().border)
        .child(dynamic(move || {
            let active = state.rank_kind.get();
            let s1 = state.clone();
            let s2 = state.clone();
            let s3 = state.clone();
            glass_tabs(
                "排行榜切换",
                vec![
                    TabItem {
                        title: RankKind::Hot.label().into(),
                        selected: active == RankKind::Hot,
                        on_press: Box::new(move || s1.set_rank_kind(RankKind::Hot)),
                    },
                    TabItem {
                        title: RankKind::Potential.label().into(),
                        selected: active == RankKind::Potential,
                        on_press: Box::new(move || s2.set_rank_kind(RankKind::Potential)),
                    },
                    TabItem {
                        title: RankKind::Recommend.label().into(),
                        selected: active == RankKind::Recommend,
                        on_press: Box::new(move || s3.set_rank_kind(RankKind::Recommend)),
                    },
                ],
            )
            .into_element()
        }))
}

fn rank_body(state: AppState, board: RankBoardState, list_ref: ElementRef) -> impl IntoElement {
    let cols_memo = computed(move || {
        let width: f32 = window().width.into();
        responsive_grid_columns(width)
    });

    view().flex_1().w_full().child(dynamic(move || {
        let is_loading = board.loading.get();
        let show_skel = board.show_skeleton.get();
        let is_empty = board.items.with(Vec::is_empty);

        if is_loading && is_empty {
            if show_skel {
                return loading_grid_skeleton(8).into_element();
            }
            return view().flex_1().into_element();
        }

        if let Some((msg, retryable)) = board.error.get()
            && is_empty
        {
            let retry_sig = board.retry_tick;
            return error_state_view(msg, retryable, move || {
                retry_sig.update(|t| *t = t.saturating_add(1));
            })
            .into_element();
        }

        if is_empty {
            let hidden = board.filtered_out.get();
            return rank_empty_view(state.clone(), hidden).into_element();
        }

        let cols = cols_memo.get();
        rank_grid_list(&state, board, list_ref, cols).into_element()
    }))
}

fn rank_empty_view(state: AppState, hidden: usize) -> AnyElement {
    if hidden > 0 {
        empty_state_view(
            "榜单内容已全部被屏蔽",
            format!("当前榜单有 {hidden} 部剧集被你的屏蔽规则隐藏。"),
            Some("管理屏蔽规则".into()),
            move || state.switch_section(NavSection::Settings),
        )
        .into_element()
    } else {
        empty_state_view(
            "榜单暂无数据",
            "请稍后再试或切换其他榜单查看。",
            None,
            || {},
        )
        .into_element()
    }
}

fn rank_grid_list(
    state: &AppState,
    board: RankBoardState,
    list_ref: ElementRef,
    cols: u32,
) -> impl IntoElement {
    let items_sig = board.items;
    let key_items = board.items;
    let row_state = state.clone();
    let drag_hover = state.hover_preview.clone();
    let end_hover = state.hover_preview.clone();
    let scroll_state = state.clone();
    let footer_filtered = board.filtered_out;

    list(
        move || items_sig.with(Vec::len),
        move |at| {
            let cell_state = row_state.clone();
            dynamic(move || {
                let idx = at.index();
                let Some(entry) = items_sig.with(|list| list.get(idx).cloned()) else {
                    return view().into_element();
                };
                render_rank_entry(&cell_state, &entry).into_element()
            })
        },
    )
    .key_at(move |idx| key_items.with(|list| list.get(idx).map_or(idx as i64, |e| e.card.id)))
    .columns(cols)
    .row_gap(px(16.0))
    .column_gap(px(16.0))
    .content_padding(px(16.0))
    .estimated_item_size(px(330.0))
    .footer(dynamic(move || {
        sparse_footer_hint(footer_filtered.get()).into_element()
    }))
    .on_scroll_drag_start(move |_: &Point<Points>| {
        drag_hover.on_scroll_start();
    })
    .on_scroll_end(move |pt: &Point<Points>| {
        end_hover.on_scroll_end();
        let key = rank_scroll_key(scroll_state.rank_kind.get());
        scroll_state.set_scroll_offset(&key, pt.y.into());
    })
    .flex_1()
    .element_ref(&list_ref)
}

fn render_rank_entry(state: &AppState, entry: &RankEntry) -> AnyElement {
    let progress = state.library.progress_for(entry.card.id);
    let is_followed = state.library.is_followed(entry.card.id);
    let preview_url = state.hover_preview.active_url_for(entry.card.id);

    let open_state = state.clone();
    let open_card = entry.card.clone();
    let enter_hover = state.hover_preview.clone();
    let leave_hover = state.hover_preview.clone();
    let follow_lib = state.library.clone();
    let dislike_lib = state.library.clone();
    let tag_lib = state.library.clone();

    rank_card_view(
        entry,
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

fn rank_scroll_key(kind: RankKind) -> String {
    format!("rank:{}", kind.route())
}
