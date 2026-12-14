//! Unit tests for `hg-client-entities` pure state helpers.

use hg_contracts_library::{EpisodeWatchStatus, WatchProgress};

use crate::episode_grid::episode_watch_status;

fn sample_progress(current_ep: u32, max_watched_ep: u32) -> WatchProgress {
    WatchProgress {
        drama_id: 42,
        current_ep,
        position_secs: 30.0,
        duration_secs: 120.0,
        max_watched_ep,
        known_episode_count: 20,
        updated_at_ms: 1_700_000_000_000,
    }
}

#[test]
fn episode_status_distinguishes_current_rewatch_watched_and_unwatched() {
    let progress = sample_progress(3, 8);

    assert_eq!(
        episode_watch_status(3, 3, Some(&progress)),
        EpisodeWatchStatus::RewatchingOld
    );
    assert_eq!(
        episode_watch_status(8, 8, Some(&progress)),
        EpisodeWatchStatus::Current
    );
    assert_eq!(
        episode_watch_status(9, 9, Some(&progress)),
        EpisodeWatchStatus::Current
    );
    assert_eq!(
        episode_watch_status(5, 3, Some(&progress)),
        EpisodeWatchStatus::Watched
    );
    assert_eq!(
        episode_watch_status(10, 3, Some(&progress)),
        EpisodeWatchStatus::Unwatched
    );
}

#[test]
fn episode_status_without_progress_marks_only_active_as_current() {
    assert_eq!(
        episode_watch_status(1, 1, None),
        EpisodeWatchStatus::Current
    );
    assert_eq!(
        episode_watch_status(2, 1, None),
        EpisodeWatchStatus::Unwatched
    );
}
