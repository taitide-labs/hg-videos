//! Pure preference normalization and bounds clamping.

use hg_contracts_library::AppPreferences;

/// Maximum number of route scroll offsets retained in persisted preferences.
pub const MAX_SCROLL_OFFSETS: usize = 32;

/// Minimum allowed playback rate.
pub const MIN_PLAYBACK_RATE: f32 = 0.5;

/// Maximum allowed playback rate.
pub const MAX_PLAYBACK_RATE: f32 = 3.0;

/// Clamps playback rate, volume, and deduplicates/caps scroll offsets to safe bounds.
#[must_use]
pub fn clamp_preferences(mut prefs: AppPreferences) -> AppPreferences {
    prefs.playback_rate = if prefs.playback_rate.is_finite() {
        prefs
            .playback_rate
            .clamp(MIN_PLAYBACK_RATE, MAX_PLAYBACK_RATE)
    } else {
        1.0
    };
    prefs.volume = if prefs.volume.is_finite() {
        prefs.volume.clamp(0.0, 1.0)
    } else {
        1.0
    };

    let mut deduped: Vec<(String, f32)> = Vec::new();
    for (route, offset) in prefs.scroll_offsets {
        if route.is_empty() {
            continue;
        }
        let safe_offset = if offset.is_finite() {
            offset.max(0.0)
        } else {
            0.0
        };
        deduped.retain(|(existing_route, _)| existing_route != &route);
        deduped.push((route, safe_offset));
    }
    if deduped.len() > MAX_SCROLL_OFFSETS {
        let excess = deduped.len().saturating_sub(MAX_SCROLL_OFFSETS);
        deduped.drain(..excess);
    }
    prefs.scroll_offsets = deduped;
    prefs
}
