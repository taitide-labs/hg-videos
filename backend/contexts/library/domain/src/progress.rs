//! Pure dual-track watch progress domain logic.

use hg_contracts_library::{EpisodeWatchStatus, RecordProgressInput, WatchProgress};

/// Applies a watch-progress update using the dual-track watermark rule.
///
/// Updates `current_ep` and clamps `position_secs` to `0.0..=duration_secs`,
/// while monotonically advancing `max_watched_ep` and `known_episode_count`.
#[must_use]
pub fn apply_watch_progress(
    existing: Option<&WatchProgress>,
    input: &RecordProgressInput,
    now_ms: i64,
) -> WatchProgress {
    let duration_secs = if input.duration_secs.is_finite() && input.duration_secs > 0.0 {
        input.duration_secs
    } else {
        0.0
    };
    let position_secs = if input.position_secs.is_finite() {
        input.position_secs.clamp(0.0, duration_secs)
    } else {
        0.0
    };
    let prev_max_watched = existing.map_or(0, |prev| prev.max_watched_ep);
    let prev_known_count = existing.map_or(0, |prev| prev.known_episode_count);

    WatchProgress {
        drama_id: input.drama_id,
        current_ep: input.ep_num,
        position_secs,
        duration_secs,
        max_watched_ep: prev_max_watched.max(input.ep_num),
        known_episode_count: prev_known_count.max(input.latest_episode_count),
        updated_at_ms: now_ms,
    }
}

/// Computes the per-episode watch status for the episode selector.
#[must_use]
pub fn episode_watch_status(
    progress: Option<&WatchProgress>,
    active_ep: u32,
    ep_num: u32,
) -> EpisodeWatchStatus {
    if ep_num == active_ep {
        if progress.is_some_and(|p| ep_num < p.max_watched_ep) {
            EpisodeWatchStatus::RewatchingOld
        } else {
            EpisodeWatchStatus::Current
        }
    } else if progress.is_some_and(|p| ep_num <= p.max_watched_ep) {
        EpisodeWatchStatus::Watched
    } else {
        EpisodeWatchStatus::Unwatched
    }
}

/// Formats a card progress badge label and update-indicator flag.
#[must_use]
pub fn format_progress_badge(
    progress: Option<&WatchProgress>,
    latest_episode_count: u32,
) -> Option<(String, bool)> {
    progress.map(|p| {
        let label = format!("上次看到第 {} 集", p.current_ep);
        let has_update = p.has_update(latest_episode_count);
        (label, has_update)
    })
}
