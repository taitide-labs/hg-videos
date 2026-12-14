//! Preset scenarios (`FakeSeed`) for deterministic testing and dev-fake execution.

use hg_contracts_library::{
    AppPreferences, DislikeRules, FollowedDrama, LibrarySnapshot, RecordProgressInput,
};
use hg_contracts_media::CacheStats;
use hg_library_domain::{add_tag_filter, apply_watch_progress};

use crate::catalog_data::{
    FakeCatalog, build_empty_catalog, build_rich_catalog, build_sparse_catalog,
};

/// Scenario presets for initializing `FakeGateway`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FakeSeed {
    /// Full 36-drama catalog with pre-seeded follows, progress badges, and cache stats.
    #[default]
    RichDefault,
    /// Completely empty catalog, library, and cache stats.
    Empty,
    /// Minimal 3-drama catalog for sparse-state and exhaustion testing.
    Sparse,
    /// Catalog wired with persistent network error fault injection.
    NetworkError,
    /// Full catalog with pre-seeded `"霸总"` tag filter triggering multi-page refill.
    HeavyFilterRefill,
}

pub(crate) struct SeedState {
    pub catalog: FakeCatalog,
    pub library: LibrarySnapshot,
    pub cache_stats: CacheStats,
    pub network_error_mode: bool,
}

pub(crate) fn build_seed_state(seed: FakeSeed) -> SeedState {
    match seed {
        FakeSeed::RichDefault => SeedState {
            catalog: build_rich_catalog(),
            library: rich_default_library(),
            cache_stats: seeded_cache_stats(),
            network_error_mode: false,
        },
        FakeSeed::Empty => SeedState {
            catalog: build_empty_catalog(),
            library: LibrarySnapshot::default(),
            cache_stats: CacheStats {
                max_quota_bytes: 512 * 1024 * 1024,
                ..CacheStats::default()
            },
            network_error_mode: false,
        },
        FakeSeed::Sparse => SeedState {
            catalog: build_sparse_catalog(),
            library: LibrarySnapshot::default(),
            cache_stats: CacheStats {
                metadata_bytes: 18_432,
                cover_full_bytes: 256_000,
                cover_thumb_bytes: 48_000,
                metadata_entries: 3,
                cover_entries: 3,
                max_quota_bytes: 512 * 1024 * 1024,
            },
            network_error_mode: false,
        },
        FakeSeed::NetworkError => SeedState {
            catalog: build_rich_catalog(),
            library: rich_default_library(),
            cache_stats: seeded_cache_stats(),
            network_error_mode: true,
        },
        FakeSeed::HeavyFilterRefill => SeedState {
            catalog: build_rich_catalog(),
            library: heavy_filter_library(),
            cache_stats: seeded_cache_stats(),
            network_error_mode: false,
        },
    }
}

fn seeded_cache_stats() -> CacheStats {
    CacheStats {
        metadata_bytes: 1_240_000,
        cover_full_bytes: 14_800_000,
        cover_thumb_bytes: 3_450_000,
        metadata_entries: 36,
        cover_entries: 36,
        max_quota_bytes: 512 * 1024 * 1024,
    }
}

fn rich_default_library() -> LibrarySnapshot {
    let followed = vec![
        FollowedDrama {
            drama_id: 101,
            title: "错位千金的十二夜".to_owned(),
            cover_url: "http://127.0.0.1:19876/cover/thumb?id=101".to_owned(),
            followed_at_ms: 1_700_000_000_000,
            known_episode_count: 15,
        },
        FollowedDrama {
            drama_id: 121,
            title: "万界炼器师".to_owned(),
            cover_url: "http://127.0.0.1:19876/cover/thumb?id=121".to_owned(),
            followed_at_ms: 1_700_000_010_000,
            known_episode_count: 30,
        },
    ];

    let p1 = apply_watch_progress(
        None,
        &RecordProgressInput {
            drama_id: 101,
            ep_num: 5,
            position_secs: 65.0,
            duration_secs: 180.0,
            latest_episode_count: 15,
        },
        1_700_000_020_000,
    );
    let p2_frontier = apply_watch_progress(
        None,
        &RecordProgressInput {
            drama_id: 121,
            ep_num: 12,
            position_secs: 100.0,
            duration_secs: 200.0,
            latest_episode_count: 30,
        },
        1_700_000_030_000,
    );
    let p2_rewatch = apply_watch_progress(
        Some(&p2_frontier),
        &RecordProgressInput {
            drama_id: 121,
            ep_num: 4,
            position_secs: 42.0,
            duration_secs: 200.0,
            latest_episode_count: 30,
        },
        1_700_000_040_000,
    );

    LibrarySnapshot {
        followed,
        dislikes: DislikeRules::default(),
        progress: vec![p1, p2_rewatch],
        preferences: AppPreferences::default(),
    }
}

fn heavy_filter_library() -> LibrarySnapshot {
    let dislikes = match add_tag_filter(&DislikeRules::default(), vec!["霸总".to_owned()]) {
        Ok((rules, _)) => rules,
        Err(_) => DislikeRules::default(),
    };
    LibrarySnapshot {
        followed: Vec::new(),
        dislikes,
        progress: Vec::new(),
        preferences: AppPreferences::default(),
    }
}
