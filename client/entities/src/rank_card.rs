//! Ranking board drama card entity combining `drama_card_view` with rank badge and metric label.

use hg_client_shared::ui::surfaces::{BadgeTone, glass_badge};
use hg_client_shared::ui::tokens::{RADIUS_SM, current_theme, palette};
use hg_contracts_catalog::{DramaCard, RankEntry};
use hg_contracts_library::WatchProgress;
use nsh_core::prelude::*;

use crate::drama_card::drama_card_view;

/// Renders a ranked drama card with tabular-nums rank badge (`01`, `02`, ...) and metric label.
#[expect(
    clippy::too_many_arguments,
    reason = "forwards drama card callbacks alongside the rank entry"
)]
pub fn rank_card_view(
    entry: &RankEntry,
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
    let rank_num = entry.rank;
    let metric_label = entry.metric_label.clone();
    let category_name = entry.category_name.clone();
    let rank_badge = format!("{rank_num:02}");
    let is_top_three = rank_num <= 3;

    let inner_card = drama_card_view(
        &entry.card,
        progress,
        is_followed,
        active_preview_url,
        on_open,
        on_hover_enter,
        on_hover_leave,
        on_toggle_follow,
        on_dislike_drama,
        on_open_tag_filter,
    );

    view()
        .w_full()
        .gap_1()
        .child(
            view()
                .relative()
                .w_full()
                .child(inner_card)
                .child(rank_badge_pill(rank_badge, is_top_three)),
        )
        .child(rank_metric_row(metric_label, category_name))
}

fn rank_badge_pill(label: String, is_top_three: bool) -> impl IntoElement {
    view()
        .absolute()
        .top_2()
        .right_2()
        .px_2()
        .py(px(2.0))
        .rounded(px(RADIUS_SM))
        .bg(move || {
            if is_top_three {
                palette().badge_hot
            } else {
                palette().scrim_badge
            }
        })
        .items_center()
        .justify_center()
        .child(
            text(label)
                .text_xs()
                .font_family("monospace")
                .font_weight(FontWeight(600))
                .text_color(move || palette().on_scrim),
        )
}

fn rank_metric_row(metric_label: String, category_name: String) -> impl IntoElement {
    view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_2()
        .when(!metric_label.is_empty(), |row| {
            row.child(
                text(metric_label)
                    .text_xs()
                    .font_family("monospace")
                    .font_weight(FontWeight(500))
                    .text_color(move || current_theme().primary),
            )
        })
        .when(!category_name.is_empty(), |row| {
            row.child(glass_badge(category_name, BadgeTone::Neutral))
        })
}
