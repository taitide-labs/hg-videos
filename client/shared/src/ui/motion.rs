//! Motion tokens, spring presets, and interaction timing constants.

use nsh_core::prelude::Spring;

/// Instant hover wash / color transition duration (ms).
pub const INSTANT_MS: f32 = 120.0;
/// Fast press and control feedback duration (ms).
pub const FAST_MS: f32 = 180.0;
/// Base selection slide, icon swap, and overlay transition duration (ms).
pub const BASE_MS: f32 = 240.0;
/// Slow reveal for dialogs and sheets (ms).
pub const SLOW_MS: f32 = 340.0;

/// Desktop card hover intent delay before triggering muted preview (ms).
pub const HOVER_INTENT_DELAY_MS: u64 = 320;
/// Player HUD auto-hide inactivity delay (ms).
pub const PLAYER_HUD_IDLE_MS: u64 = 3000;
/// Delayed loading indicator threshold to prevent fast-cache spinner flicker (ms).
pub const LOADING_DELAY_MS: u64 = 120;

/// Critically damped structural spring for sheets, drawers, and vertical swipe snapping.
#[must_use]
pub fn spring_structural() -> Spring {
    Spring::new(260.0).damping_ratio(0.92)
}

/// Playful low-damping spring for small acknowledgements such as follow toggles.
#[must_use]
pub fn spring_playful() -> Spring {
    Spring::from_stiffness(180.0).damping_ratio(0.72)
}
