//! Player page combining Bilibili-style native playback with responsive detail, episode, and comment panels.

use std::rc::Rc;

use hg_client_entities::comment_list::comment_list_view;
use hg_client_entities::episode_grid::episode_grid_view;
use hg_client_features::player_view::{PlayerViewProps, bilibili_player_view};
use hg_client_shared::ui::controls::{
    ButtonVariant, ControlSize, TabItem, glass_button, glass_icon_button, glass_tabs,
};
use hg_client_shared::ui::icons::IconName;
use hg_client_shared::ui::states::error_state_view;
use hg_client_shared::ui::surfaces::{BadgeTone, glass_badge, grouped_panel};
use hg_client_shared::ui::tokens::{RADIUS_MD, current_theme};
use hg_contracts_catalog::{
    CommentItem, CommentRepliesQuery, CommentsQuery, DramaCard, DramaDetail,
};
use hg_contracts_core::PageRequest;
use hg_contracts_library::RecordProgressInput;
use hg_contracts_media::{PlaybackTarget, ResolvedPlayback};
use nsh_core::prelude::*;

use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PanelTab {
    Intro,
    Episodes,
    Comments,
}

#[derive(Clone, Copy)]
struct PlayerPageState {
    drama_id: i64,
    active_ep: Signal<u32>,
    active_tab: Signal<PanelTab>,
    detail: Signal<Option<DramaDetail>>,
    detail_error: Signal<Option<(String, bool)>>,
    playback: Signal<Option<ResolvedPlayback>>,
    playback_error: Signal<Option<(String, bool)>>,
    playback_gen: Signal<u64>,
    comments: Signal<Vec<CommentItem>>,
    comments_loading: Signal<bool>,
    comments_error: Signal<Option<String>>,
    comments_gen: Signal<u64>,
    comments_retry: Signal<u64>,
    playback_retry: Signal<u64>,
}

impl PlayerPageState {
    fn new(drama_id: i64, initial_ep: u32) -> Self {
        Self {
            drama_id,
            active_ep: signal(initial_ep.max(1)),
            active_tab: signal(PanelTab::Intro),
            detail: signal(None),
            detail_error: signal(None),
            playback: signal(None),
            playback_error: signal(None),
            playback_gen: signal(0),
            comments: signal(Vec::new()),
            comments_loading: signal(false),
            comments_error: signal(None),
            comments_gen: signal(0),
            comments_retry: signal(0),
            playback_retry: signal(0),
        }
    }
}

/// Renders the full Player screen with native playback and responsive `简介` / `选集` / `评论` panel.
pub fn player_page(
    state: AppState,
    drama_id: i64,
    initial_ep: u32,
    fallback_title: String,
) -> impl IntoElement {
    let page = PlayerPageState::new(drama_id, initial_ep);

    load_drama_detail(&state, &page);
    attach_playback_effect(&state, &page);
    attach_comments_effect(&state, &page);

    let header = player_top_bar(state.clone(), page, fallback_title.clone());
    let video_stage = player_stage(state.clone(), page, fallback_title);
    let side_panel = player_side_panel(state, page);

    let wide_layout = is_desktop() || f32::from(window().width) >= 900.0;

    view()
        .flex_1()
        .w_full()
        .bg(move || current_theme().background)
        .child(header)
        .child(if wide_layout {
            view()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex_row()
                .p_4()
                .gap_4()
                .child(view().flex_1().min_w_0().min_h_0().child(video_stage))
                .child(
                    view()
                        .w(px(360.0))
                        .flex_shrink_0()
                        .min_h_0()
                        .child(side_panel),
                )
                .into_element()
        } else {
            view()
                .flex_1()
                .min_h_0()
                .w_full()
                .p_3()
                .gap_3()
                .child(view().w_full().max_h(px(260.0)).child(video_stage))
                .child(view().flex_1().min_h_0().w_full().child(side_panel))
                .into_element()
        })
}

fn load_drama_detail(state: &AppState, page: &PlayerPageState) {
    let gateway = state.gateway.clone();
    let drama_id = page.drama_id;
    let detail_sig = page.detail;
    let err_sig = page.detail_error;

    drop(spawn(async move {
        match gateway.api().get_drama_detail(drama_id).await {
            Ok(detail) => {
                detail_sig.set(Some(detail));
                err_sig.set(None);
            }
            Err(err) => {
                err_sig.set(Some((err.user_message().to_owned(), err.is_retryable())));
            }
        }
    }));
}

fn attach_playback_effect(state: &AppState, page: &PlayerPageState) {
    let fx_state = state.clone();
    let pg = *page;

    effect(move || {
        let ep_num = pg.active_ep.get();
        let _retry = pg.playback_retry.get();

        let next_gen = pg.playback_gen.get_untracked().saturating_add(1);
        pg.playback_gen.set(next_gen);
        pg.playback_error.set(None);

        let gateway = fx_state.gateway.clone();
        let drama_id = pg.drama_id;
        let pb_sig = pg.playback;
        let err_sig = pg.playback_error;
        let gen_sig = pg.playback_gen;

        drop(spawn(async move {
            let target = PlaybackTarget::Episode { drama_id, ep_num };
            let res = gateway.api().resolve_playback(target).await;
            if gen_sig.get() != next_gen {
                return;
            }
            match res {
                Ok(resolved) => pb_sig.set(Some(resolved)),
                Err(err) => {
                    err_sig.set(Some((err.user_message().to_owned(), err.is_retryable())));
                }
            }
        }));
    });
}

fn attach_comments_effect(state: &AppState, page: &PlayerPageState) {
    let fx_state = state.clone();
    let pg = *page;

    effect(move || {
        let ep_num = pg.active_ep.get();
        let _retry = pg.comments_retry.get();

        let next_gen = pg.comments_gen.get_untracked().saturating_add(1);
        pg.comments_gen.set(next_gen);
        pg.comments_loading.set(true);
        pg.comments_error.set(None);
        pg.comments.set(Vec::new());

        let gateway = fx_state.gateway.clone();
        let drama_id = pg.drama_id;
        let comments_sig = pg.comments;
        let loading_sig = pg.comments_loading;
        let err_sig = pg.comments_error;
        let gen_sig = pg.comments_gen;

        drop(spawn(async move {
            let query = CommentsQuery {
                drama_id,
                ep_num,
                page: PageRequest { page: 1, size: 20 },
            };
            let res = gateway.api().list_comments(query).await;
            if gen_sig.get() != next_gen {
                return;
            }
            loading_sig.set(false);
            match res {
                Ok(page_data) => comments_sig.set(page_data.items),
                Err(err) => err_sig.set(Some(err.user_message().to_owned())),
            }
        }));
    });
}

fn player_top_bar(
    state: AppState,
    page: PlayerPageState,
    fallback_title: String,
) -> impl IntoElement {
    let back_state = state;
    let detail_sig = page.detail;
    let ep_sig = page.active_ep;

    view()
        .w_full()
        .px_4()
        .py_2()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .border_b_1()
        .border_color(move || current_theme().border)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(glass_icon_button(
                    IconName::ChevronLeft,
                    "返回上一页",
                    ButtonVariant::Ghost,
                    ControlSize::Md,
                    move || {
                        back_state.go_back();
                    },
                ))
                .child(
                    text(move || {
                        let title = detail_sig.with(|d| {
                            d.as_ref()
                                .map_or_else(|| fallback_title.clone(), |item| item.title.clone())
                        });
                        format!("{title} · 第 {} 集", ep_sig.get())
                    })
                    .text_base()
                    .font_weight(FontWeight(600))
                    .number_of_lines(1)
                    .text_color(move || current_theme().foreground),
                ),
        )
}

fn player_stage(
    state: AppState,
    page: PlayerPageState,
    fallback_title: String,
) -> impl IntoElement {
    view().w_full().child(dynamic(move || {
        if let Some((msg, retryable)) = page.playback_error.get() {
            let retry_sig = page.playback_retry;
            return error_state_view(msg, retryable, move || {
                retry_sig.update(|t| *t = t.saturating_add(1));
            })
            .into_element();
        }

        let Some(playback) = page.playback.get() else {
            return view()
                .w_full()
                .aspect_ratio(16.0 / 9.0)
                .rounded(px(RADIUS_MD))
                .bg(move || current_theme().muted)
                .items_center()
                .justify_center()
                .child(
                    text("正在解析播放流…")
                        .text_sm()
                        .text_color(move || current_theme().muted_foreground),
                )
                .into_element();
        };

        let (title, total_episodes) = page.detail.with(|d| match d {
            Some(item) => (item.title.clone(), item.episode_count.max(1)),
            None => (fallback_title.clone(), playback.ep_num.max(1)),
        });
        let prefs = state
            .library
            .snapshot
            .with_untracked(|s| s.preferences.clone());
        let initial_pos = state.library.snapshot.with_untracked(|s| {
            s.progress
                .iter()
                .find(|p| p.drama_id == page.drama_id && p.current_ep == playback.ep_num)
                .map_or(0.0, |p| p.position_secs)
        });

        let ep_sig = page.active_ep;
        let select_state = state.clone();
        let drama_id = page.drama_id;
        let on_select_episode: Rc<dyn Fn(u32)> = Rc::new(move |next_ep| {
            let clamped = next_ep.max(1);
            ep_sig.set(clamped);
            select_state.library.record_progress(RecordProgressInput {
                drama_id,
                ep_num: clamped,
                position_secs: 0.0,
                duration_secs: 0.0,
                latest_episode_count: total_episodes,
            });
        });

        let progress_state = state.clone();
        let current_ep = playback.ep_num;
        let last_committed = signal(-10.0_f64);
        let on_progress_commit: Rc<dyn Fn(f64, f64)> = Rc::new(move |pos, dur| {
            let prev = last_committed.get();
            if (pos - prev).abs() >= 3.0 || (dur > 0.0 && pos >= dur - 0.5) {
                last_committed.set(pos);
                progress_state.library.record_progress(RecordProgressInput {
                    drama_id,
                    ep_num: current_ep,
                    position_secs: pos,
                    duration_secs: dur,
                    latest_episode_count: total_episodes,
                });
            }
        });

        let err_sig = page.playback_error;
        let on_stream_error: Rc<dyn Fn(String)> = Rc::new(move |msg| {
            err_sig.set(Some((msg, true)));
        });

        bilibili_player_view(PlayerViewProps {
            playback,
            title,
            total_episodes,
            initial_position_secs: initial_pos,
            initial_volume: prefs.volume,
            initial_rate: prefs.playback_rate,
            initial_muted: prefs.muted,
            on_select_episode,
            on_progress_commit,
            on_stream_error,
        })
        .into_element()
    }))
}

fn player_side_panel(state: AppState, page: PlayerPageState) -> impl IntoElement {
    let tab_sig = page.active_tab;

    grouped_panel(
        view()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap_3()
            .child(dynamic(move || {
                let current = tab_sig.get();
                glass_tabs(
                    "详情面板切换",
                    vec![
                        TabItem {
                            title: "简介".into(),
                            selected: current == PanelTab::Intro,
                            on_press: Box::new(move || tab_sig.set(PanelTab::Intro)),
                        },
                        TabItem {
                            title: "选集".into(),
                            selected: current == PanelTab::Episodes,
                            on_press: Box::new(move || tab_sig.set(PanelTab::Episodes)),
                        },
                        TabItem {
                            title: "评论".into(),
                            selected: current == PanelTab::Comments,
                            on_press: Box::new(move || tab_sig.set(PanelTab::Comments)),
                        },
                    ],
                )
                .into_element()
            }))
            .child(scroll().flex_1().min_h_0().child(dynamic(
                move || match page.active_tab.get() {
                    PanelTab::Intro => intro_tab_view(&state, page).into_element(),
                    PanelTab::Episodes => episodes_tab_view(&state, page).into_element(),
                    PanelTab::Comments => comments_tab_view(&state, page).into_element(),
                },
            ))),
    )
}

fn intro_tab_view(state: &AppState, page: PlayerPageState) -> AnyElement {
    let Some(detail) = page.detail.get() else {
        let msg = page
            .detail_error
            .get()
            .map_or_else(|| "正在加载剧集简介…".to_owned(), |(m, _)| m);
        return text(msg)
            .text_sm()
            .text_color(move || current_theme().muted_foreground)
            .into_element();
    };

    let card = detail_to_card(&detail);
    let score_text = match detail.rating_count {
        Some(count) if detail.score > 0.0 => format!("{:.1} 分 · {count} 人评分", detail.score),
        None if detail.score > 0.0 => format!("{:.1} 分", detail.score),
        _ => "暂无评分".to_owned(),
    };

    let mut tag_pills = view().w_full().flex_row().flex_wrap().gap_2();
    for tag in &detail.tags {
        let label = tag.clone();
        let target_tag = tag.clone();
        let tag_state = state.clone();
        tag_pills = tag_pills.child(glass_button(
            label,
            ButtonVariant::Secondary,
            ControlSize::Sm,
            move || tag_state.open_tag_search(target_tag.clone()),
        ));
    }

    view()
        .w_full()
        .gap_3()
        .child(
            text(detail.title)
                .text_lg()
                .font_weight(FontWeight(600))
                .text_color(move || current_theme().foreground),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    text(score_text)
                        .text_xs()
                        .font_family("monospace")
                        .text_color(move || current_theme().primary),
                )
                .when(detail.badges.is_new, |r| {
                    r.child(glass_badge("新片", BadgeTone::New))
                })
                .when(detail.badges.is_original, |r| {
                    r.child(glass_badge("原创", BadgeTone::Original))
                })
                .when(detail.badges.is_hot, |r| {
                    r.child(glass_badge("热播", BadgeTone::Hot))
                }),
        )
        .when(!detail.tags.is_empty(), |col| col.child(tag_pills))
        .child(
            text(detail.description)
                .text_sm()
                .text_color(move || current_theme().muted_foreground),
        )
        .child(intro_actions_row(state, card))
        .into_element()
}

fn intro_actions_row(state: &AppState, card: DramaCard) -> impl IntoElement {
    let is_followed = state.library.is_followed(card.id);
    let follow_label = if is_followed { "已追剧" } else { "追剧" };
    let follow_lib = state.library.clone();
    let follow_card = card.clone();
    let dislike_lib = state.library.clone();
    let dislike_card = card.clone();
    let back_state = state.clone();
    let tag_filter_lib = state.library.clone();

    view()
        .w_full()
        .flex_row()
        .flex_wrap()
        .gap_2()
        .child(glass_button(
            follow_label,
            if is_followed {
                ButtonVariant::Secondary
            } else {
                ButtonVariant::Primary
            },
            ControlSize::Md,
            move || follow_lib.toggle_follow(&follow_card),
        ))
        .child(glass_button(
            "按标签屏蔽…",
            ButtonVariant::Outline,
            ControlSize::Md,
            move || tag_filter_lib.open_tag_filter(card.clone()),
        ))
        .child(glass_button(
            "不喜欢",
            ButtonVariant::Danger,
            ControlSize::Md,
            move || {
                dislike_lib.dislike_drama(&dislike_card);
                back_state.go_back();
            },
        ))
}

fn episodes_tab_view(state: &AppState, page: PlayerPageState) -> AnyElement {
    let Some(detail) = page.detail.get() else {
        return text("正在加载分集列表…")
            .text_sm()
            .text_color(move || current_theme().muted_foreground)
            .into_element();
    };

    let progress = state.library.progress_for(page.drama_id);
    let active_ep = page.active_ep.get();
    let total_eps = detail.episode_count.max(1);
    let ep_sig = page.active_ep;
    let lib = state.library.clone();
    let drama_id = page.drama_id;

    episode_grid_view(&detail.episodes, progress.as_ref(), active_ep, move |ep| {
        ep_sig.set(ep);
        lib.record_progress(RecordProgressInput {
            drama_id,
            ep_num: ep,
            position_secs: 0.0,
            duration_secs: 0.0,
            latest_episode_count: total_eps,
        });
    })
    .into_element()
}

fn comments_tab_view(state: &AppState, page: PlayerPageState) -> AnyElement {
    let ep_num = page.active_ep.get();
    let comments = page.comments.get();
    let loading = page.comments_loading.get();
    let error = page.comments_error.get();
    let retry_sig = page.comments_retry;
    let gw = state.gateway.clone();
    let drama_id = page.drama_id;
    let comments_sig = page.comments;

    comment_list_view(
        ep_num,
        &comments,
        loading,
        error.as_deref(),
        move || retry_sig.update(|t| *t = t.saturating_add(1)),
        move |comment_id| {
            let api_gw = gw.clone();
            let target_sig = comments_sig;
            drop(spawn(async move {
                let query = CommentRepliesQuery {
                    drama_id,
                    comment_id,
                    page: PageRequest { page: 1, size: 20 },
                };
                if let Ok(page_res) = api_gw.api().list_comment_replies(query).await {
                    target_sig.update(|list| {
                        if let Some(comment) = list.iter_mut().find(|c| c.id == comment_id) {
                            comment.replies = page_res.items;
                        }
                    });
                }
            }));
        },
    )
    .into_element()
}

fn detail_to_card(detail: &DramaDetail) -> DramaCard {
    DramaCard {
        id: detail.id,
        title: detail.title.clone(),
        description: detail.description.clone(),
        cover_url: detail.cover_url.clone(),
        raw_cover_url: detail.raw_cover_url.clone(),
        episode_count: detail.episode_count,
        total_episodes: detail.total_episodes,
        is_finished: detail.is_finished,
        episode_status_label: if detail.is_finished {
            format!("全 {} 集", detail.episode_count)
        } else {
            format!("更新至 {} 集", detail.episode_count)
        },
        score: detail.score,
        tags: detail.tags.clone(),
        play_count: detail.play_count,
        play_count_label: String::new(),
        badges: detail.badges,
        last_ep_at: 0,
        new_at: 0,
        author_name: detail.author_name.clone(),
    }
}
