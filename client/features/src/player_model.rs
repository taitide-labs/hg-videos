//! Pure, UI-independent Bilibili-style playback state machine.

/// Canonical Bilibili-style discrete playback speed ladder.
pub const SPEED_STEPS: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];

/// Temporary speed rate while holding long-press on the player surface.
pub const LONG_PRESS_BOOST_RATE: f32 = 2.0;

/// Pure playback state machine shared by desktop keyboard shortcuts, mobile gestures, and HUD controls.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerModel {
    /// Whether playback is currently paused.
    pub paused: bool,
    /// Whether audio output is muted.
    pub muted: bool,
    /// Audio volume clamped to `0.0..=1.0`.
    pub volume: f32,
    /// Effective playback rate (`0.5..=3.0`).
    pub rate: f32,
    /// Current playback position in seconds.
    pub position_secs: f64,
    /// Known media duration in seconds.
    pub duration_secs: f64,
    /// Whether the stream is currently buffering.
    pub buffering: bool,
    /// Whether the window is in fullscreen mode.
    pub fullscreen: bool,
    boost_prior_rate: Option<f32>,
}

impl Default for PlayerModel {
    fn default() -> Self {
        Self::new(1.0, 1.0, false)
    }
}

impl PlayerModel {
    /// Creates a new playback model with clamped volume and normalized speed rate.
    #[must_use]
    pub fn new(volume: f32, rate: f32, muted: bool) -> Self {
        Self {
            paused: false,
            muted,
            volume: volume.clamp(0.0, 1.0),
            rate: normalize_rate(rate),
            position_secs: 0.0,
            duration_secs: 0.0,
            buffering: false,
            fullscreen: false,
            boost_prior_rate: None,
        }
    }

    /// Increases playback rate to the next discrete step in [`SPEED_STEPS`].
    pub fn speed_up(&mut self) -> f32 {
        self.boost_prior_rate = None;
        let next = SPEED_STEPS
            .iter()
            .copied()
            .find(|&step| step > self.rate + f32::EPSILON)
            .unwrap_or(3.0);
        self.rate = next;
        self.rate
    }

    /// Decreases playback rate to the previous discrete step in [`SPEED_STEPS`].
    pub fn speed_down(&mut self) -> f32 {
        self.boost_prior_rate = None;
        let prev = SPEED_STEPS
            .iter()
            .rev()
            .copied()
            .find(|&step| step < self.rate - f32::EPSILON)
            .unwrap_or(0.5);
        self.rate = prev;
        self.rate
    }

    /// Resets playback rate back to `1.0x`.
    pub fn reset_speed(&mut self) -> f32 {
        self.boost_prior_rate = None;
        self.rate = 1.0;
        self.rate
    }

    /// Cycles playback speed forward, wrapping from `3.0x` back to `0.5x`.
    pub fn cycle_speed(&mut self) -> f32 {
        self.boost_prior_rate = None;
        let next = SPEED_STEPS
            .iter()
            .copied()
            .find(|&step| step > self.rate + f32::EPSILON)
            .unwrap_or(0.5);
        self.rate = next;
        self.rate
    }

    /// Seeks relative to the current position, clamped to valid media bounds.
    pub fn seek_by(&mut self, delta_secs: f64) -> f64 {
        self.seek_to(self.position_secs + delta_secs)
    }

    /// Seeks to an absolute timestamp, clamped to `0.0..=duration_secs` (or `>= 0.0` if duration is unknown).
    pub fn seek_to(&mut self, target_secs: f64) -> f64 {
        let safe = if target_secs.is_finite() {
            target_secs.max(0.0)
        } else {
            0.0
        };
        self.position_secs = if self.duration_secs > 0.0 {
            safe.min(self.duration_secs)
        } else {
            safe
        };
        self.position_secs
    }

    /// Adjusts volume by `delta`, clamped to `0.0..=1.0`, unmuting when raised above zero.
    pub fn adjust_volume(&mut self, delta: f32) -> f32 {
        let next = (self.volume + delta).clamp(0.0, 1.0);
        self.volume = next;
        if delta > 0.0 && next > 0.0 {
            self.muted = false;
        }
        self.volume
    }

    /// Toggles audio mute state and returns the new muted flag.
    pub fn toggle_mute(&mut self) -> bool {
        self.muted = !self.muted;
        self.muted
    }

    /// Toggles pause state and returns the new paused flag.
    pub fn toggle_pause(&mut self) -> bool {
        self.paused = !self.paused;
        self.paused
    }

    /// Toggles fullscreen state and returns the new fullscreen flag.
    pub fn toggle_fullscreen(&mut self) -> bool {
        self.fullscreen = !self.fullscreen;
        self.fullscreen
    }

    /// Engages temporary `2.0x` long-press boost, preserving the prior playback rate.
    pub fn start_long_press_boost(&mut self) -> f32 {
        if self.boost_prior_rate.is_none() {
            self.boost_prior_rate = Some(self.rate);
        }
        self.rate = LONG_PRESS_BOOST_RATE;
        self.rate
    }

    /// Restores the playback rate captured before long-press boost began.
    pub fn end_long_press_boost(&mut self) -> f32 {
        if let Some(prior) = self.boost_prior_rate.take() {
            self.rate = prior;
        }
        self.rate
    }

    /// Returns whether long-press `2.0x` boost is currently active.
    #[must_use]
    pub const fn is_boosting(&self) -> bool {
        self.boost_prior_rate.is_some()
    }

    /// Maps a vertical swipe displacement into a target episode number when exceeding `threshold`.
    #[must_use]
    pub fn vertical_swipe_episode(
        delta_y: f32,
        threshold: f32,
        current_ep: u32,
        total_eps: u32,
    ) -> Option<u32> {
        let min_dist = threshold.abs().max(1.0);
        if delta_y <= -min_dist {
            (current_ep < total_eps).then_some(current_ep.saturating_add(1))
        } else if delta_y >= min_dist {
            (current_ep > 1).then_some(current_ep.saturating_sub(1))
        } else {
            None
        }
    }

    /// Formats a timestamp in seconds as zero-padded `MM:SS` for tabular-nums display.
    #[must_use]
    pub fn format_timecode(secs: f64) -> String {
        let clamped = if secs.is_finite() && secs > 0.0 {
            secs.floor()
        } else {
            0.0
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped is finite and non-negative before integer conversion"
        )]
        let total_secs = clamped as u64;
        let minutes = total_secs / 60;
        let seconds = total_secs % 60;
        format!("{minutes:02}:{seconds:02}")
    }
}

fn normalize_rate(rate: f32) -> f32 {
    if !rate.is_finite() {
        return 1.0;
    }
    rate.clamp(0.5, 3.0)
}
