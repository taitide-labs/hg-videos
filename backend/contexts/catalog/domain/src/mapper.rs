//! Pure formatting helpers, upstream JSON DTOs, and contract mappers.

use hg_contracts_catalog::{
    CommentItem, CommentReply, DramaBadges, DramaCard, DramaDetail, EpisodeSummary, HotSearchWord,
    HotTag, PreviewStreamItem, RankEntry, SearchSuggest,
};
use hg_contracts_core::PageInfo;
use serde::{Deserialize, Serialize};

/// New-release badge window: 72 hours in seconds.
const NEW_BADGE_WINDOW_SECS: i64 = 259_200;

/// Threshold above which play counts are formatted in ten-thousands (`w`).
const PLAY_COUNT_WAN_THRESHOLD: u64 = 10_000;

/// Formats a raw play count: `>= 10000` uses `{:.1}w`, otherwise decimal integer.
#[must_use]
#[expect(
    clippy::cast_precision_loss,
    reason = "Play counts formatted to 1 decimal place in ten-thousands fit comfortably in f64 display precision"
)]
pub fn format_play_count(count: u64) -> String {
    if count >= PLAY_COUNT_WAN_THRESHOLD {
        format!("{:.1}w", (count as f64) / 10_000.0)
    } else {
        count.to_string()
    }
}

/// Formats episode completion status in Chinese (`全 N 集` vs `更新至 N 集`).
#[must_use]
pub fn format_episode_status(is_finished: bool, episode_count: u32) -> String {
    if is_finished {
        format!("全 {episode_count} 集")
    } else {
        format!("更新至 {episode_count} 集")
    }
}

/// Computes coexisting drama badges from upstream integer flags and `new_at` timestamp.
#[must_use]
pub const fn compute_badges(
    is_original: i64,
    is_hot: i64,
    new_at: i64,
    now_secs: i64,
) -> DramaBadges {
    DramaBadges {
        is_new: new_at > 0 && now_secs.saturating_sub(new_at) < NEW_BADGE_WINDOW_SECS,
        is_original: is_original == 1,
        is_hot: is_hot == 1,
    }
}

/// Standard upstream API response envelope.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UpstreamEnvelope<T> {
    /// Upstream business status (`1` indicates success).
    #[serde(default)]
    pub status: i64,
    /// Optional status message.
    #[serde(default)]
    pub msg: String,
    /// Optional server timestamp.
    #[serde(default)]
    pub req_time: Option<i64>,
    /// Optional typed response payload.
    pub data: Option<T>,
}

/// Upstream pagination metadata.
#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize)]
pub struct UpstreamPagination {
    /// Current 1-based page number.
    #[serde(default)]
    pub page: u32,
    /// Total pages available.
    #[serde(default)]
    pub pages: u32,
    /// Page size.
    #[serde(default)]
    pub size: u32,
    /// Total item count.
    #[serde(default)]
    pub total: u64,
}

impl UpstreamPagination {
    /// Converts upstream pagination into contract `PageInfo`.
    #[must_use]
    pub const fn into_page_info(self) -> PageInfo {
        PageInfo {
            page: self.page,
            pages: self.pages,
            size: self.size,
            total: self.total,
        }
    }
}

/// Upstream author summary object.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamAuthor {
    /// Author numeric ID.
    #[serde(default)]
    pub id: i64,
    /// Author display name.
    #[serde(default)]
    pub name: String,
    /// Optional avatar URL.
    #[serde(default)]
    pub avatar: String,
}

/// Upstream video list item DTO.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamVideoItem {
    /// Drama ID.
    #[serde(default)]
    pub id: i64,
    /// Drama title.
    #[serde(default)]
    pub title: String,
    /// Synopsis text.
    #[serde(default)]
    pub description: String,
    /// Raw cover image URL.
    #[serde(default)]
    pub cover: String,
    /// Released episode count.
    #[serde(default)]
    pub episode_count: u32,
    /// Planned total episodes.
    #[serde(default)]
    pub total_episodes: u32,
    /// Completion flag.
    #[serde(default)]
    pub is_finished: bool,
    /// Hot badge flag (`1` = hot).
    #[serde(default)]
    pub is_hot: i64,
    /// Original badge flag (`1` = original).
    #[serde(default)]
    pub is_original: i64,
    /// Latest episode release timestamp.
    #[serde(default)]
    pub last_ep_at: i64,
    /// New release timestamp.
    #[serde(default)]
    pub new_at: i64,
    /// Rating score.
    #[serde(default)]
    pub score: f64,
    /// Chinese tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Heat / play count.
    #[serde(default)]
    pub hot: u64,
    /// Optional nested author object.
    #[serde(default)]
    pub author: Option<UpstreamAuthor>,
}

impl UpstreamVideoItem {
    /// Maps an upstream video item into a clean `DramaCard`.
    #[must_use]
    pub fn to_drama_card(&self, now_secs: i64) -> DramaCard {
        DramaCard {
            id: self.id,
            title: self.title.clone(),
            description: self.description.clone(),
            cover_url: self.cover.clone(),
            raw_cover_url: self.cover.clone(),
            episode_count: self.episode_count,
            total_episodes: self.total_episodes,
            is_finished: self.is_finished,
            episode_status_label: format_episode_status(self.is_finished, self.episode_count),
            score: self.score,
            tags: self.tags.clone(),
            play_count: self.hot,
            play_count_label: format_play_count(self.hot),
            badges: compute_badges(self.is_original, self.is_hot, self.new_at, now_secs),
            last_ep_at: self.last_ep_at,
            new_at: self.new_at,
            author_name: self
                .author
                .as_ref()
                .map(|author| author.name.clone())
                .unwrap_or_default(),
        }
    }
}

/// Upstream paginated video list response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct VideoListResponse {
    /// Video items on this page.
    #[serde(default)]
    pub items: Vec<UpstreamVideoItem>,
    /// Pagination metadata.
    #[serde(default)]
    pub pagination: UpstreamPagination,
}

impl VideoListResponse {
    /// Maps all items to `DramaCard`s alongside `PageInfo`.
    #[must_use]
    pub fn into_cards_and_page(self, now_secs: i64) -> (Vec<DramaCard>, PageInfo) {
        let cards = self
            .items
            .iter()
            .map(|item| item.to_drama_card(now_secs))
            .collect();
        (cards, self.pagination.into_page_info())
    }
}

/// Upstream counts block inside video detail.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamCounts {
    /// Collection count.
    #[serde(default)]
    pub collect: u64,
    /// Comment count.
    #[serde(default)]
    pub comment: u64,
    /// Play/heat count.
    #[serde(default)]
    pub hot: u64,
    /// Like count.
    #[serde(default)]
    pub like: u64,
}

/// Upstream episode summary entry.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamEpisode {
    /// 1-based episode number.
    #[serde(default)]
    pub ep_num: u32,
    /// Episode title.
    #[serde(default)]
    pub title: String,
    /// Duration in seconds.
    #[serde(default)]
    pub duration: u32,
    /// Upstream status flag.
    #[serde(default)]
    pub status: i32,
}

/// Upstream video detail response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct VideoDetailResponse {
    /// Drama ID.
    #[serde(default)]
    pub id: i64,
    /// Drama title.
    #[serde(default)]
    pub title: String,
    /// Full synopsis.
    #[serde(default)]
    pub description: String,
    /// Raw cover URL.
    #[serde(default)]
    pub cover: String,
    /// Released episode count.
    #[serde(default)]
    pub episode_count: u32,
    /// Planned total episodes.
    #[serde(default)]
    pub total_episodes: u32,
    /// Completion flag.
    #[serde(default)]
    pub is_finished: bool,
    /// Hot badge flag.
    #[serde(default)]
    pub is_hot: i64,
    /// Original badge flag.
    #[serde(default)]
    pub is_original: i64,
    /// New release timestamp.
    #[serde(default)]
    pub new_at: i64,
    /// Creation timestamp label.
    #[serde(default)]
    pub created_at: String,
    /// Rating score.
    #[serde(default)]
    pub score: f64,
    /// Chinese tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Nested interaction counts.
    #[serde(default)]
    pub counts: Option<UpstreamCounts>,
    /// Episode list.
    #[serde(default)]
    pub episodes: Vec<UpstreamEpisode>,
    /// Author summary.
    #[serde(default)]
    pub author: Option<UpstreamAuthor>,
}

impl VideoDetailResponse {
    /// Maps upstream detail and optional rating voter count into `DramaDetail`.
    #[must_use]
    pub fn to_drama_detail(&self, rating_count: Option<u64>, now_secs: i64) -> DramaDetail {
        let counts = self.counts.clone().unwrap_or_default();
        DramaDetail {
            id: self.id,
            title: self.title.clone(),
            description: self.description.clone(),
            cover_url: self.cover.clone(),
            raw_cover_url: self.cover.clone(),
            episode_count: self.episode_count,
            total_episodes: self.total_episodes,
            is_finished: self.is_finished,
            score: self.score,
            rating_count,
            tags: self.tags.clone(),
            badges: compute_badges(self.is_original, self.is_hot, self.new_at, now_secs),
            play_count: counts.hot,
            like_count: counts.like,
            collect_count: counts.collect,
            comment_count: counts.comment,
            author_name: self
                .author
                .as_ref()
                .map(|author| author.name.clone())
                .unwrap_or_default(),
            episodes: self
                .episodes
                .iter()
                .map(|ep| EpisodeSummary {
                    ep_num: ep.ep_num,
                    title: ep.title.clone(),
                    duration_secs: ep.duration,
                    status: ep.status,
                })
                .collect(),
            created_at: self.created_at.clone(),
        }
    }
}

/// Upstream ranking item DTO.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamRankItem {
    /// Optional explicit 1-based rank position.
    #[serde(default)]
    pub rank: Option<u32>,
    /// Highlighted metric label.
    #[serde(default)]
    pub metric_label: String,
    /// Highlighted metric value.
    #[serde(default)]
    pub metric_value: f64,
    /// Category display name.
    #[serde(default)]
    pub category_name: String,
    /// Flattened video card fields.
    #[serde(flatten)]
    pub video: UpstreamVideoItem,
}

/// Upstream ranking board response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RankResponse {
    /// Primary items array.
    #[serde(default, alias = "list")]
    pub items: Vec<UpstreamRankItem>,
}

impl RankResponse {
    /// Maps ranking items into contract `RankEntry` values.
    #[must_use]
    pub fn to_rank_entries(&self, now_secs: i64) -> Vec<RankEntry> {
        self.items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let fallback_rank = u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX);
                RankEntry {
                    rank: item.rank.unwrap_or(fallback_rank),
                    card: item.video.to_drama_card(now_secs),
                    metric_label: item.metric_label.clone(),
                    metric_value: item.metric_value,
                    category_name: item.category_name.clone(),
                }
            })
            .collect()
    }
}

/// Upstream nested comment reply DTO.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamCommentReply {
    /// Reply ID.
    #[serde(default)]
    pub id: i64,
    /// Author nickname.
    #[serde(default, alias = "user_name", alias = "username")]
    pub nickname: String,
    /// Avatar color hint.
    #[serde(default)]
    pub avatar_color: String,
    /// Plain text content.
    #[serde(default)]
    pub content: String,
    /// Human-readable time label.
    #[serde(default, alias = "created_at")]
    pub time_label: String,
    /// Like count.
    #[serde(default)]
    pub like_count: u64,
    /// IP region label.
    #[serde(default)]
    pub ip_region: String,
    /// Replied-to user nickname.
    #[serde(default)]
    pub reply_to_nickname: Option<String>,
}

impl UpstreamCommentReply {
    /// Converts into contract `CommentReply`.
    #[must_use]
    pub fn to_contract(&self) -> CommentReply {
        CommentReply {
            id: self.id,
            nickname: self.nickname.clone(),
            avatar_color: self.avatar_color.clone(),
            content: self.content.clone(),
            time_label: self.time_label.clone(),
            like_count: self.like_count,
            ip_region: self.ip_region.clone(),
            reply_to_nickname: self.reply_to_nickname.clone(),
        }
    }
}

/// Upstream top-level comment DTO.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamCommentItem {
    /// Comment ID.
    #[serde(default)]
    pub id: i64,
    /// Author nickname.
    #[serde(default, alias = "user_name", alias = "username")]
    pub nickname: String,
    /// Avatar color hint.
    #[serde(default)]
    pub avatar_color: String,
    /// Plain text content.
    #[serde(default)]
    pub content: String,
    /// Human-readable time label.
    #[serde(default, alias = "created_at")]
    pub time_label: String,
    /// Like count.
    #[serde(default)]
    pub like_count: u64,
    /// Pinned flag.
    #[serde(default)]
    pub is_pinned: bool,
    /// Total reply count.
    #[serde(default)]
    pub reply_count: u64,
    /// IP region label.
    #[serde(default)]
    pub ip_region: String,
    /// Inline preview replies.
    #[serde(default)]
    pub replies: Vec<UpstreamCommentReply>,
}

impl UpstreamCommentItem {
    /// Converts into contract `CommentItem`.
    #[must_use]
    pub fn to_contract(&self) -> CommentItem {
        CommentItem {
            id: self.id,
            nickname: self.nickname.clone(),
            avatar_color: self.avatar_color.clone(),
            content: self.content.clone(),
            time_label: self.time_label.clone(),
            like_count: self.like_count,
            is_pinned: self.is_pinned,
            reply_count: self.reply_count,
            ip_region: self.ip_region.clone(),
            replies: self
                .replies
                .iter()
                .map(UpstreamCommentReply::to_contract)
                .collect(),
        }
    }
}

/// Upstream comments page response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CommentsResponse {
    /// Comment items.
    #[serde(default)]
    pub items: Vec<UpstreamCommentItem>,
    /// Pagination metadata.
    #[serde(default)]
    pub pagination: UpstreamPagination,
}

impl CommentsResponse {
    /// Maps comments and pagination into contract types.
    #[must_use]
    pub fn into_items_and_page(self) -> (Vec<CommentItem>, PageInfo) {
        let items = self
            .items
            .iter()
            .map(UpstreamCommentItem::to_contract)
            .collect();
        (items, self.pagination.into_page_info())
    }
}

/// Upstream comment replies page response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RepliesResponse {
    /// Reply items.
    #[serde(default)]
    pub items: Vec<UpstreamCommentReply>,
    /// Pagination metadata.
    #[serde(default)]
    pub pagination: UpstreamPagination,
}

impl RepliesResponse {
    /// Maps replies and pagination into contract types.
    #[must_use]
    pub fn into_items_and_page(self) -> (Vec<CommentReply>, PageInfo) {
        let items = self
            .items
            .iter()
            .map(UpstreamCommentReply::to_contract)
            .collect();
        (items, self.pagination.into_page_info())
    }
}

/// Upstream search response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SearchResponse {
    /// Search engine identifier (e.g. `vector`).
    #[serde(default)]
    pub engine: String,
    /// Echoed search keyword.
    #[serde(default)]
    pub keyword: String,
    /// Matched video items.
    #[serde(default)]
    pub items: Vec<UpstreamVideoItem>,
    /// Pagination metadata.
    #[serde(default)]
    pub pagination: UpstreamPagination,
}

impl SearchResponse {
    /// Maps search items to `DramaCard`s alongside `PageInfo`.
    #[must_use]
    pub fn into_cards_and_page(self, now_secs: i64) -> (Vec<DramaCard>, PageInfo) {
        let cards = self
            .items
            .iter()
            .map(|item| item.to_drama_card(now_secs))
            .collect();
        (cards, self.pagination.into_page_info())
    }
}

/// Upstream search autocomplete response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SearchSuggestResponse {
    /// Suggested completion phrases.
    #[serde(default)]
    pub phrases: Vec<String>,
    /// Matching Chinese tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Direct title completions.
    #[serde(default)]
    pub items: Vec<String>,
    /// Matched drama cards.
    #[serde(default, alias = "videos")]
    pub matched_dramas: Vec<UpstreamVideoItem>,
}

impl SearchSuggestResponse {
    /// Maps into contract `SearchSuggest`.
    #[must_use]
    pub fn to_contract(&self, now_secs: i64) -> SearchSuggest {
        SearchSuggest {
            phrases: self.phrases.clone(),
            tags: self.tags.clone(),
            items: self.items.clone(),
            matched_dramas: self
                .matched_dramas
                .iter()
                .map(|item| item.to_drama_card(now_secs))
                .collect(),
        }
    }
}

/// Upstream hot search keyword entry.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamHotSearchItem {
    /// Keyword text.
    #[serde(default, alias = "keyword", alias = "name")]
    pub word: String,
    /// Popularity score.
    #[serde(default, alias = "count", alias = "score")]
    pub heat: u64,
}

/// Upstream hot searches response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct HotSearchResponse {
    /// Hot search keywords.
    #[serde(default, alias = "list", alias = "keywords")]
    pub items: Vec<UpstreamHotSearchItem>,
}

impl HotSearchResponse {
    /// Maps into contract `Vec<HotSearchWord>`.
    #[must_use]
    pub fn to_contract(&self) -> Vec<HotSearchWord> {
        self.items
            .iter()
            .map(|item| HotSearchWord {
                word: item.word.clone(),
                heat: item.heat,
            })
            .collect()
    }
}

/// Upstream hot tag entry.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamHotTagItem {
    /// Chinese tag name.
    #[serde(default, alias = "tag")]
    pub name: String,
    /// Popularity score.
    #[serde(default, alias = "count", alias = "score")]
    pub heat: u64,
}

/// Upstream hot tags response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct HotTagsResponse {
    /// Hot tag entries.
    #[serde(default, alias = "list", alias = "tags")]
    pub items: Vec<UpstreamHotTagItem>,
}

impl HotTagsResponse {
    /// Maps into contract `Vec<HotTag>`.
    #[must_use]
    pub fn to_contract(&self) -> Vec<HotTag> {
        self.items
            .iter()
            .map(|item| HotTag {
                name: item.name.clone(),
                heat: item.heat,
            })
            .collect()
    }
}

/// Upstream video rating response (`data` payload from `/api/videos/{id}/rating`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct RatingResponse {
    /// Average score.
    #[serde(default)]
    pub score: Option<f64>,
    /// Voter count.
    #[serde(default, alias = "rating_count", alias = "votes")]
    pub count: Option<u64>,
    /// Fallback total count field.
    #[serde(default)]
    pub total: Option<u64>,
}

impl RatingResponse {
    /// Extracts voter count preferring `count` over `total`.
    #[must_use]
    pub const fn rating_count(&self) -> Option<u64> {
        match self.count {
            Some(value) => Some(value),
            None => self.total,
        }
    }
}

/// Stream URLs for HEVC fMP4 and H.264 MPEG-TS playback paths.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PlaybackStreams {
    /// Preferred HEVC fMP4 HLS playlist URL.
    #[serde(default)]
    pub hevc: Option<String>,
    /// Fallback H.264 MPEG-TS HLS playlist URL.
    #[serde(default)]
    pub main: Option<String>,
}

/// Upstream playback ticket response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PlaybackTicketResponse {
    /// Drama ID.
    #[serde(default)]
    pub drama_id: Option<i64>,
    /// Resolved episode number.
    #[serde(default)]
    pub ep_num: Option<u32>,
    /// Structured stream paths (`hevc` / `main`).
    #[serde(default)]
    pub streams: Option<PlaybackStreams>,
    /// Legacy or direct H.264 HLS URL.
    #[serde(default)]
    pub video_url: String,
    /// Legacy or direct HEVC HLS URL.
    #[serde(default)]
    pub video_url_hevc: String,
    /// Optional poster image URL.
    #[serde(default, alias = "cover")]
    pub poster: String,
    /// Optional AES-128 key material.
    #[serde(default, alias = "video_key")]
    pub key: String,
    /// Optional AES-128 IV material.
    #[serde(default, alias = "video_iv")]
    pub iv: String,
    /// Ticket expiry timestamp (seconds or milliseconds).
    #[serde(default)]
    pub expires_at: Option<i64>,
    /// Optional static bucket identifier for `/m3m/off/{bucket}.json` or `/m3m/play/{id}/{bucket}.json`.
    #[serde(default)]
    pub bucket: Option<String>,
    /// Optional explicit off-peak bucket path.
    #[serde(default)]
    pub off_url: Option<String>,
    /// Optional explicit play bucket path.
    #[serde(default)]
    pub play_url: Option<String>,
}

/// Single upstream hover-preview stream item.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct UpstreamPreviewItem {
    /// Drama ID.
    #[serde(default, alias = "id", alias = "video_id")]
    pub drama_id: i64,
    /// Preview HLS URL.
    #[serde(default, alias = "url")]
    pub preview_url: String,
    /// Expiry timestamp (seconds or milliseconds).
    #[serde(default)]
    pub expires_at: Option<i64>,
}

/// Upstream batch preview response (`data` payload).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PreviewBatchResponse {
    /// Resolved preview stream entries.
    #[serde(default, alias = "list")]
    pub items: Vec<UpstreamPreviewItem>,
}

impl PreviewBatchResponse {
    /// Maps preview items into contract `PreviewStreamItem` using a URL rewrite closure.
    #[must_use]
    pub fn to_contract<F>(
        &self,
        default_expires_at_ms: i64,
        mut rewrite_url: F,
    ) -> Vec<PreviewStreamItem>
    where
        F: FnMut(i64, &str) -> String,
    {
        self.items
            .iter()
            .filter(|item| !item.preview_url.is_empty())
            .map(|item| {
                let expires_at_ms = normalize_expiry_ms(item.expires_at, default_expires_at_ms);
                PreviewStreamItem {
                    drama_id: item.drama_id,
                    proxy_url: rewrite_url(item.drama_id, &item.preview_url),
                    expires_at_ms,
                }
            })
            .collect()
    }
}

/// Upstream static bucket dispatch response (`/m3m/off/{bucket}.json` or `/m3m/play/{id}/{bucket}.json`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BucketDispatchResponse {
    /// Structured stream paths.
    #[serde(default)]
    pub streams: Option<PlaybackStreams>,
    /// Direct H.264 URL.
    #[serde(default)]
    pub video_url: String,
    /// Direct HEVC URL.
    #[serde(default)]
    pub video_url_hevc: String,
    /// Optional poster URL.
    #[serde(default, alias = "cover")]
    pub poster: String,
    /// Optional encryption key.
    #[serde(default, alias = "video_key")]
    pub key: String,
    /// Optional encryption IV.
    #[serde(default, alias = "video_iv")]
    pub iv: String,
    /// Expiry timestamp.
    #[serde(default)]
    pub expires_at: Option<i64>,
    /// Optional per-episode stream overrides inside the bucket payload.
    #[serde(default)]
    pub episodes: Vec<BucketEpisodeStream>,
}

/// Per-episode stream entry inside a bucket dispatch payload.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BucketEpisodeStream {
    /// 1-based episode number.
    #[serde(default)]
    pub ep_num: u32,
    /// Structured stream paths.
    #[serde(default)]
    pub streams: Option<PlaybackStreams>,
    /// Direct H.264 URL.
    #[serde(default)]
    pub video_url: String,
    /// Direct HEVC URL.
    #[serde(default)]
    pub video_url_hevc: String,
}

/// Upstream edge image renewal response (`data` payload from `POST /api/edge/image`).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct EdgeImageRenewResponse {
    /// Fresh signed image URL.
    #[serde(default, alias = "cover", alias = "image_url")]
    pub url: String,
    /// Optional expiry timestamp.
    #[serde(default)]
    pub expires_at: Option<i64>,
}

/// Normalizes an optional Unix timestamp (seconds or milliseconds) to milliseconds.
#[must_use]
pub const fn normalize_expiry_ms(raw: Option<i64>, fallback_ms: i64) -> i64 {
    match raw {
        Some(value) if value >= 1_000_000_000_000 => value,
        Some(value) if value > 0 => value.saturating_mul(1000),
        _ => fallback_ms,
    }
}
