//! Shared top-level navigation route, reactive app state, and responsive grid helpers.

use std::collections::HashMap;

use hg_client_entities::store::LibraryStore;
use hg_client_features::hover_preview::HoverPreviewController;
use hg_contracts_catalog::{CategoryKind, DiscoverSort, DramaCard, RankKind};
use hg_contracts_library::{AppPreferences, NavSection, ThemeMode};
use hg_gateway_port::GatewayHandle;
use nsh_core::prelude::*;

/// Top-level application route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppRoute {
    /// One of the four primary sections (`Discover`, `Rank`, `Search`, `Settings`).
    Section(NavSection),
    /// Full-bleed video playback screen with detail, episode, and comment side/bottom panel.
    Player {
        /// Active drama identifier.
        drama_id: i64,
        /// Initial 1-based episode number.
        ep_num: u32,
        /// Drama title displayed before detail finishes loading.
        title: String,
        /// Whether the drama prefers vertical portrait layout framing.
        is_vertical: bool,
    },
}

/// Shared reactive state passed to all top-level pages and the navigation shell.
#[derive(Clone)]
pub struct AppState {
    /// Gateway port handle for catalog, media, and library operations.
    pub gateway: GatewayHandle,
    /// Reactive local library store (follows, dislikes, progress, preferences).
    pub library: LibraryStore,
    /// Single-instance desktop hover-preview controller.
    pub hover_preview: HoverPreviewController,
    /// Active application route.
    pub route: Signal<AppRoute>,
    /// Last active top-level section restored when leaving `Player`.
    pub previous_section: Signal<NavSection>,
    /// Selected Discover primary category (`短剧` or `漫剧`).
    pub discover_category: Signal<CategoryKind>,
    /// Selected Discover secondary sort (`最近更新` or `正在热播`).
    pub discover_sort: Signal<DiscoverSort>,
    /// Selected Rank board tab (`热播榜` / `潜力榜` / `推荐榜`).
    pub rank_kind: Signal<RankKind>,
    /// Persisted scroll offsets keyed by logical view key (e.g. `"discover:ai-duanju:new"`).
    pub scroll_offsets: Signal<HashMap<String, f32>>,
    /// Pending exact Chinese tag to search when jumping into `Search`.
    pub active_search_tag: Signal<Option<String>>,
}

impl AppState {
    /// Creates a new reactive application state bound to `gateway`.
    #[must_use]
    pub fn new(gateway: GatewayHandle) -> Self {
        let library = LibraryStore::new(gateway.clone());
        let hover_preview = HoverPreviewController::new(gateway.clone());
        Self {
            gateway,
            library,
            hover_preview,
            route: signal(AppRoute::Section(NavSection::Discover)),
            previous_section: signal(NavSection::Discover),
            discover_category: signal(CategoryKind::ShortDrama),
            discover_sort: signal(DiscoverSort::Latest),
            rank_kind: signal(RankKind::Hot),
            scroll_offsets: signal(HashMap::new()),
            active_search_tag: signal(None),
        }
    }

    /// Hydrates initial preferences from the loaded library snapshot.
    pub fn hydrate_from_preferences(&self, prefs: &AppPreferences) {
        self.previous_section.set(prefs.last_section);
        self.route.set(AppRoute::Section(prefs.last_section));
        self.discover_category
            .set(category_from_index(prefs.discover_category_index));
        self.discover_sort
            .set(sort_from_index(prefs.discover_sort_index));
        self.rank_kind.set(rank_from_index(prefs.rank_kind_index));
        let offsets: HashMap<String, f32> = prefs.scroll_offsets.iter().cloned().collect();
        self.scroll_offsets.set(offsets);
    }

    /// Navigates to the Player screen, remembering the current section for scroll-preserving return.
    pub fn open_player(&self, drama_id: i64, ep_num: u32, title: String, is_vertical: bool) {
        self.hover_preview.on_scroll_start();
        if let AppRoute::Section(sec) = self.route.get() {
            self.previous_section.set(sec);
        }
        self.route.set(AppRoute::Player {
            drama_id,
            ep_num: ep_num.max(1),
            title,
            is_vertical,
        });
    }

    /// Opens the Player screen for `card`, resuming at the saved episode if watch progress exists.
    pub fn open_player_from_card(&self, card: &DramaCard) {
        let resume_ep = self
            .library
            .progress_for(card.id)
            .map_or(1, |p| p.current_ep.max(1));
        self.open_player(card.id, resume_ep, card.title.clone(), true);
    }

    /// Pops `Player` back to `previous_section` (preserving scroll offset) or returns to `Discover`.
    pub fn go_back(&self) -> bool {
        match self.route.get() {
            AppRoute::Player { .. } => {
                let target = self.previous_section.get();
                self.hover_preview.on_scroll_end();
                self.route.set(AppRoute::Section(target));
                true
            }
            AppRoute::Section(NavSection::Discover) => false,
            AppRoute::Section(NavSection::Rank | NavSection::Search | NavSection::Settings) => {
                self.switch_section(NavSection::Discover);
                true
            }
        }
    }

    /// Switches to a top-level section and persists the preference.
    pub fn switch_section(&self, section: NavSection) {
        self.hover_preview.on_scroll_start();
        self.hover_preview.on_scroll_end();
        self.previous_section.set(section);
        self.route.set(AppRoute::Section(section));
        self.persist_preferences(|prefs| {
            prefs.last_section = section;
        });
    }

    /// Jumps directly to `Search` filtered by an exact Chinese tag name.
    pub fn open_tag_search(&self, tag: String) {
        self.active_search_tag.set(Some(tag));
        self.switch_section(NavSection::Search);
    }

    /// Updates the Discover primary category and persists the choice.
    pub fn set_discover_category(&self, category: CategoryKind) {
        if self.discover_category.get() == category {
            return;
        }
        self.discover_category.set(category);
        self.persist_preferences(|prefs| {
            prefs.discover_category_index = category_to_index(category);
        });
    }

    /// Updates the Discover secondary sort and persists the choice.
    pub fn set_discover_sort(&self, sort: DiscoverSort) {
        if self.discover_sort.get() == sort {
            return;
        }
        self.discover_sort.set(sort);
        self.persist_preferences(|prefs| {
            prefs.discover_sort_index = sort_to_index(sort);
        });
    }

    /// Updates the active Rank board and persists the choice.
    pub fn set_rank_kind(&self, kind: RankKind) {
        if self.rank_kind.get() == kind {
            return;
        }
        self.rank_kind.set(kind);
        self.persist_preferences(|prefs| {
            prefs.rank_kind_index = rank_to_index(kind);
        });
    }

    /// Saves the scroll offset for logical key `key`.
    pub fn set_scroll_offset(&self, key: &str, offset: f32) {
        let clamped = if offset.is_finite() && offset > 0.0 {
            offset
        } else {
            0.0
        };
        let owned_key = key.to_owned();
        self.scroll_offsets.update(|map| {
            map.insert(owned_key, clamped);
        });
    }

    /// Returns the last recorded scroll offset for `key`, defaulting to `0.0`.
    #[must_use]
    pub fn scroll_offset_for(&self, key: &str) -> f32 {
        self.scroll_offsets
            .with(|map| map.get(key).copied().unwrap_or(0.0))
    }

    /// Mutates a clone of current preferences and persists it through `LibraryStore`.
    pub fn persist_preferences(&self, mutate: impl FnOnce(&mut AppPreferences)) {
        let mut prefs = self.library.snapshot.with(|snap| snap.preferences.clone());
        mutate(&mut prefs);
        self.library.save_preferences(prefs);
    }
}

/// Computes responsive poster grid column count from viewport width in logical points.
#[must_use]
pub fn responsive_grid_columns(width_pt: f32) -> u32 {
    if width_pt < 600.0 {
        2
    } else if width_pt < 960.0 {
        3
    } else if width_pt < 1280.0 {
        4
    } else {
        5
    }
}

/// Maps `ThemeMode` to the numeric code accepted by `hg_client_shared::ui::tokens::apply_appearance`.
#[must_use]
pub const fn theme_mode_to_code(mode: ThemeMode) -> u8 {
    match mode {
        ThemeMode::System => 0,
        ThemeMode::Light => 1,
        ThemeMode::Dark => 2,
    }
}

/// Converts a persisted category index back into `CategoryKind`.
#[must_use]
pub const fn category_from_index(idx: u8) -> CategoryKind {
    match idx {
        1 => CategoryKind::ComicDrama,
        _ => CategoryKind::ShortDrama,
    }
}

/// Converts `CategoryKind` to a compact persisted index.
#[must_use]
pub const fn category_to_index(kind: CategoryKind) -> u8 {
    match kind {
        CategoryKind::ShortDrama => 0,
        CategoryKind::ComicDrama => 1,
    }
}

/// Converts a persisted sort index back into `DiscoverSort`.
#[must_use]
pub const fn sort_from_index(idx: u8) -> DiscoverSort {
    match idx {
        1 => DiscoverSort::HotWindow,
        _ => DiscoverSort::Latest,
    }
}

/// Converts `DiscoverSort` to a compact persisted index.
#[must_use]
pub const fn sort_to_index(sort: DiscoverSort) -> u8 {
    match sort {
        DiscoverSort::Latest => 0,
        DiscoverSort::HotWindow => 1,
    }
}

/// Converts a persisted rank index back into `RankKind`.
#[must_use]
pub const fn rank_from_index(idx: u8) -> RankKind {
    match idx {
        1 => RankKind::Potential,
        2 => RankKind::Recommend,
        _ => RankKind::Hot,
    }
}

/// Converts `RankKind` to a compact persisted index.
#[must_use]
pub const fn rank_to_index(kind: RankKind) -> u8 {
    match kind {
        RankKind::Hot => 0,
        RankKind::Potential => 1,
        RankKind::Recommend => 2,
    }
}

/// Formats a byte count into a human-readable Chinese/SI size string (`B`, `KB`, `MB`, `GB`).
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    #[expect(
        clippy::cast_precision_loss,
        reason = "display formatting of byte counts tolerates f64 mantissa rounding"
    )]
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.1} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}
