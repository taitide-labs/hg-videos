//! Stateful in-memory `FakeGateway` implementing `hg_gateway_port::Gateway`.

use std::sync::atomic::{AtomicI64, Ordering};

use hg_contracts_catalog::{
    CatalogFeedPage, CommentRepliesPage, CommentRepliesQuery, CommentsPage, CommentsQuery,
    DiscoverQuery, DiscoverSort, DramaCard, DramaDetail, HotSearchWord, HotTag, PreviewBatchQuery,
    PreviewStreamItem, RankEntry, RankQuery, RankResponse, SearchQuery, SearchSuggest,
    TagSearchQuery,
};
use hg_contracts_core::{ContractError, PageInfo, PageRequest, ProblemDetails};
use hg_contracts_library::{
    AppPreferences, DislikeTagFilter, FollowedDrama, LibrarySnapshot, RecordProgressInput,
    WatchProgress,
};
use hg_contracts_media::{CacheStats, CoverVariant, PlaybackTarget, ResolvedPlayback, VideoCodec};
use hg_gateway_port::{Gateway, GatewayFuture};
use hg_library_domain::{
    add_drama_dislike, add_tag_filter, apply_toggle_follow, clamp_preferences,
    remove_drama_dislike, remove_tag_filter, upsert_watch_progress,
};
use parking_lot::RwLock;

use crate::catalog_data::{FakeCatalog, build_comment_replies, build_episode_comments};
use crate::faults::FaultController;
use crate::filtering::{matches_dislikes, paginate_and_filter};
use crate::seeds::{FakeSeed, build_seed_state};

const STREAM_EXPIRES_AT_MS: i64 = 1_800_000_000_000;
const MAX_PREVIEW_BATCH: usize = 20;

/// Stateful in-memory gateway fake with seed presets and fault injection.
#[derive(Debug)]
pub struct FakeGateway {
    seed: FakeSeed,
    catalog: FakeCatalog,
    library: RwLock<LibrarySnapshot>,
    cache_stats: RwLock<CacheStats>,
    faults: FaultController,
    clock_ms: AtomicI64,
}

impl FakeGateway {
    /// Creates a new `FakeGateway` initialized from `seed`.
    #[must_use]
    pub fn new(seed: FakeSeed) -> Self {
        let state = build_seed_state(seed);
        Self {
            seed,
            catalog: state.catalog,
            library: RwLock::new(state.library),
            cache_stats: RwLock::new(state.cache_stats),
            faults: FaultController::new(state.network_error_mode),
            clock_ms: AtomicI64::new(1_700_000_100_000),
        }
    }

    /// Builder-style helper to configure artificial async latency in milliseconds.
    #[must_use]
    pub fn with_delay_ms(self, delay_ms: u64) -> Self {
        self.faults.set_delay_ms(delay_ms);
        self
    }

    /// Sets artificial async latency in milliseconds.
    pub fn set_delay_ms(&self, delay_ms: u64) {
        self.faults.set_delay_ms(delay_ms);
    }

    /// Injects `count` transient retryable network errors on upcoming async calls.
    pub fn fail_next(&self, count: usize) {
        self.faults.fail_next(count, "fake_gateway");
    }

    /// Injects `count` copies of a specific `ContractError` on upcoming async calls.
    pub fn fail_next_with(&self, count: usize, error: &ContractError) {
        self.faults.fail_next_with(count, error);
    }

    /// Enables or disables persistent network error mode.
    pub fn set_network_error(&self, enabled: bool) {
        self.faults.set_network_error_mode(enabled);
    }

    /// Clears all transient and persistent fault injections.
    pub fn clear_faults(&self) {
        self.faults.clear_faults();
    }

    /// Returns the seed used to initialize this fake gateway.
    #[must_use]
    pub const fn seed(&self) -> FakeSeed {
        self.seed
    }

    /// Advances and returns the deterministic logical clock in milliseconds.
    pub fn next_clock_ms(&self) -> i64 {
        self.clock_ms.fetch_add(1_000, Ordering::SeqCst)
    }

    fn discover_cards(&self, query: &DiscoverQuery) -> Vec<DramaCard> {
        let mut cards: Vec<DramaCard> = self
            .catalog
            .dramas
            .iter()
            .filter(|entry| entry.category == query.category)
            .map(|entry| entry.card.clone())
            .collect();
        match query.sort {
            DiscoverSort::Latest => {
                cards.sort_by(|a, b| {
                    b.last_ep_at
                        .cmp(&a.last_ep_at)
                        .then_with(|| a.id.cmp(&b.id))
                });
            }
            DiscoverSort::HotWindow => {
                cards.sort_by(|a, b| {
                    b.play_count
                        .cmp(&a.play_count)
                        .then_with(|| a.id.cmp(&b.id))
                });
            }
        }
        cards
    }

    fn find_detail(&self, drama_id: i64) -> Result<DramaDetail, ContractError> {
        self.catalog
            .dramas
            .iter()
            .find(|entry| entry.card.id == drama_id)
            .map(|entry| entry.detail.clone())
            .ok_or_else(|| {
                ContractError::problem(ProblemDetails::not_found(
                    format!("/api/videos/{drama_id}"),
                    format!("未找到剧集 {drama_id}"),
                ))
            })
    }

    fn run_list_discover(&self, query: &DiscoverQuery) -> Result<CatalogFeedPage, ContractError> {
        self.faults.check_fault("list_discover", true)?;
        let cards = self.discover_cards(query);
        let rules = self.library.read().dislikes.clone();
        Ok(paginate_and_filter(
            &cards,
            &rules,
            query.page,
            query.target_visible_count,
            query.max_refill_pages,
        ))
    }

    fn run_list_rank(&self, query: RankQuery) -> Result<RankResponse, ContractError> {
        self.faults.check_fault("list_rank", true)?;
        let rules = self.library.read().dislikes.clone();
        let board = self
            .catalog
            .ranks
            .get(&query.kind)
            .map(Vec::as_slice)
            .unwrap_or(&[]);

        let mut items: Vec<RankEntry> = Vec::new();
        let mut filtered_out_count = 0_usize;
        for entry in board {
            if matches_dislikes(&entry.card, &rules) {
                filtered_out_count = filtered_out_count.saturating_add(1);
            } else {
                items.push(entry.clone());
            }
        }

        Ok(RankResponse {
            kind: query.kind,
            items,
            filtered_out_count,
        })
    }

    fn run_list_comments(&self, query: &CommentsQuery) -> Result<CommentsPage, ContractError> {
        self.faults.check_fault("list_comments", true)?;
        let detail = self.find_detail(query.drama_id)?;
        if query.ep_num == 0 || query.ep_num > detail.episode_count {
            return Err(ContractError::problem(ProblemDetails::not_found(
                format!("/api/videos/{}/comments", query.drama_id),
                format!("第 {} 集不存在", query.ep_num),
            )));
        }
        let all_comments = build_episode_comments(detail.id, &detail.title, query.ep_num);
        let (items, page_info) = slice_page(&all_comments, query.page);
        Ok(CommentsPage {
            ep_num: query.ep_num,
            items,
            page_info,
        })
    }

    fn run_list_comment_replies(
        &self,
        query: &CommentRepliesQuery,
    ) -> Result<CommentRepliesPage, ContractError> {
        self.faults.check_fault("list_comment_replies", true)?;
        let _detail = self.find_detail(query.drama_id)?;
        let all_replies = build_comment_replies(query.drama_id, query.comment_id);
        let (items, page_info) = slice_page(&all_replies, query.page);
        Ok(CommentRepliesPage { items, page_info })
    }

    fn run_suggest_search(&self, keyword: &str) -> Result<SearchSuggest, ContractError> {
        self.faults.check_fault("suggest_search", true)?;
        let needle = keyword.trim().to_lowercase();
        if needle.is_empty() {
            return Ok(SearchSuggest::default());
        }
        let rules = self.library.read().dislikes.clone();

        let phrases = self
            .catalog
            .hot_searches
            .iter()
            .filter(|h| h.word.to_lowercase().contains(&needle))
            .map(|h| h.word.clone())
            .collect();

        let tags = self
            .catalog
            .hot_tags
            .iter()
            .filter(|t| t.name.to_lowercase().contains(&needle))
            .map(|t| t.name.clone())
            .collect();

        let matched_dramas: Vec<DramaCard> = self
            .catalog
            .dramas
            .iter()
            .filter(|entry| {
                !matches_dislikes(&entry.card, &rules) && card_matches_keyword(&entry.card, &needle)
            })
            .take(6)
            .map(|entry| entry.card.clone())
            .collect();

        let items = matched_dramas
            .iter()
            .map(|card| card.title.clone())
            .collect();

        Ok(SearchSuggest {
            phrases,
            tags,
            items,
            matched_dramas,
        })
    }

    fn run_search_dramas(&self, query: &SearchQuery) -> Result<CatalogFeedPage, ContractError> {
        self.faults.check_fault("search_dramas", true)?;
        let needle = query.keyword.trim().to_lowercase();
        let rules = self.library.read().dislikes.clone();
        let matched: Vec<DramaCard> = if needle.is_empty() {
            Vec::new()
        } else {
            self.catalog
                .dramas
                .iter()
                .filter(|entry| card_matches_keyword(&entry.card, &needle))
                .map(|entry| entry.card.clone())
                .collect()
        };
        Ok(paginate_and_filter(
            &matched,
            &rules,
            query.page,
            query.target_visible_count,
            query.max_refill_pages,
        ))
    }

    fn run_search_by_tag(&self, query: &TagSearchQuery) -> Result<CatalogFeedPage, ContractError> {
        self.faults.check_fault("search_by_tag", true)?;
        let target_tag = query.tag.trim();
        let rules = self.library.read().dislikes.clone();
        let matched: Vec<DramaCard> = if target_tag.is_empty() {
            Vec::new()
        } else {
            self.catalog
                .dramas
                .iter()
                .filter(|entry| entry.card.tags.iter().any(|t| t == target_tag))
                .map(|entry| entry.card.clone())
                .collect()
        };
        Ok(paginate_and_filter(
            &matched,
            &rules,
            query.page,
            query.target_visible_count,
            query.max_refill_pages,
        ))
    }

    fn run_resolve_previews(
        &self,
        query: &PreviewBatchQuery,
    ) -> Result<Vec<PreviewStreamItem>, ContractError> {
        self.faults.check_fault("resolve_previews", true)?;
        if query.drama_ids.len() > MAX_PREVIEW_BATCH {
            return Err(ContractError::InvalidInput(format!(
                "单次悬停预览最多支持 {MAX_PREVIEW_BATCH} 部剧集"
            )));
        }
        let items = query
            .drama_ids
            .iter()
            .filter(|id| self.catalog.dramas.iter().any(|d| d.card.id == **id))
            .map(|id| PreviewStreamItem {
                drama_id: *id,
                proxy_url: format!("http://127.0.0.1:19876/preview/{id}.m3u8"),
                expires_at_ms: STREAM_EXPIRES_AT_MS,
            })
            .collect();
        Ok(items)
    }

    fn run_resolve_playback(
        &self,
        target: PlaybackTarget,
    ) -> Result<ResolvedPlayback, ContractError> {
        self.faults.check_fault("resolve_playback", true)?;
        let (drama_id, requested_ep) = match target {
            PlaybackTarget::Video { drama_id } => {
                let saved_ep = self
                    .library
                    .read()
                    .progress
                    .iter()
                    .find(|p| p.drama_id == drama_id)
                    .map_or(1, |p| p.current_ep.max(1));
                (drama_id, saved_ep)
            }
            PlaybackTarget::Episode { drama_id, ep_num } => (drama_id, ep_num),
        };

        let detail = self.find_detail(drama_id)?;
        if requested_ep == 0 || requested_ep > detail.episode_count {
            return Err(ContractError::problem(ProblemDetails::not_found(
                format!("/api/videos/{drama_id}/playback/{requested_ep}"),
                format!("第 {requested_ep} 集暂不可播"),
            )));
        }

        let codec = if drama_id % 2 == 0 {
            VideoCodec::HevcFmp4
        } else {
            VideoCodec::H264Ts
        };

        Ok(ResolvedPlayback {
            drama_id,
            ep_num: requested_ep,
            proxy_url: format!("http://127.0.0.1:19876/play/{drama_id}/{requested_ep}.m3u8"),
            poster_url: self.resolve_cover_url(detail.raw_cover_url, CoverVariant::Full),
            codec,
            expires_at_ms: STREAM_EXPIRES_AT_MS,
        })
    }
}

impl Gateway for FakeGateway {
    fn list_discover(&self, query: DiscoverQuery) -> GatewayFuture<CatalogFeedPage> {
        let res = self.run_list_discover(&query);
        self.faults.finish(res)
    }

    fn list_rank(&self, query: RankQuery) -> GatewayFuture<RankResponse> {
        let res = self.run_list_rank(query);
        self.faults.finish(res)
    }

    fn get_drama_detail(&self, drama_id: i64) -> GatewayFuture<DramaDetail> {
        let res = self
            .faults
            .check_fault("get_drama_detail", true)
            .and_then(|()| self.find_detail(drama_id));
        self.faults.finish(res)
    }

    fn list_comments(&self, query: CommentsQuery) -> GatewayFuture<CommentsPage> {
        let res = self.run_list_comments(&query);
        self.faults.finish(res)
    }

    fn list_comment_replies(
        &self,
        query: CommentRepliesQuery,
    ) -> GatewayFuture<CommentRepliesPage> {
        let res = self.run_list_comment_replies(&query);
        self.faults.finish(res)
    }

    fn get_hot_searches(&self) -> GatewayFuture<Vec<HotSearchWord>> {
        let res = self
            .faults
            .check_fault("get_hot_searches", true)
            .map(|()| self.catalog.hot_searches.clone());
        self.faults.finish(res)
    }

    fn get_hot_tags(&self) -> GatewayFuture<Vec<HotTag>> {
        let res = self
            .faults
            .check_fault("get_hot_tags", true)
            .map(|()| self.catalog.hot_tags.clone());
        self.faults.finish(res)
    }

    fn suggest_search(&self, keyword: String) -> GatewayFuture<SearchSuggest> {
        let res = self.run_suggest_search(&keyword);
        self.faults.finish(res)
    }

    fn search_dramas(&self, query: SearchQuery) -> GatewayFuture<CatalogFeedPage> {
        let res = self.run_search_dramas(&query);
        self.faults.finish(res)
    }

    fn search_by_tag(&self, query: TagSearchQuery) -> GatewayFuture<CatalogFeedPage> {
        let res = self.run_search_by_tag(&query);
        self.faults.finish(res)
    }

    fn resolve_previews(&self, query: PreviewBatchQuery) -> GatewayFuture<Vec<PreviewStreamItem>> {
        let res = self.run_resolve_previews(&query);
        self.faults.finish(res)
    }

    fn resolve_playback(&self, target: PlaybackTarget) -> GatewayFuture<ResolvedPlayback> {
        let res = self.run_resolve_playback(target);
        self.faults.finish(res)
    }

    fn resolve_cover_url(&self, raw_url: String, variant: CoverVariant) -> String {
        let variant_slug = match variant {
            CoverVariant::Full => "full",
            CoverVariant::Thumb => "thumb",
        };
        format!("http://127.0.0.1:19876/cover/{variant_slug}?src={raw_url}")
    }

    fn get_cache_stats(&self) -> GatewayFuture<CacheStats> {
        let res = self
            .faults
            .check_fault("get_cache_stats", false)
            .map(|()| *self.cache_stats.read());
        self.faults.finish(res)
    }

    fn clear_cache(&self) -> GatewayFuture<CacheStats> {
        let res = self.faults.check_fault("clear_cache", false).map(|()| {
            let mut guard = self.cache_stats.write();
            guard.metadata_bytes = 0;
            guard.cover_full_bytes = 0;
            guard.cover_thumb_bytes = 0;
            guard.metadata_entries = 0;
            guard.cover_entries = 0;
            *guard
        });
        self.faults.finish(res)
    }

    fn get_library_snapshot(&self) -> GatewayFuture<LibrarySnapshot> {
        let res = self
            .faults
            .check_fault("get_library_snapshot", false)
            .map(|()| self.library.read().clone());
        self.faults.finish(res)
    }

    fn toggle_follow(&self, mut drama: FollowedDrama) -> GatewayFuture<bool> {
        let res = self.faults.check_fault("toggle_follow", false).map(|()| {
            if drama.followed_at_ms <= 0 {
                drama.followed_at_ms = self.next_clock_ms();
            }
            let mut guard = self.library.write();
            let (updated, is_followed) = apply_toggle_follow(&guard.followed, drama);
            guard.followed = updated;
            is_followed
        });
        self.faults.finish(res)
    }

    fn add_dislike_drama(&self, drama_id: i64) -> GatewayFuture<LibrarySnapshot> {
        let res = self
            .faults
            .check_fault("add_dislike_drama", false)
            .map(|()| {
                let mut guard = self.library.write();
                guard.dislikes = add_drama_dislike(&guard.dislikes, drama_id);
                guard.clone()
            });
        self.faults.finish(res)
    }

    fn remove_dislike_drama(&self, drama_id: i64) -> GatewayFuture<LibrarySnapshot> {
        let res = self
            .faults
            .check_fault("remove_dislike_drama", false)
            .map(|()| {
                let mut guard = self.library.write();
                guard.dislikes = remove_drama_dislike(&guard.dislikes, drama_id);
                guard.clone()
            });
        self.faults.finish(res)
    }

    fn add_dislike_tag_filter(&self, tags: Vec<String>) -> GatewayFuture<DislikeTagFilter> {
        let res = self
            .faults
            .check_fault("add_dislike_tag_filter", false)
            .and_then(|()| {
                let mut guard = self.library.write();
                let (updated, filter) = add_tag_filter(&guard.dislikes, tags)?;
                guard.dislikes = updated;
                Ok(filter)
            });
        self.faults.finish(res)
    }

    fn remove_dislike_tag_filter(&self, filter_id: String) -> GatewayFuture<LibrarySnapshot> {
        let res = self
            .faults
            .check_fault("remove_dislike_tag_filter", false)
            .map(|()| {
                let mut guard = self.library.write();
                guard.dislikes = remove_tag_filter(&guard.dislikes, &filter_id);
                guard.clone()
            });
        self.faults.finish(res)
    }

    fn record_watch_progress(&self, input: RecordProgressInput) -> GatewayFuture<WatchProgress> {
        let res = self
            .faults
            .check_fault("record_watch_progress", false)
            .map(|()| {
                let now_ms = self.next_clock_ms();
                let mut guard = self.library.write();
                let (updated, record) = upsert_watch_progress(&guard.progress, &input, now_ms);
                guard.progress = updated;
                record
            });
        self.faults.finish(res)
    }

    fn save_preferences(&self, preferences: AppPreferences) -> GatewayFuture<AppPreferences> {
        let res = self
            .faults
            .check_fault("save_preferences", false)
            .map(|()| {
                let clamped = clamp_preferences(preferences);
                let mut guard = self.library.write();
                guard.preferences = clamped.clone();
                clamped
            });
        self.faults.finish(res)
    }
}

fn card_matches_keyword(card: &DramaCard, needle_lower: &str) -> bool {
    card.title.to_lowercase().contains(needle_lower)
        || card.description.to_lowercase().contains(needle_lower)
        || card.author_name.to_lowercase().contains(needle_lower)
        || card
            .tags
            .iter()
            .any(|tag| tag.to_lowercase().contains(needle_lower))
}

fn slice_page<T: Clone>(items: &[T], page: PageRequest) -> (Vec<T>, PageInfo) {
    let size_usize = usize::try_from(page.size.max(1)).unwrap_or(24);
    let total = u64::try_from(items.len()).unwrap_or(u64::MAX);
    let pages = if items.is_empty() {
        0
    } else {
        u32::try_from(items.len().div_ceil(size_usize)).unwrap_or(u32::MAX)
    };
    let current = page.page.max(1);
    let start = usize::try_from(current.saturating_sub(1))
        .unwrap_or(0)
        .saturating_mul(size_usize);
    let end = start.saturating_add(size_usize).min(items.len());
    let sliced = items.get(start..end).unwrap_or(&[]).to_vec();
    (
        sliced,
        PageInfo {
            page: current,
            pages,
            size: page.size.max(1),
            total,
        },
    )
}
