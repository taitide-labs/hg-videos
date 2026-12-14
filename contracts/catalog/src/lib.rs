//! Catalog read-model contracts for Discover, Rank, Search, Detail, and Comments.

use hg_contracts_core::{PageInfo, PageRequest};
use serde::{Deserialize, Serialize};

/// Primary discover category (strictly ShortDrama and ComicDrama).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CategoryKind {
    /// 短剧 (`ai-duanju`, category ID 24).
    #[default]
    ShortDrama,
    /// 漫剧 (`ai-manju`, category ID 25).
    ComicDrama,
}

impl CategoryKind {
    /// Upstream category route slug.
    #[must_use]
    pub const fn route(self) -> &'static str {
        match self {
            Self::ShortDrama => "ai-duanju",
            Self::ComicDrama => "ai-manju",
        }
    }

    /// Upstream numeric category ID.
    #[must_use]
    pub const fn cate_id(self) -> i64 {
        match self {
            Self::ShortDrama => 24,
            Self::ComicDrama => 25,
        }
    }

    /// User-facing Chinese label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ShortDrama => "短剧",
            Self::ComicDrama => "漫剧",
        }
    }
}

/// Secondary sort order on the Discover page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum DiscoverSort {
    /// 最近更新 (`sort=new`).
    #[default]
    Latest,
    /// 正在热播 (`sort=hot_window`).
    HotWindow,
}

impl DiscoverSort {
    /// Upstream query parameter value.
    #[must_use]
    pub const fn query_value(self) -> &'static str {
        match self {
            Self::Latest => "new",
            Self::HotWindow => "hot_window",
        }
    }

    /// User-facing Chinese label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Latest => "最近更新",
            Self::HotWindow => "正在热播",
        }
    }
}

/// Ranking board types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum RankKind {
    /// 热播榜 (`hot`).
    #[default]
    Hot,
    /// 潜力榜 (`potential`).
    Potential,
    /// 推荐榜 (`recommend`).
    Recommend,
}

impl RankKind {
    /// Upstream route segment.
    #[must_use]
    pub const fn route(self) -> &'static str {
        match self {
            Self::Hot => "hot",
            Self::Potential => "potential",
            Self::Recommend => "recommend",
        }
    }

    /// User-facing Chinese label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hot => "热播榜",
            Self::Potential => "潜力榜",
            Self::Recommend => "推荐榜",
        }
    }
}

/// Coexisting card badges derived from upstream signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DramaBadges {
    /// `new_at > 0` and within 72 hours (259200s).
    pub is_new: bool,
    /// `is_original == 1`.
    pub is_original: bool,
    /// `is_hot == 1`.
    pub is_hot: bool,
}

/// Clean read model for a drama card across Discover, Rank, and Search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DramaCard {
    /// Unique drama identifier.
    pub id: i64,
    /// Drama title.
    pub title: String,
    /// Short synopsis for hover overlay and detail preview.
    pub description: String,
    /// Resolved cover URL (ready for `image(...)`, via loopback proxy or cached asset).
    pub cover_url: String,
    /// Original upstream cover URL for full-res resolution.
    pub raw_cover_url: String,
    /// Current released episode count.
    pub episode_count: u32,
    /// Planned total episodes.
    pub total_episodes: u32,
    /// Whether the drama has finished airing.
    pub is_finished: bool,
    /// Formatted episode status (`全 N 集` or `更新至 N 集`).
    pub episode_status_label: String,
    /// Rating score (0.0..=10.0).
    pub score: f64,
    /// Chinese tags.
    pub tags: Vec<String>,
    /// Raw play/heat count.
    pub play_count: u64,
    /// Formatted play count (`>= 10000` uses one-decimal `w`).
    pub play_count_label: String,
    /// Coexisting badges.
    pub badges: DramaBadges,
    /// Latest episode timestamp (Unix seconds).
    pub last_ep_at: i64,
    /// New-release timestamp (Unix seconds).
    pub new_at: i64,
    /// Author display name.
    pub author_name: String,
}

/// Episode metadata inside drama detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpisodeSummary {
    /// 1-based episode number.
    pub ep_num: u32,
    /// Episode title.
    pub title: String,
    /// Duration in seconds.
    pub duration_secs: u32,
    /// Upstream episode status flag.
    pub status: i32,
}

/// Full drama detail read model for the player sidebar/panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DramaDetail {
    /// Unique drama identifier.
    pub id: i64,
    /// Drama title.
    pub title: String,
    /// Full synopsis.
    pub description: String,
    /// Resolved full-res cover URL.
    pub cover_url: String,
    /// Original upstream cover URL.
    pub raw_cover_url: String,
    /// Released episode count.
    pub episode_count: u32,
    /// Planned total episodes.
    pub total_episodes: u32,
    /// Whether finished.
    pub is_finished: bool,
    /// Rating score.
    pub score: f64,
    /// Rating voter count (fetched from `/api/videos/{id}/rating`).
    pub rating_count: Option<u64>,
    /// Chinese tags.
    pub tags: Vec<String>,
    /// Coexisting badges.
    pub badges: DramaBadges,
    /// Play/heat count.
    pub play_count: u64,
    /// Like count.
    pub like_count: u64,
    /// Collection count.
    pub collect_count: u64,
    /// Comment count.
    pub comment_count: u64,
    /// Author display name.
    pub author_name: String,
    /// Ordered list of episodes.
    pub episodes: Vec<EpisodeSummary>,
    /// Creation timestamp label.
    pub created_at: String,
}

/// Single entry on a ranking board.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankEntry {
    /// 1-based rank position.
    pub rank: u32,
    /// Unified drama card model.
    pub card: DramaCard,
    /// Highlighted metric label from upstream.
    pub metric_label: String,
    /// Highlighted metric numeric value.
    pub metric_value: f64,
    /// Upstream category display name.
    pub category_name: String,
}

/// Reply under a top-level comment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentReply {
    /// Reply ID.
    pub id: i64,
    /// Author nickname.
    pub nickname: String,
    /// Avatar tint token or color hint.
    pub avatar_color: String,
    /// Plain text content.
    pub content: String,
    /// Human-readable time label.
    pub time_label: String,
    /// Like count.
    pub like_count: u64,
    /// IP region label.
    pub ip_region: String,
    /// Replied-to user nickname if nested.
    pub reply_to_nickname: Option<String>,
}

/// Top-level read-only comment isolated per episode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentItem {
    /// Comment ID.
    pub id: i64,
    /// Author nickname.
    pub nickname: String,
    /// Avatar tint hint.
    pub avatar_color: String,
    /// Plain text content.
    pub content: String,
    /// Human-readable time label.
    pub time_label: String,
    /// Like count.
    pub like_count: u64,
    /// Whether pinned by author.
    pub is_pinned: bool,
    /// Total reply count.
    pub reply_count: u64,
    /// IP region label.
    pub ip_region: String,
    /// Inline preview replies.
    pub replies: Vec<CommentReply>,
}

/// Hot search keyword item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotSearchWord {
    /// Keyword text.
    pub word: String,
    /// Popularity score.
    pub heat: u64,
}

/// Hot tag item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotTag {
    /// Chinese tag name.
    pub name: String,
    /// Popularity score.
    pub heat: u64,
}

/// Search autocomplete suggestions.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SearchSuggest {
    /// Suggested completion phrases.
    pub phrases: Vec<String>,
    /// Matching Chinese tags.
    pub tags: Vec<String>,
    /// Direct title completions.
    pub items: Vec<String>,
    /// Matching drama cards.
    pub matched_dramas: Vec<DramaCard>,
}

/// Query for Discover feed with bounded filter-refill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoverQuery {
    /// Primary category.
    pub category: CategoryKind,
    /// Secondary sort.
    pub sort: DiscoverSort,
    /// Starting page request.
    pub page: PageRequest,
    /// Target minimum visible items after local filtering.
    pub target_visible_count: usize,
    /// Maximum upstream pages allowed to fetch in one refill cycle.
    pub max_refill_pages: u32,
}

/// Response for Discover, keyword search, and tag search feeds.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CatalogFeedPage {
    /// Filtered drama cards.
    pub items: Vec<DramaCard>,
    /// Last fetched upstream pagination state.
    pub page_info: PageInfo,
    /// Number of upstream pages consumed during filter-refill.
    pub fetched_pages: u32,
    /// True if upstream has no more pages or bounded refill cap was reached.
    pub exhausted: bool,
    /// Count of items hidden by local dislike/tag rules in this fetch.
    pub filtered_out_count: usize,
}

/// Query for a ranking board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankQuery {
    /// Target board.
    pub kind: RankKind,
}

/// Response for a ranking board.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RankResponse {
    /// Target board.
    pub kind: RankKind,
    /// Filtered ranking entries.
    pub items: Vec<RankEntry>,
    /// Count of entries hidden by local dislike/tag rules.
    pub filtered_out_count: usize,
}

/// Query for episode-isolated comments.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentsQuery {
    /// Drama ID.
    pub drama_id: i64,
    /// Episode number.
    pub ep_num: u32,
    /// Pagination request.
    pub page: PageRequest,
}

/// Response for episode-isolated comments.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CommentsPage {
    /// Episode number.
    pub ep_num: u32,
    /// Comment items.
    pub items: Vec<CommentItem>,
    /// Pagination state.
    pub page_info: PageInfo,
}

/// Query for nested comment replies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentRepliesQuery {
    /// Drama ID.
    pub drama_id: i64,
    /// Parent comment ID.
    pub comment_id: i64,
    /// Pagination request.
    pub page: PageRequest,
}

/// Response for nested comment replies.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CommentRepliesPage {
    /// Reply items.
    pub items: Vec<CommentReply>,
    /// Pagination state.
    pub page_info: PageInfo,
}

/// Query for keyword search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchQuery {
    /// Search keyword.
    pub keyword: String,
    /// Pagination request.
    pub page: PageRequest,
    /// Target visible items after filtering.
    pub target_visible_count: usize,
    /// Maximum refill pages.
    pub max_refill_pages: u32,
}

/// Query for Chinese tag search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagSearchQuery {
    /// Chinese tag name (exact Chinese text).
    pub tag: String,
    /// Pagination request.
    pub page: PageRequest,
    /// Target visible items after filtering.
    pub target_visible_count: usize,
    /// Maximum refill pages.
    pub max_refill_pages: u32,
}

/// Batch hover-preview resolution request (maximum 20 IDs per upstream contract).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewBatchQuery {
    /// Up to 20 drama IDs.
    pub drama_ids: Vec<i64>,
}

/// Single resolved hover-preview stream URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewStreamItem {
    /// Drama ID.
    pub drama_id: i64,
    /// Local loopback proxy HLS URL ready for muted preview.
    pub proxy_url: String,
    /// Expiry timestamp in milliseconds.
    pub expires_at_ms: i64,
}
