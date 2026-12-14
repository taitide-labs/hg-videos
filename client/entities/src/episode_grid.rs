//! Episode grid entity visualizing dual-track watch status (`Current`, `RewatchingOld`, `Watched`, `Unwatched`).

use hg_client_shared::ui::motion::INSTANT_MS;
use hg_client_shared::ui::surfaces::{BadgeTone, glass_badge};
use hg_client_shared::ui::tokens::{RADIUS_MD, current_theme};
use hg_contracts_catalog::EpisodeSummary;
use hg_contracts_library::{EpisodeWatchStatus, WatchProgress};
use nsh_core::prelude::*;

/// Computes the dual-track watch status for episode `ep_num`.
#[must_use]
pub const fn episode_watch_status(
    ep_num: u32,
    active_ep: u32,
    progress: Option<&WatchProgress>,
) -> EpisodeWatchStatus {
    let max_watched = match progress {
        Some(p) => p.max_watched_ep,
        None => 0,
    };
    if ep_num == active_ep {
        if ep_num < max_watched {
            EpisodeWatchStatus::RewatchingOld
        } else {
            EpisodeWatchStatus::Current
        }
    } else if max_watched > 0 && ep_num <= max_watched {
        EpisodeWatchStatus::Watched
    } else {
        EpisodeWatchStatus::Unwatched
    }
}

/// Renders the selectable episode grid with tabular-nums labels and dual-track state indicators.
pub fn episode_grid_view(
    episodes: &[EpisodeSummary],
    progress: Option<&WatchProgress>,
    active_ep: u32,
    on_select_ep: impl Fn(u32) + Clone + 'static,
) -> impl IntoElement {
    let mut grid = view().w_full().flex_row().flex_wrap().gap_2();

    for ep in episodes {
        let status = episode_watch_status(ep.ep_num, active_ep, progress);
        let select_cb = on_select_ep.clone();
        grid = grid.child(episode_cell(ep.ep_num, status, select_cb));
    }

    grid
}

fn episode_cell(
    ep_num: u32,
    status: EpisodeWatchStatus,
    on_select_ep: impl Fn(u32) + 'static,
) -> impl IntoElement {
    let num_label = format!("{ep_num:02}");
    let is_rewatching = matches!(status, EpisodeWatchStatus::RewatchingOld);
    let is_watched = matches!(status, EpisodeWatchStatus::Watched);
    let cell_h = if is_desktop() { 40.0 } else { 48.0 };

    view()
        .min_w(px(56.0))
        .min_h(px(cell_h))
        .px_2()
        .py_1()
        .rounded(px(RADIUS_MD))
        .items_center()
        .justify_center()
        .gap(px(2.0))
        .bg(move || cell_bg(status))
        .border_1()
        .border_color(move || cell_border(status))
        .transition_colors()
        .duration(INSTANT_MS)
        .ease_out()
        .on_press(move || on_select_ep(ep_num))
        .child(
            text(num_label)
                .text_sm()
                .font_family("monospace")
                .font_weight(FontWeight(600))
                .text_color(move || cell_fg(status)),
        )
        .when(is_rewatching, |v| {
            v.child(glass_badge("回看", BadgeTone::Update))
        })
        .when(is_watched, |v| {
            v.child(
                text("已看")
                    .text_xs()
                    .text_color(move || current_theme().muted_foreground),
            )
        })
}

fn cell_bg(status: EpisodeWatchStatus) -> AdaptiveColor {
    let t = current_theme();
    match status {
        EpisodeWatchStatus::Current => t.primary,
        EpisodeWatchStatus::RewatchingOld | EpisodeWatchStatus::Watched => t.muted,
        EpisodeWatchStatus::Unwatched => t.card,
    }
}

fn cell_border(status: EpisodeWatchStatus) -> AdaptiveColor {
    let t = current_theme();
    match status {
        EpisodeWatchStatus::Current | EpisodeWatchStatus::RewatchingOld => t.primary,
        EpisodeWatchStatus::Watched | EpisodeWatchStatus::Unwatched => t.border,
    }
}

fn cell_fg(status: EpisodeWatchStatus) -> AdaptiveColor {
    let t = current_theme();
    match status {
        EpisodeWatchStatus::Current => t.primary_foreground,
        EpisodeWatchStatus::RewatchingOld | EpisodeWatchStatus::Unwatched => t.foreground,
        EpisodeWatchStatus::Watched => t.muted_foreground,
    }
}
