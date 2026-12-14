//! Client-side Gateway Port trait and shared handle.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use hg_contracts_catalog::{
    CatalogFeedPage, CommentRepliesPage, CommentRepliesQuery, CommentsPage, CommentsQuery,
    DiscoverQuery, DramaDetail, HotSearchWord, HotTag, PreviewBatchQuery, PreviewStreamItem,
    RankQuery, RankResponse, SearchQuery, SearchSuggest, TagSearchQuery,
};
use hg_contracts_core::ContractError;
use hg_contracts_library::{
    AppPreferences, DislikeTagFilter, FollowedDrama, LibrarySnapshot, RecordProgressInput,
    WatchProgress,
};
use hg_contracts_media::{CacheStats, CoverVariant, PlaybackTarget, ResolvedPlayback};

/// Boxed future returned across the gateway boundary.
pub type GatewayFuture<T> =
    Pin<Box<dyn Future<Output = Result<T, ContractError>> + Send + 'static>>;

/// Unified read/write gateway contract consumed by `client/entities` and `client/features`.
pub trait Gateway: Send + Sync + 'static {
    /// Fetches a Discover feed page with bounded local filtering and refill.
    fn list_discover(&self, query: DiscoverQuery) -> GatewayFuture<CatalogFeedPage>;

    /// Fetches a filtered ranking board.
    fn list_rank(&self, query: RankQuery) -> GatewayFuture<RankResponse>;

    /// Fetches full drama detail including rating count and episodes.
    fn get_drama_detail(&self, drama_id: i64) -> GatewayFuture<DramaDetail>;

    /// Fetches episode-isolated read-only comments.
    fn list_comments(&self, query: CommentsQuery) -> GatewayFuture<CommentsPage>;

    /// Fetches nested replies for a comment.
    fn list_comment_replies(&self, query: CommentRepliesQuery)
    -> GatewayFuture<CommentRepliesPage>;

    /// Fetches hot search keywords.
    fn get_hot_searches(&self) -> GatewayFuture<Vec<HotSearchWord>>;

    /// Fetches hot Chinese tags.
    fn get_hot_tags(&self) -> GatewayFuture<Vec<HotTag>>;

    /// Fetches autocomplete suggestions for a partial search query.
    fn suggest_search(&self, keyword: String) -> GatewayFuture<SearchSuggest>;

    /// Searches dramas by keyword with bounded filter-refill.
    fn search_dramas(&self, query: SearchQuery) -> GatewayFuture<CatalogFeedPage>;

    /// Searches dramas by exact Chinese tag name with bounded filter-refill.
    fn search_by_tag(&self, query: TagSearchQuery) -> GatewayFuture<CatalogFeedPage>;

    /// Resolves a batch of hover-preview muted HLS streams (max 20 IDs).
    fn resolve_previews(&self, query: PreviewBatchQuery) -> GatewayFuture<Vec<PreviewStreamItem>>;

    /// Resolves a playable local loopback stream for a drama or episode.
    fn resolve_playback(&self, target: PlaybackTarget) -> GatewayFuture<ResolvedPlayback>;

    /// Resolves a decrypted cover URL for the given variant.
    fn resolve_cover_url(&self, raw_url: String, variant: CoverVariant) -> String;

    /// Returns metadata and decrypted cover cache usage stats.
    fn get_cache_stats(&self) -> GatewayFuture<CacheStats>;

    /// Clears metadata and decrypted cover caches.
    fn clear_cache(&self) -> GatewayFuture<CacheStats>;

    /// Loads the current local library snapshot.
    fn get_library_snapshot(&self) -> GatewayFuture<LibrarySnapshot>;

    /// Toggles follow state for a drama, returning the updated follow status (`true` = followed).
    fn toggle_follow(&self, drama: FollowedDrama) -> GatewayFuture<bool>;

    /// Adds a drama ID to local dislikes.
    fn add_dislike_drama(&self, drama_id: i64) -> GatewayFuture<LibrarySnapshot>;

    /// Removes a drama ID from local dislikes.
    fn remove_dislike_drama(&self, drama_id: i64) -> GatewayFuture<LibrarySnapshot>;

    /// Adds a single-tag or multi-tag combination inclusion filter.
    fn add_dislike_tag_filter(&self, tags: Vec<String>) -> GatewayFuture<DislikeTagFilter>;

    /// Removes a tag combination filter by ID.
    fn remove_dislike_tag_filter(&self, filter_id: String) -> GatewayFuture<LibrarySnapshot>;

    /// Records dual-track watch progress for a drama.
    fn record_watch_progress(&self, input: RecordProgressInput) -> GatewayFuture<WatchProgress>;

    /// Persists user preferences (theme, navigation state, scroll offsets, window bounds).
    fn save_preferences(&self, preferences: AppPreferences) -> GatewayFuture<AppPreferences>;
}

/// Shared, cheaply cloneable gateway handle injected into NSH UI context.
#[derive(Clone)]
pub struct GatewayHandle {
    inner: Arc<dyn Gateway>,
}

impl GatewayHandle {
    /// Wraps a concrete `Gateway` implementation.
    #[must_use]
    pub fn new(gateway: Arc<dyn Gateway>) -> Self {
        Self { inner: gateway }
    }

    /// Borrows the underlying `Gateway` trait object.
    #[must_use]
    pub fn api(&self) -> &dyn Gateway {
        self.inner.as_ref()
    }
}

impl std::fmt::Debug for GatewayHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GatewayHandle").finish_non_exhaustive()
    }
}
