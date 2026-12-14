//! Search page with hot searches, hot Chinese tags, live autocomplete, and keyword/tag results.

use std::time::Duration;

use hg_client_entities::drama_card::drama_card_view;
use hg_client_shared::ui::controls::{ButtonVariant, ControlSize, glass_button, glass_input};
use hg_client_shared::ui::motion::{INSTANT_MS, LOADING_DELAY_MS};
use hg_client_shared::ui::states::{
    empty_state_view, error_state_view, loading_grid_skeleton, sparse_footer_hint,
};
use hg_client_shared::ui::surfaces::{BadgeTone, glass_badge, grouped_card};
use hg_client_shared::ui::tokens::{RADIUS_MD, current_theme};
use hg_contracts_catalog::{
    DramaCard, HotSearchWord, HotTag, SearchQuery, SearchSuggest, TagSearchQuery,
};
use hg_contracts_core::PageRequest;
use hg_contracts_library::NavSection;
use nsh_core::prelude::*;

use crate::state::{AppState, responsive_grid_columns};

const PAGE_SIZE: u32 = 24;
const TARGET_VISIBLE_COUNT: usize = 16;
const MAX_REFILL_PAGES: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActiveSearchMode {
    Idle,
    Keyword(String),
    Tag(String),
}

#[derive(Clone, Copy)]
struct SearchState {
    input_text: Signal<String>,
    mode: Signal<ActiveSearchMode>,
    hot_searches: Signal<Vec<HotSearchWord>>,
    hot_tags: Signal<Vec<HotTag>>,
    suggest: Signal<Option<SearchSuggest>>,
    suggest_gen: Signal<u64>,
    results: Signal<Vec<DramaCard>>,
    next_page: Signal<u32>,
    exhausted: Signal<bool>,
    filtered_out: Signal<usize>,
    loading: Signal<bool>,
    show_skeleton: Signal<bool>,
    loading_more: Signal<bool>,
    error: Signal<Option<(String, bool)>>,
    result_gen: Signal<u64>,
    retry_tick: Signal<u64>,
}

impl SearchState {
    fn new() -> Self {
        Self {
            input_text: signal(String::new()),
            mode: signal(ActiveSearchMode::Idle),
            hot_searches: signal(Vec::new()),
            hot_tags: signal(Vec::new()),
            suggest: signal(None),
            suggest_gen: signal(0),
            results: signal(Vec::new()),
            next_page: signal(1),
            exhausted: signal(false),
            filtered_out: signal(0),
            loading: signal(false),
            show_skeleton: signal(false),
            loading_more: signal(false),
            error: signal(None),
            result_gen: signal(0),
            retry_tick: signal(0),
        }
    }

    fn submit_keyword(&self, raw: &str) {
        let trimmed = raw.trim().to_owned();
        if trimmed.is_empty() {
            self.clear();
            return;
        }
        self.input_text.set(trimmed.clone());
        self.suggest.set(None);
        self.mode.set(ActiveSearchMode::Keyword(trimmed));
    }

    fn submit_tag(&self, tag: &str) {
        let trimmed = tag.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        self.input_text.set(format!("#{trimmed}"));
        self.suggest.set(None);
        self.mode.set(ActiveSearchMode::Tag(trimmed));
    }

    fn clear(&self) {
        self.input_text.set(String::new());
        self.suggest.set(None);
        self.mode.set(ActiveSearchMode::Idle);
        self.results.set(Vec::new());
        self.error.set(None);
    }
}

/// Renders the Search page with hot discovery pills, live autocomplete, and keyword/tag results.
pub fn search_page(state: AppState) -> impl IntoElement {
    let search = SearchState::new();

    load_hot_discovery(&state, &search);
    attach_incoming_tag_effect(&state, &search);
    attach_suggest_effect(&state, &search);
    attach_results_effect(&state, &search);

    view()
        .flex_1()
        .w_full()
        .bg(move || current_theme().background)
        .child(search_bar(search))
        .child(search_body(state, search))
}

fn load_hot_discovery(state: &AppState, search: &SearchState) {
    let gw_words = state.gateway.clone();
    let words_sig = search.hot_searches;
    drop(spawn(async move {
        if let Ok(words) = gw_words.api().get_hot_searches().await {
            words_sig.set(words);
        }
    }));

    let gw_tags = state.gateway.clone();
    let tags_sig = search.hot_tags;
    drop(spawn(async move {
        if let Ok(tags) = gw_tags.api().get_hot_tags().await {
            tags_sig.set(tags);
        }
    }));
}

fn attach_incoming_tag_effect(state: &AppState, search: &SearchState) {
    let tag_sig = state.active_search_tag;
    let sr = *search;
    effect(move || {
        if let Some(tag) = tag_sig.get() {
            tag_sig.set(None);
            sr.submit_tag(&tag);
        }
    });
}

fn attach_suggest_effect(state: &AppState, search: &SearchState) {
    let gateway = state.gateway.clone();
    let sr = *search;
    effect(move || {
        let query = sr.input_text.get();
        let trimmed = query.trim().to_owned();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            sr.suggest.set(None);
            return;
        }
        if matches!(sr.mode.get(), ActiveSearchMode::Keyword(ref k) if k == &trimmed) {
            return;
        }

        let next_gen = sr.suggest_gen.get_untracked().saturating_add(1);
        sr.suggest_gen.set(next_gen);
        let gw = gateway.clone();
        let suggest_sig = sr.suggest;
        let gen_sig = sr.suggest_gen;

        drop(spawn(async move {
            if let Ok(resp) = gw.api().suggest_search(trimmed).await
                && gen_sig.get() == next_gen
            {
                suggest_sig.set(Some(resp));
            }
        }));
    });
}

fn attach_results_effect(state: &AppState, search: &SearchState) {
    let fx_state = state.clone();
    let sr = *search;
    effect(move || {
        let mode = sr.mode.get();
        let _lib_ver = fx_state.library.version.get();
        let _retry = sr.retry_tick.get();

        if matches!(mode, ActiveSearchMode::Idle) {
            sr.loading.set(false);
            sr.show_skeleton.set(false);
            return;
        }

        let next_gen = sr.result_gen.get_untracked().saturating_add(1);
        sr.result_gen.set(next_gen);
        sr.loading.set(true);
        sr.loading_more.set(false);
        sr.show_skeleton.set(false);
        sr.error.set(None);

        let skel_loading = sr.loading;
        let skel_show = sr.show_skeleton;
        let skel_gen = sr.result_gen;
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
        let handle = sr;

        drop(spawn(async move {
            let result = match mode {
                ActiveSearchMode::Idle => return,
                ActiveSearchMode::Keyword(keyword) => {
                    gateway
                        .api()
                        .search_dramas(SearchQuery {
                            keyword,
                            page: PageRequest {
                                page: 1,
                                size: PAGE_SIZE,
                            },
                            target_visible_count: TARGET_VISIBLE_COUNT,
                            max_refill_pages: MAX_REFILL_PAGES,
                        })
                        .await
                }
                ActiveSearchMode::Tag(tag) => {
                    gateway
                        .api()
                        .search_by_tag(TagSearchQuery {
                            tag,
                            page: PageRequest {
                                page: 1,
                                size: PAGE_SIZE,
                            },
                            target_visible_count: TARGET_VISIBLE_COUNT,
                            max_refill_pages: MAX_REFILL_PAGES,
                        })
                        .await
                }
            };

            if handle.result_gen.get() != next_gen {
                return;
            }
            handle.loading.set(false);
            handle.show_skeleton.set(false);

            match result {
                Ok(page) => {
                    let ids: Vec<i64> = page.items.iter().map(|c| c.id).collect();
                    handle.results.set(page.items);
                    handle.next_page.set(page.page_info.page.saturating_add(1));
                    handle
                        .exhausted
                        .set(page.exhausted || !page.page_info.has_more());
                    handle.filtered_out.set(page.filtered_out_count);
                    hover.prefetch_batch(&ids);
                }
                Err(err) => {
                    handle
                        .error
                        .set(Some((err.user_message().to_owned(), err.is_retryable())));
                }
            }
        }));
    });
}

fn search_bar(search: SearchState) -> impl IntoElement {
    let submit_sr = search;
    let btn_sr = search;
    let clear_sr = search;
    let input_val = search.input_text;

    view()
        .w_full()
        .px_4()
        .py_3()
        .flex_row()
        .items_center()
        .gap_2()
        .border_b_1()
        .border_color(move || current_theme().border)
        .child(glass_input(
            input_val,
            "搜索短剧、漫剧或中文标签…",
            move |submitted| submit_sr.submit_keyword(&submitted),
        ))
        .child(glass_button(
            "搜索",
            ButtonVariant::Primary,
            ControlSize::Md,
            move || btn_sr.submit_keyword(&btn_sr.input_text.get()),
        ))
        .child(glass_button(
            "清空",
            ButtonVariant::Ghost,
            ControlSize::Md,
            move || clear_sr.clear(),
        ))
}

fn search_body(state: AppState, search: SearchState) -> impl IntoElement {
    let cols_memo = computed(move || {
        let width: f32 = window().width.into();
        responsive_grid_columns(width)
    });

    view().flex_1().w_full().child(dynamic(move || {
        let mode = search.mode.get();
        let has_suggest = search.suggest.with(Option::is_some);
        let query_non_empty = search.input_text.with(|s| !s.trim().is_empty());

        if query_non_empty
            && has_suggest
            && let Some(suggest) = search.suggest.get()
        {
            return suggest_panel(&state, search, &suggest).into_element();
        }

        if matches!(mode, ActiveSearchMode::Idle) {
            return hot_discovery_panel(search).into_element();
        }

        let is_loading = search.loading.get();
        let show_skel = search.show_skeleton.get();
        let is_empty = search.results.with(Vec::is_empty);

        if is_loading && is_empty {
            if show_skel {
                return loading_grid_skeleton(8).into_element();
            }
            return view().flex_1().into_element();
        }

        if let Some((msg, retryable)) = search.error.get()
            && is_empty
        {
            let retry_sig = search.retry_tick;
            return error_state_view(msg, retryable, move || {
                retry_sig.update(|t| *t = t.saturating_add(1));
            })
            .into_element();
        }

        if is_empty {
            let hidden = search.filtered_out.get();
            return search_empty_view(state.clone(), hidden).into_element();
        }

        let cols = cols_memo.get();
        search_results_list(&state, search, cols).into_element()
    }))
}

fn hot_discovery_panel(search: SearchState) -> impl IntoElement {
    let words = search.hot_searches.get();
    let tags = search.hot_tags.get();

    scroll().flex_1().child(
        view()
            .w_full()
            .p_4()
            .gap_6()
            .child(hot_words_section(&words, search))
            .child(hot_tags_section(&tags, search)),
    )
}

fn hot_words_section(words: &[HotSearchWord], search: SearchState) -> impl IntoElement {
    let mut pills = view().w_full().flex_row().flex_wrap().gap_2();
    for item in words {
        let label = item.word.clone();
        let click_word = item.word.clone();
        let sr = search;
        pills = pills.child(search_pill(label, move || sr.submit_keyword(&click_word)));
    }

    grouped_card(
        view()
            .w_full()
            .gap_3()
            .child(
                text("热门搜索")
                    .text_base()
                    .font_weight(FontWeight(600))
                    .text_color(move || current_theme().foreground),
            )
            .child(pills),
    )
}

fn hot_tags_section(tags: &[HotTag], search: SearchState) -> impl IntoElement {
    let mut pills = view().w_full().flex_row().flex_wrap().gap_2();
    for item in tags {
        let label = item.name.clone();
        let click_tag = item.name.clone();
        let sr = search;
        pills = pills.child(search_pill(label, move || sr.submit_tag(&click_tag)));
    }

    grouped_card(
        view()
            .w_full()
            .gap_3()
            .child(
                text("热门标签")
                    .text_base()
                    .font_weight(FontWeight(600))
                    .text_color(move || current_theme().foreground),
            )
            .child(pills),
    )
}

fn search_pill(label: String, on_press: impl Fn() + 'static) -> impl IntoElement {
    let h = if is_desktop() { 32.0 } else { 44.0 };
    view()
        .min_h(px(h))
        .px_3()
        .py_1()
        .rounded(px(RADIUS_MD))
        .bg(move || current_theme().muted)
        .border_1()
        .border_color(move || current_theme().border)
        .items_center()
        .justify_center()
        .transition_colors()
        .duration(INSTANT_MS)
        .ease_out()
        .on_press(on_press)
        .child(
            text(label)
                .text_sm()
                .text_color(move || current_theme().foreground),
        )
}

fn suggest_panel(
    state: &AppState,
    search: SearchState,
    suggest: &SearchSuggest,
) -> impl IntoElement {
    let mut phrases_row = view().w_full().flex_row().flex_wrap().gap_2();
    for phrase in &suggest.phrases {
        let label = phrase.clone();
        let click_phrase = phrase.clone();
        let sr = search;
        phrases_row =
            phrases_row.child(search_pill(label, move || sr.submit_keyword(&click_phrase)));
    }

    let mut tags_row = view().w_full().flex_row().flex_wrap().gap_2();
    for tag in &suggest.tags {
        let label = format!("#{tag}");
        let click_tag = tag.clone();
        let sr = search;
        tags_row = tags_row.child(search_pill(label, move || sr.submit_tag(&click_tag)));
    }

    let mut dramas_col = view().w_full().gap_2();
    for card in &suggest.matched_dramas {
        let open_state = state.clone();
        let open_card = card.clone();
        let title = card.title.clone();
        let ep_label = card.episode_status_label.clone();
        dramas_col = dramas_col.child(
            view()
                .w_full()
                .px_3()
                .py_2()
                .rounded(px(RADIUS_MD))
                .bg(move || current_theme().card)
                .border_1()
                .border_color(move || current_theme().border)
                .flex_row()
                .items_center()
                .justify_between()
                .on_press(move || open_state.open_player_from_card(&open_card))
                .child(
                    text(title)
                        .text_sm()
                        .font_weight(FontWeight(500))
                        .text_color(move || current_theme().foreground),
                )
                .child(glass_badge(ep_label, BadgeTone::Neutral)),
        );
    }

    scroll().flex_1().child(
        view()
            .w_full()
            .p_4()
            .gap_4()
            .when(!suggest.phrases.is_empty(), |col| {
                col.child(grouped_card(
                    view()
                        .w_full()
                        .gap_2()
                        .child(
                            text("相关搜索")
                                .text_sm()
                                .font_weight(FontWeight(600))
                                .text_color(move || current_theme().foreground),
                        )
                        .child(phrases_row),
                ))
            })
            .when(!suggest.tags.is_empty(), |col| {
                col.child(grouped_card(
                    view()
                        .w_full()
                        .gap_2()
                        .child(
                            text("匹配标签")
                                .text_sm()
                                .font_weight(FontWeight(600))
                                .text_color(move || current_theme().foreground),
                        )
                        .child(tags_row),
                ))
            })
            .when(!suggest.matched_dramas.is_empty(), |col| {
                col.child(grouped_card(
                    view()
                        .w_full()
                        .gap_2()
                        .child(
                            text("直达剧集")
                                .text_sm()
                                .font_weight(FontWeight(600))
                                .text_color(move || current_theme().foreground),
                        )
                        .child(dramas_col),
                ))
            }),
    )
}

fn search_empty_view(state: AppState, hidden: usize) -> AnyElement {
    if hidden > 0 {
        empty_state_view(
            "匹配结果已全部被屏蔽",
            format!("有 {hidden} 部相关剧集被你的屏蔽规则隐藏。"),
            Some("管理屏蔽规则".into()),
            move || state.switch_section(NavSection::Settings),
        )
        .into_element()
    } else {
        empty_state_view(
            "未找到相关剧集",
            "试试更换关键词，或点击热门标签探索内容。",
            None,
            || {},
        )
        .into_element()
    }
}

fn search_results_list(state: &AppState, search: SearchState, cols: u32) -> impl IntoElement {
    let items_sig = search.results;
    let key_items = search.results;
    let row_state = state.clone();
    let load_state = state.clone();
    let load_search = search;
    let drag_hover = state.hover_preview.clone();
    let end_hover = state.hover_preview.clone();
    let footer_exhausted = search.exhausted;
    let footer_filtered = search.filtered_out;

    list(
        move || items_sig.with(Vec::len),
        move |at| {
            let cell_state = row_state.clone();
            dynamic(move || {
                let idx = at.index();
                let Some(card) = items_sig.with(|list| list.get(idx).cloned()) else {
                    return view().into_element();
                };
                render_search_card(&cell_state, &card).into_element()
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
    .on_load_more(move || trigger_search_load_more(&load_state, &load_search))
    .on_scroll_drag_start(move |_: &Point<Points>| drag_hover.on_scroll_start())
    .on_scroll_end(move |_: &Point<Points>| end_hover.on_scroll_end())
    .flex_1()
}

fn render_search_card(state: &AppState, card: &DramaCard) -> AnyElement {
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

fn trigger_search_load_more(state: &AppState, search: &SearchState) {
    if search.loading.get() || search.loading_more.get() || search.exhausted.get() {
        return;
    }
    let mode = search.mode.get();
    if matches!(mode, ActiveSearchMode::Idle) {
        return;
    }

    search.loading_more.set(true);
    let expected_gen = search.result_gen.get();
    let page_num = search.next_page.get();
    let gateway = state.gateway.clone();
    let hover = state.hover_preview.clone();
    let handle = *search;

    drop(spawn(async move {
        let result = match mode {
            ActiveSearchMode::Idle => return,
            ActiveSearchMode::Keyword(keyword) => {
                gateway
                    .api()
                    .search_dramas(SearchQuery {
                        keyword,
                        page: PageRequest {
                            page: page_num,
                            size: PAGE_SIZE,
                        },
                        target_visible_count: TARGET_VISIBLE_COUNT,
                        max_refill_pages: MAX_REFILL_PAGES,
                    })
                    .await
            }
            ActiveSearchMode::Tag(tag) => {
                gateway
                    .api()
                    .search_by_tag(TagSearchQuery {
                        tag,
                        page: PageRequest {
                            page: page_num,
                            size: PAGE_SIZE,
                        },
                        target_visible_count: TARGET_VISIBLE_COUNT,
                        max_refill_pages: MAX_REFILL_PAGES,
                    })
                    .await
            }
        };

        if handle.result_gen.get() != expected_gen {
            return;
        }
        handle.loading_more.set(false);
        if let Ok(page) = result {
            let new_ids: Vec<i64> = page.items.iter().map(|c| c.id).collect();
            handle.results.update(|existing| {
                for card in page.items {
                    if !existing.iter().any(|item| item.id == card.id) {
                        existing.push(card);
                    }
                }
            });
            handle.next_page.set(page.page_info.page.saturating_add(1));
            handle
                .exhausted
                .set(page.exhausted || !page.page_info.has_more());
            handle
                .filtered_out
                .update(|c| *c = c.saturating_add(page.filtered_out_count));
            hover.prefetch_batch(&new_ids);
        }
    }));
}
