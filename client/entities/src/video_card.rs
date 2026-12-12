//! 可复用视频卡片组件：遵循等宽数字、16:9 防抖占位与语义角标规范。

use client_shared::format::{
    format_duration, format_episode_status, format_play_count, is_new_release,
};
use client_shared::ui::badge::{BadgeTone, pill_badge};
use client_shared::ui::icon::{IconKind, icon_tinted};
use client_shared::ui::surface::interactive_card;
use contracts_catalog::types::{VideoId, VideoSummary};
use nsh_base::theme;
use nsh_core::prelude::*;

/// 构造标准视频摘要卡片（支持可选榜单名次角标）。
pub fn video_card(
    video: &VideoSummary,
    now_secs: u64,
    rank: Option<usize>,
    on_press: impl Fn(VideoId) + 'static,
) -> AnyElement {
    let video_id = video.id;
    let title = video.title.clone();
    let category_label = video.category.label();
    let duration_text = format_duration(video.duration_seconds);
    let play_count_text = format!("{} 播放", format_play_count(video.play_count));
    let episode_text = format_episode_status(video.is_finished, video.episode_count);
    let show_new = is_new_release(video.new_at, now_secs);
    let accessible_summary =
        format!("{title}，{category_label}，{episode_text}，{play_count_text}");

    let poster = poster_box(category_label, duration_text, rank);
    let badges = badges_row(video.is_original, video.is_hot, show_new);
    let tags = tags_row(&video.tags);

    interactive_card(
        accessible_summary,
        move || on_press(video_id),
        view()
            .w_full()
            .gap_2()
            .child(poster)
            .child(badges)
            .child(
                text(title)
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .number_of_lines(2)
                    .text_color(move || theme().card_foreground),
            )
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        text(play_count_text)
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || theme().muted_foreground),
                    )
                    .child(
                        text(episode_text)
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || theme().muted_foreground),
                    ),
            )
            .child(tags),
    )
    .into_element()
}

fn poster_box(
    category_label: &'static str,
    duration_text: String,
    rank: Option<usize>,
) -> impl IntoElement {
    let mut top_left = view().flex_row().items_center().gap_1();
    if let Some(pos) = rank {
        top_left = top_left.child(pill_badge(format!("#{pos}"), BadgeTone::Primary));
    }
    top_left = top_left.child(pill_badge(category_label, BadgeTone::Muted));

    view()
        .w_full()
        .aspect_ratio(16.0 / 9.0)
        .rounded(move || theme().radius)
        .bg(move || theme().muted)
        .overflow_hidden()
        .p_2()
        .justify_between()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(top_left),
        )
        .child(
            view()
                .flex_1()
                .items_center()
                .justify_center()
                .child(icon_tinted(IconKind::Film, 28.0, move || {
                    theme().muted_foreground
                })),
        )
        .child(
            view().flex_row().justify_end().child(
                view()
                    .px_2()
                    .py_0p5()
                    .rounded(px(4.0))
                    .bg(move || theme().background)
                    .child(
                        text(duration_text)
                            .text_xs()
                            .tabular_nums()
                            .text_color(move || theme().foreground),
                    ),
            ),
        )
}

fn badges_row(is_original: bool, is_hot: bool, is_new: bool) -> View {
    let mut row = view().flex_row().flex_wrap().items_center().gap_1();
    if is_original {
        row = row.child(pill_badge("原创", BadgeTone::Primary));
    }
    if is_hot {
        row = row.child(pill_badge("热播", BadgeTone::Accent));
    }
    if is_new {
        row = row.child(pill_badge("新片", BadgeTone::Accent));
    }
    row
}

fn tags_row(tags: &[String]) -> View {
    let mut row = view().flex_row().flex_wrap().items_center().gap_1();
    for tag in tags.iter().take(3) {
        row = row.child(pill_badge(tag.clone(), BadgeTone::Muted));
    }
    row
}
