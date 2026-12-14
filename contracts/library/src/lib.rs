//! Local library contracts: follows, dislikes, tag-combo filters, dual-track progress, and preferences.

use serde::{Deserialize, Serialize};

/// Application theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ThemeMode {
    /// Follow OS appearance.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Top-level navigation section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NavSection {
    /// Discover page.
    #[default]
    Discover,
    /// Ranking boards.
    Rank,
    /// Search page.
    Search,
    /// Settings page.
    Settings,
}

/// Inclusion-based tag combination filter: hides dramas containing ALL listed tags.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DislikeTagFilter {
    /// Stable rule ID.
    pub id: String,
    /// Normalized sorted non-empty list of Chinese tags.
    pub tags: Vec<String>,
}

/// Local dislike & tag-combination exclusion rules.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DislikeRules {
    /// Explicitly disliked drama IDs.
    pub drama_ids: Vec<i64>,
    /// Single-tag or multi-tag combination exclusion rules.
    pub tag_filters: Vec<DislikeTagFilter>,
}

/// Dual-track watch progress for a drama.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchProgress {
    /// Drama ID.
    pub drama_id: i64,
    /// Currently playing or last paused episode number.
    pub current_ep: u32,
    /// Exact playback position in seconds within `current_ep`.
    pub position_secs: f64,
    /// Known duration in seconds of `current_ep`.
    pub duration_secs: f64,
    /// Highest episode number ever reached (watermark for rewatch detection).
    pub max_watched_ep: u32,
    /// Latest known episode count when last seen (watermark for update badge).
    pub known_episode_count: u32,
    /// Last update timestamp in milliseconds.
    pub updated_at_ms: i64,
}

impl WatchProgress {
    /// Returns true if the drama has newer episodes beyond `max_watched_ep` or `known_episode_count`.
    #[must_use]
    pub const fn has_update(&self, latest_episode_count: u32) -> bool {
        latest_episode_count > self.known_episode_count
            && latest_episode_count > self.max_watched_ep
    }
}

/// Per-episode watch state displayed in the player episode selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EpisodeWatchStatus {
    /// Currently selected episode at or ahead of the user's frontier.
    Current,
    /// Currently selected episode that is older than `max_watched_ep`.
    RewatchingOld,
    /// Episode already watched (`ep_num <= max_watched_ep`, not currently active).
    Watched,
    /// Episode not yet watched (`ep_num > max_watched_ep`).
    Unwatched,
}

/// Locally followed drama entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowedDrama {
    /// Drama ID.
    pub drama_id: i64,
    /// Cached drama title.
    pub title: String,
    /// Cached cover URL.
    pub cover_url: String,
    /// Timestamp when followed.
    pub followed_at_ms: i64,
    /// Known episode count at last visit.
    pub known_episode_count: u32,
}

/// Persisted desktop window bounds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowBounds {
    /// Window X coordinate.
    pub x: f32,
    /// Window Y coordinate.
    pub y: f32,
    /// Window width.
    pub width: f32,
    /// Window height.
    pub height: f32,
}

/// Persisted UI preferences and navigation state memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppPreferences {
    /// Theme mode.
    pub theme: ThemeMode,
    /// Last active top-level section.
    pub last_section: NavSection,
    /// Last selected Discover category index (`0` = ShortDrama, `1` = ComicDrama).
    pub discover_category_index: u8,
    /// Last selected Discover sort index (`0` = Latest, `1` = HotWindow).
    pub discover_sort_index: u8,
    /// Last selected Rank tab index (`0` = Hot, `1` = Potential, `2` = Recommend).
    pub rank_kind_index: u8,
    /// Scroll offsets keyed by route key (for scroll restoration).
    pub scroll_offsets: Vec<(String, f32)>,
    /// Desktop window bounds.
    pub window_bounds: Option<WindowBounds>,
    /// Default playback speed (`0.5..=3.0`).
    pub playback_rate: f32,
    /// Default volume (`0.0..=1.0`).
    pub volume: f32,
    /// Whether muted.
    pub muted: bool,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            last_section: NavSection::Discover,
            discover_category_index: 0,
            discover_sort_index: 0,
            rank_kind_index: 0,
            scroll_offsets: Vec::new(),
            window_bounds: None,
            playback_rate: 1.0,
            volume: 1.0,
            muted: false,
        }
    }
}

/// Full local library snapshot exposed to the presentation layer.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LibrarySnapshot {
    /// Followed dramas.
    pub followed: Vec<FollowedDrama>,
    /// Active dislike rules.
    pub dislikes: DislikeRules,
    /// Dual-track progress records.
    pub progress: Vec<WatchProgress>,
    /// Persisted preferences.
    pub preferences: AppPreferences,
}

/// Input payload for updating dual-track watch progress.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecordProgressInput {
    /// Drama ID.
    pub drama_id: i64,
    /// Current episode number.
    pub ep_num: u32,
    /// Exact playback position in seconds.
    pub position_secs: f64,
    /// Episode duration in seconds.
    pub duration_secs: f64,
    /// Latest known total released episodes for this drama.
    pub latest_episode_count: u32,
}
