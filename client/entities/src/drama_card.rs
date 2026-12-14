//! Poster-first drama card entity with coexisting badges, hover preview, and context menu.

use hg_client_shared::ui::controls::{ContextAction, glass_context_menu};
use hg_client_shared::ui::icons::{IconName, icon};
use hg_client_shared::ui::motion::FAST_MS;
use hg_client_shared::ui::surfaces::{BadgeTone, glass_badge, poster_bottom_scrim};
use hg_client_shared::ui::tokens::{RADIUS_LG, current_theme, palette};
use hg_contracts_catalog::{DramaBadges, DramaCard};
use hg_contracts_library::WatchProgress;
use nsh_core::prelude::*;

/// Renders a 2:3 poster drama card with badges, bottom scrim, hover preview, and context menu.
#[expect(
    clippy::too_many_arguments,
    reason = "explicit drama card props match the entity view contract"
)]
pub fn drama_card_view(
    card: &DramaCard,
    progress: Option<&WatchProgress>,
    is_followed: bool,
    active_preview_url: Option<String>,
    on_open: impl Fn(i64) + 'static,
    on_hover_enter: impl Fn(DramaCard) + 'static,
    on_hover_leave: impl Fn(i64) + 'static,
    on_toggle_follow: impl Fn(DramaCard) + 'static,
    on_dislike_drama: impl Fn(DramaCard) + 'static,
    on_open_tag_filter: impl Fn(DramaCard) + 'static,
) -> impl IntoElement {
    let card_id = card.id;
    let hover_card = card.clone();
    let actions = build_context_actions(
        card,
        is_followed,
        on_toggle_follow,
        on_dislike_drama,
        on_open_tag_filter,
    );

    let trigger = view()
        .w_full()
        .gap_2()
        .on_press(move || on_open(card_id))
        .on_mouse_enter(move |_: &MouseEvent| on_hover_enter(hover_card.clone()))
        .on_mouse_leave(move |_: &MouseEvent| on_hover_leave(card_id))
        .child(poster_container(card, progress, active_preview_url))
        .child(card_metadata_footer(card, is_followed));

    glass_context_menu(trigger, actions)
}

fn poster_container(
    card: &DramaCard,
    progress: Option<&WatchProgress>,
    active_preview_url: Option<String>,
) -> impl IntoElement {
    let is_previewing = active_preview_url.is_some();
    let media_layer = poster_media_layer(card, active_preview_url);
    let badges_layer = poster_badges_overlay(card.badges);
    let scrim_layer = poster_scrim_overlay(card, progress);

    view()
        .w_full()
        .aspect_ratio(2.0 / 3.0)
        .rounded(px(RADIUS_LG))
        .overflow_hidden()
        .relative()
        .bg(move || current_theme().muted)
        .border_1()
        .border_color(move || current_theme().border)
        .transition_transform()
        .duration(FAST_MS)
        .ease_out()
        .child(media_layer)
        .when(is_previewing && !card.description.is_empty(), |v| {
            v.child(preview_synopsis_overlay(&card.description))
        })
        .child(badges_layer)
        .child(scrim_layer)
}

fn poster_media_layer(card: &DramaCard, active_preview_url: Option<String>) -> impl IntoElement {
    let cover_url = card.cover_url.clone();
    match active_preview_url {
        Some(preview_url) => view()
            .size_full()
            .child(
                video(preview_url)
                    .poster(cover_url)
                    .muted(true)
                    .paused(false)
                    .repeat(true)
                    .controls(false)
                    .size_full(),
            )
            .into_element(),
        None => image(cover_url)
            .object_fit(ResizeMode::Cover)
            .size_full()
            .into_element(),
    }
}

fn preview_synopsis_overlay(description: &str) -> impl IntoElement {
    let synopsis = description.to_owned();
    view()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .px_2()
        .pt_8()
        .pb_2()
        .bg(move || palette().scrim_bottom)
        .child(
            text(synopsis)
                .text_xs()
                .number_of_lines(2)
                .text_color(move || palette().on_scrim),
        )
}

fn poster_badges_overlay(badges: DramaBadges) -> impl IntoElement {
    view()
        .absolute()
        .top_2()
        .left_2()
        .flex_row()
        .flex_wrap()
        .gap_1()
        .when(badges.is_new, |v| {
            v.child(glass_badge("新片", BadgeTone::New))
        })
        .when(badges.is_original, |v| {
            v.child(glass_badge("原创", BadgeTone::Original))
        })
        .when(badges.is_hot, |v| {
            v.child(glass_badge("热播", BadgeTone::Hot))
        })
}

fn poster_scrim_overlay(card: &DramaCard, progress: Option<&WatchProgress>) -> impl IntoElement {
    let episode_label = card.episode_status_label.clone();
    let score_label = (card.score > 0.0).then(|| format!("{:.1}", card.score));
    let play_label = card.play_count_label.clone();
    let progress_row = progress.map(|p| {
        (
            format!("上次看到第 {} 集", p.current_ep),
            p.has_update(card.episode_count),
        )
    });

    view()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .child(poster_bottom_scrim(
            view()
                .w_full()
                .gap_1()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .child(
                            text(episode_label)
                                .text_xs()
                                .font_weight(FontWeight(500))
                                .text_color(move || palette().on_scrim),
                        )
                        .when_some(score_label, |row, score| {
                            row.child(
                                text(score)
                                    .text_xs()
                                    .font_family("monospace")
                                    .font_weight(FontWeight(600))
                                    .text_color(move || palette().on_scrim),
                            )
                        }),
                )
                .child(
                    text(play_label)
                        .text_xs()
                        .font_family("monospace")
                        .text_color(move || palette().on_scrim.opacity(0.86)),
                )
                .when_some(progress_row, |col, (last_ep_text, has_update)| {
                    col.child(
                        view()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_1()
                            .child(
                                text(last_ep_text)
                                    .text_xs()
                                    .text_color(move || palette().on_scrim),
                            )
                            .when(has_update, |r| {
                                r.child(glass_badge("有更新", BadgeTone::Update))
                            }),
                    )
                }),
        ))
}

fn card_metadata_footer(card: &DramaCard, is_followed: bool) -> impl IntoElement {
    let title = card.title.clone();
    let tags_preview = card
        .tags
        .iter()
        .take(2)
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ");

    view()
        .w_full()
        .gap_1()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_1()
                .child(
                    text(title)
                        .text_sm()
                        .font_weight(FontWeight(500))
                        .number_of_lines(1)
                        .text_color(move || current_theme().foreground),
                )
                .when(is_followed, |row| {
                    row.child(icon(IconName::BookmarkFilled, 14.0, move || {
                        current_theme().primary
                    }))
                }),
        )
        .when(!tags_preview.is_empty(), |col| {
            col.child(
                text(tags_preview)
                    .text_xs()
                    .number_of_lines(1)
                    .text_color(move || current_theme().muted_foreground),
            )
        })
}

fn build_context_actions(
    card: &DramaCard,
    is_followed: bool,
    on_toggle_follow: impl Fn(DramaCard) + 'static,
    on_dislike_drama: impl Fn(DramaCard) + 'static,
    on_open_tag_filter: impl Fn(DramaCard) + 'static,
) -> Vec<ContextAction> {
    let follow_card = card.clone();
    let filter_card = card.clone();
    let dislike_card = card.clone();

    let (follow_label, follow_icon) = if is_followed {
        ("取消追剧", IconName::BookmarkFilled)
    } else {
        ("追剧", IconName::Bookmark)
    };

    vec![
        ContextAction {
            label: follow_label.into(),
            icon_name: follow_icon,
            destructive: false,
            on_select: Box::new(move || on_toggle_follow(follow_card.clone())),
        },
        ContextAction {
            label: "按标签组合屏蔽…".into(),
            icon_name: IconName::Filter,
            destructive: false,
            on_select: Box::new(move || on_open_tag_filter(filter_card.clone())),
        },
        ContextAction {
            label: "不喜欢此剧".into(),
            icon_name: IconName::EyeOff,
            destructive: true,
            on_select: Box::new(move || on_dislike_drama(dislike_card.clone())),
        },
    ]
}
