//! Pure follow list and progress collection update helpers.

use hg_contracts_library::{FollowedDrama, RecordProgressInput, WatchProgress};

use crate::progress::apply_watch_progress;

/// Toggles a drama in the followed list, returning `(updated_list, is_now_followed)`.
#[must_use]
pub fn apply_toggle_follow(
    followed: &[FollowedDrama],
    drama: FollowedDrama,
) -> (Vec<FollowedDrama>, bool) {
    let mut next = followed.to_vec();
    if let Some(pos) = next.iter().position(|item| item.drama_id == drama.drama_id) {
        next.remove(pos);
        (next, false)
    } else {
        next.push(drama);
        (next, true)
    }
}

/// Upserts a drama's dual-track watch progress within a collection.
#[must_use]
pub fn upsert_watch_progress(
    records: &[WatchProgress],
    input: &RecordProgressInput,
    now_ms: i64,
) -> (Vec<WatchProgress>, WatchProgress) {
    let mut next = records.to_vec();
    if let Some(slot) = next.iter_mut().find(|item| item.drama_id == input.drama_id) {
        let updated = apply_watch_progress(Some(slot), input, now_ms);
        *slot = updated.clone();
        (next, updated)
    } else {
        let created = apply_watch_progress(None, input, now_ms);
        next.push(created.clone());
        (next, created)
    }
}
