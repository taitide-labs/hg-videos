//! 视频详情页：包含播放器、独立评分、选集切换、按集隔离评论与自适应双端布局。

use std::rc::Rc;

use client_entities::catalog_store::{CatalogStore, LoadState};
use client_features::playback::ui::{PlaybackTarget, playback_panel};
use client_shared::format::{format_episode_status, format_play_count};
use client_shared::tokens::is_desktop_layout;
use client_shared::ui::badge::{BadgeTone, pill_badge};
use client_shared::ui::button::{ButtonVariant, icon_action_button};
use client_shared::ui::chip::filter_chip;
use client_shared::ui::icon::{IconKind, icon_tinted};
use client_shared::ui::state_panel::error_state;
use client_shared::ui::surface::{card_container, divider, section_header, tab_bar, tab_button};
use contracts_catalog::types::{CommentItem, EpisodeNumber, VideoDetail, VideoRating};
use contracts_playback::types::WatchProgress;
use nsh_base::theme;
use nsh_core::prelude::*;

use crate::BackCallback;

/// 移动端详情页下方子页签枚举。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailMobileTab {
    /// 选集面板。
    Episodes,
    /// 按集隔离评论面板。
    Comments,
    /// 作品简介与标签面板。
    Intro,
}

/// 构建视频详情页视图。
pub fn detail_page(
    store: CatalogStore,
    reload_nonce: impl Fn() -> u64 + Copy + 'static,
    start_position_seconds: Signal<u32>,
    mobile_tab: Signal<DetailMobileTab>,
    on_back: BackCallback,
) -> impl IntoElement {
    view()
        .flex_1()
        .min_h(px(0.0))
        .p_4()
        .gap_3()
        .child(detail_top_bar(store, on_back))
        .child(view().flex_1().min_h(px(0.0)).child(dynamic(move || {
            let desktop = is_desktop_layout();
            let state = store.detail_state.get();
            untracked(move || {
                render_detail_body(
                    store,
                    state,
                    desktop,
                    reload_nonce,
                    start_position_seconds,
                    mobile_tab,
                )
            })
        })))
}

fn detail_top_bar(store: CatalogStore, on_back: BackCallback) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_3()
        .child(icon_action_button(
            "返回",
            IconKind::Back,
            "返回上一页",
            ButtonVariant::Ghost,
            move || on_back(),
        ))
        .child(
            text(move || match store.detail_state.get() {
                LoadState::Ready(detail) => SharedString::from(detail.title),
                LoadState::Idle | LoadState::Loading | LoadState::Error(_) => "视频详情".into(),
            })
            .text_base()
            .font_weight(FontWeight::SEMIBOLD)
            .number_of_lines(1)
            .flex_1()
            .text_color(move || theme().foreground),
        )
}

fn render_detail_body(
    store: CatalogStore,
    state: LoadState<VideoDetail>,
    desktop: bool,
    reload_nonce: impl Fn() -> u64 + Copy + 'static,
    start_position_seconds: Signal<u32>,
    mobile_tab: Signal<DetailMobileTab>,
) -> AnyElement {
    match state {
        LoadState::Idle | LoadState::Loading => card_container()
            .child(
                text("正在加载作品详情…")
                    .text_sm()
                    .text_color(move || theme().muted_foreground),
            )
            .into_element(),
        LoadState::Error(problem) => error_state(&problem, move || {
            if let Some(id) = store.active_video_id.get_untracked() {
                let ep = store.active_ep.get_untracked();
                store.open_detail(id, Some(ep));
            }
        })
        .into_element(),
        LoadState::Ready(detail) => {
            let player = build_player(store, &detail, reload_nonce, start_position_seconds);
            if desktop {
                render_desktop_detail(store, &detail, player, start_position_seconds)
            } else {
                render_mobile_detail(store, &detail, player, start_position_seconds, mobile_tab)
            }
        }
    }
}

fn build_player(
    store: CatalogStore,
    detail: &VideoDetail,
    reload_nonce: impl Fn() -> u64 + Copy + 'static,
    start_position_seconds: Signal<u32>,
) -> AnyElement {
    let episodes = signal(detail.episodes.clone());
    let video_id = detail.id;
    let title = detail.title.clone();
    let on_saved = Rc::new(move |_: &WatchProgress| {
        store.load_history();
    });

    playback_panel(
        store.gateway(),
        move || {
            let ep = store.active_ep.get();
            let duration = episodes.with(|list| {
                list.iter()
                    .find(|item| item.ep == ep)
                    .map_or(0, |item| item.duration_seconds)
            });
            Some(PlaybackTarget {
                video_id,
                ep,
                duration_seconds: duration,
                start_position_seconds: start_position_seconds.get_untracked(),
            })
        },
        title,
        reload_nonce,
        true,
        on_saved,
    )
    .into_element()
}

fn render_desktop_detail(
    store: CatalogStore,
    detail: &VideoDetail,
    player: AnyElement,
    start_position_seconds: Signal<u32>,
) -> AnyElement {
    let left_pane = scroll().flex_1().min_w(px(0.0)).child(
        view()
            .w_full()
            .gap_3()
            .child(player)
            .child(info_card(detail)),
    );

    let right_pane = scroll().w(px(380.0)).child(
        view()
            .w_full()
            .gap_3()
            .child(rating_card(store))
            .child(episodes_card(store, detail, start_position_seconds))
            .child(comments_card(store)),
    );

    view()
        .flex_1()
        .min_h(px(0.0))
        .flex_row()
        .gap_4()
        .child(left_pane)
        .child(right_pane)
        .into_element()
}

fn render_mobile_detail(
    store: CatalogStore,
    detail: &VideoDetail,
    player: AnyElement,
    start_position_seconds: Signal<u32>,
    mobile_tab: Signal<DetailMobileTab>,
) -> AnyElement {
    let tabs = tab_bar(
        "详情子页签",
        [
            tab_button(
                "选集",
                move || mobile_tab.get() == DetailMobileTab::Episodes,
                move || mobile_tab.set(DetailMobileTab::Episodes),
            ),
            tab_button(
                "评论",
                move || mobile_tab.get() == DetailMobileTab::Comments,
                move || mobile_tab.set(DetailMobileTab::Comments),
            ),
            tab_button(
                "简介",
                move || mobile_tab.get() == DetailMobileTab::Intro,
                move || mobile_tab.set(DetailMobileTab::Intro),
            ),
        ],
    );

    let detail_for_tabs = detail.clone();
    view()
        .flex_1()
        .min_h(px(0.0))
        .gap_3()
        .child(player)
        .child(tabs)
        .child(
            scroll()
                .flex_1()
                .child(view().w_full().gap_3().child(dynamic(move || {
                    let tab = mobile_tab.get();
                    let d = detail_for_tabs.clone();
                    untracked(move || match tab {
                        DetailMobileTab::Episodes => view()
                            .w_full()
                            .gap_3()
                            .child(rating_card(store))
                            .child(episodes_card(store, &d, start_position_seconds))
                            .into_element(),
                        DetailMobileTab::Comments => comments_card(store).into_element(),
                        DetailMobileTab::Intro => info_card(&d).into_element(),
                    })
                }))),
        )
        .into_element()
}

fn info_card(detail: &VideoDetail) -> impl IntoElement {
    let status_text = format_episode_status(detail.is_finished, detail.episodes.len() as u32);
    let stats_text = format!(
        "{} 播放 · {} 点赞 · {} 收藏",
        format_play_count(detail.play_count),
        format_play_count(detail.like_count),
        format_play_count(detail.collect_count),
    );
    let mut badges = view()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_1()
        .child(pill_badge(detail.category.label(), BadgeTone::Muted))
        .child(pill_badge(status_text, BadgeTone::Muted));
    if detail.is_original {
        badges = badges.child(pill_badge("原创", BadgeTone::Primary));
    }
    if detail.is_hot {
        badges = badges.child(pill_badge("热播", BadgeTone::Accent));
    }

    let mut tags = view().flex_row().flex_wrap().items_center().gap_1();
    for tag in &detail.tags {
        tags = tags.child(pill_badge(tag.clone(), BadgeTone::Muted));
    }

    card_container()
        .test_id("detail-info")
        .w_full()
        .gap_2()
        .child(
            text(detail.title.clone())
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || theme().card_foreground),
        )
        .child(badges)
        .child(
            text(stats_text)
                .text_xs()
                .tabular_nums()
                .text_color(move || theme().muted_foreground),
        )
        .child(divider())
        .child(
            text(detail.description.clone())
                .text_sm()
                .text_color(move || theme().card_foreground),
        )
        .child(tags)
}

fn rating_card(store: CatalogStore) -> impl IntoElement {
    card_container()
        .w_full()
        .child(dynamic(move || match store.rating_state.get() {
            LoadState::Idle | LoadState::Loading => text("评分加载中…")
                .text_xs()
                .text_color(move || theme().muted_foreground)
                .into_element(),
            LoadState::Error(problem) => error_state(&problem, move || {
                if let Some(id) = store.active_video_id.get_untracked() {
                    store.open_detail(id, Some(store.active_ep.get_untracked()));
                }
            })
            .into_element(),
            LoadState::Ready(rating) => render_rating_row(rating).into_element(),
        }))
}

fn render_rating_row(rating: VideoRating) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon_tinted(IconKind::Star, 16.0, move || theme().primary))
                .child(
                    text(format!("{:.1} 分", rating.score))
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .tabular_nums()
                        .text_color(move || theme().foreground),
                ),
        )
        .child(
            text(format!("{} 人评分", rating.rating_cnt))
                .text_xs()
                .tabular_nums()
                .text_color(move || theme().muted_foreground),
        )
}

fn episodes_card(
    store: CatalogStore,
    detail: &VideoDetail,
    start_position_seconds: Signal<u32>,
) -> impl IntoElement {
    let video_id = detail.id;
    let mut grid = view().flex_row().flex_wrap().gap_2();
    for ep_item in &detail.episodes {
        let ep_num = ep_item.ep;
        grid = grid.child(filter_chip(
            ep_item.title.clone(),
            move || store.active_ep.get() == ep_num,
            move || {
                start_position_seconds.set(0);
                store.select_detail_episode(video_id, ep_num);
            },
        ));
    }

    card_container()
        .test_id("detail-episodes")
        .w_full()
        .gap_2()
        .child(section_header(
            "选集",
            Some(format!("共 {} 集", detail.episodes.len()).into()),
        ))
        .child(grid)
}

fn comments_card(store: CatalogStore) -> impl IntoElement {
    card_container()
        .test_id("detail-comments")
        .w_full()
        .gap_2()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(section_header("分集评论", None))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1()
                        .child(icon_tinted(IconKind::Comment, 14.0, move || {
                            theme().muted_foreground
                        }))
                        .child(
                            text(move || format!("第 {} 集", store.active_ep.get().0))
                                .text_xs()
                                .tabular_nums()
                                .text_color(move || theme().muted_foreground),
                        ),
                ),
        )
        .child(dynamic(move || {
            let state = store.comments_state.get();
            let ep = store.active_ep.get();
            untracked(move || render_comments_state(store, ep, state))
        }))
}

fn render_comments_state(
    store: CatalogStore,
    ep: EpisodeNumber,
    state: LoadState<contracts_core::PageResponse<CommentItem>>,
) -> AnyElement {
    match state {
        LoadState::Idle | LoadState::Loading => text("正在加载分集评论…")
            .text_xs()
            .text_color(move || theme().muted_foreground)
            .into_element(),
        LoadState::Error(problem) => error_state(&problem, move || {
            if let Some(id) = store.active_video_id.get_untracked() {
                store.load_comments(id, ep);
            }
        })
        .into_element(),
        LoadState::Ready(page) if page.items.is_empty() => text("该分集暂无只读评论")
            .text_xs()
            .text_color(move || theme().muted_foreground)
            .into_element(),
        LoadState::Ready(page) => {
            let mut list_view = view().w_full().gap_2();
            for item in page.items {
                list_view = list_view.child(
                    view()
                        .p_2()
                        .rounded(move || theme().radius)
                        .bg(move || theme().muted)
                        .gap_1()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(item.author_name)
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().foreground),
                                )
                                .child(
                                    text(format!("第 {} 集", item.ep.0))
                                        .text_xs()
                                        .tabular_nums()
                                        .text_color(move || theme().muted_foreground),
                                ),
                        )
                        .child(
                            text(item.content)
                                .text_xs()
                                .text_color(move || theme().foreground),
                        )
                        .child(
                            text(format!(
                                "赞 {} · 回复 {}",
                                item.like_count, item.reply_count
                            ))
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || theme().muted_foreground),
                        ),
                );
            }
            list_view.into_element()
        }
    }
}
