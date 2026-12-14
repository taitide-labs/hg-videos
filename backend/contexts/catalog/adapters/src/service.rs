//! Read-only Catalog service orchestrating `UpstreamTransport`, `SwrMetadataCache`, and domain rules.

use std::sync::Arc;

use hg_backend_core::Clock;
use hg_catalog_domain::{
    BucketDispatchResponse, CommentsResponse, EdgeImageRenewResponse, FilterRefillAccumulator,
    HotSearchResponse, HotTagsResponse, PlaybackTicketResponse, PreviewBatchResponse,
    RankResponse as UpstreamRankResponse, RatingResponse, RepliesResponse, SearchResponse,
    SearchSuggestResponse, VideoDetailResponse, VideoListResponse, is_drama_hidden,
};
use hg_contracts_catalog::{
    CatalogFeedPage, CommentRepliesPage, CommentRepliesQuery, CommentsPage, CommentsQuery,
    DiscoverQuery, DramaDetail, HotSearchWord, HotTag, PreviewBatchQuery, RankQuery,
    RankResponse as ContractRankResponse, SearchQuery, SearchSuggest, TagSearchQuery,
};
use hg_contracts_core::ContractError;
use hg_contracts_library::DislikeRules;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::swr_cache::{SwrCacheStats, SwrLookup, SwrMetadataCache};
use crate::transport::{EdgeScope, UpstreamTransport};

/// Maximum drama IDs permitted per batch preview request.
pub const MAX_PREVIEW_BATCH_IDS: usize = 20;

/// Fresh TTL for Discover and Rank lists (2 minutes).
const FEED_FRESH_TTL_MS: i64 = 120_000;
/// Stale-while-revalidate TTL for Discover and Rank lists (15 minutes).
const FEED_STALE_TTL_MS: i64 = 900_000;

/// Fresh TTL for drama detail metadata (5 minutes).
const DETAIL_FRESH_TTL_MS: i64 = 300_000;
/// Stale-while-revalidate TTL for drama detail metadata (30 minutes).
const DETAIL_STALE_TTL_MS: i64 = 1_800_000;

/// Fresh TTL for hot searches and hot tags (10 minutes).
const HOT_META_FRESH_TTL_MS: i64 = 600_000;
/// Stale-while-revalidate TTL for hot searches and hot tags (1 hour).
const HOT_META_STALE_TTL_MS: i64 = 3_600_000;

/// Bucket dispatch TTL for `/m3m/off/{bucket}.json` (5 minutes).
const OFF_BUCKET_TTL_MS: i64 = 300_000;
/// Bucket dispatch TTL for `/m3m/play/{id}/{bucket}.json` (30 minutes).
const PLAY_BUCKET_TTL_MS: i64 = 1_800_000;

/// High-level read-only Catalog service bridging upstream ACL, SWR cache, and domain rules.
#[derive(Clone)]
pub struct CatalogService {
    transport: Arc<UpstreamTransport>,
    cache: Arc<SwrMetadataCache>,
    clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for CatalogService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CatalogService")
            .field("base_url", &self.transport.base_url())
            .field("cache_stats", &self.cache.stats())
            .finish_non_exhaustive()
    }
}

impl CatalogService {
    /// Creates a new `CatalogService`.
    #[must_use]
    pub fn new(
        transport: Arc<UpstreamTransport>,
        cache: Arc<SwrMetadataCache>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            transport,
            cache,
            clock,
        }
    }

    /// Returns current SWR metadata cache usage statistics.
    #[must_use]
    pub fn cache_stats(&self) -> SwrCacheStats {
        self.cache.stats()
    }

    /// Clears all cached metadata entries from disk.
    pub async fn clear_cache(&self) -> Result<SwrCacheStats, ContractError> {
        self.cache.clear().await
    }

    /// Fetches a Discover feed page with bounded local dislike/tag-combo filter-refill.
    pub async fn list_discover(
        &self,
        query: &DiscoverQuery,
        rules: &DislikeRules,
    ) -> Result<CatalogFeedPage, ContractError> {
        let mut acc = FilterRefillAccumulator::new(
            query.target_visible_count.max(1),
            query.max_refill_pages.max(1),
        );
        let mut current_page = query.page.page.max(1);
        let page_size = query.page.size.max(1);

        loop {
            let path = format!(
                "/api/videos/category/{}?page={current_page}&size={page_size}&sort={}",
                query.category.route(),
                query.sort.query_value()
            );
            let cache_key = format!("discover:{path}");
            let raw: VideoListResponse = self
                .fetch_swr(
                    &cache_key,
                    EdgeScope::Public,
                    &path,
                    FEED_FRESH_TTL_MS,
                    FEED_STALE_TTL_MS,
                )
                .await?;
            let (cards, page_info) = raw.into_cards_and_page(self.clock.now_secs());
            acc.ingest_page(cards, page_info, rules);

            if !acc.should_fetch_next(page_info) {
                break;
            }
            current_page = current_page.saturating_add(1);
        }

        Ok(acc.into_feed_page())
    }

    /// Fetches a ranking board and applies local dislike/tag-combo filtering.
    pub async fn list_rank(
        &self,
        query: &RankQuery,
        rules: &DislikeRules,
    ) -> Result<ContractRankResponse, ContractError> {
        let path = format!("/api/ranks/{}", query.kind.route());
        let cache_key = format!("rank:{}", query.kind.route());
        let raw: UpstreamRankResponse = self
            .fetch_swr(
                &cache_key,
                EdgeScope::Public,
                &path,
                FEED_FRESH_TTL_MS,
                FEED_STALE_TTL_MS,
            )
            .await?;

        let all_entries = raw.to_rank_entries(self.clock.now_secs());
        let mut visible = Vec::with_capacity(all_entries.len());
        let mut filtered_out_count = 0usize;

        for entry in all_entries {
            if is_drama_hidden(entry.card.id, &entry.card.tags, rules) {
                filtered_out_count = filtered_out_count.saturating_add(1);
            } else {
                visible.push(entry);
            }
        }

        Ok(ContractRankResponse {
            kind: query.kind,
            items: visible,
            filtered_out_count,
        })
    }

    /// Fetches full drama detail combining `/api/videos/{id}` and `/api/videos/{id}/rating`.
    pub async fn get_drama_detail(&self, drama_id: i64) -> Result<DramaDetail, ContractError> {
        let cache_key = format!("detail:{drama_id}");
        if let SwrLookup::Fresh(cached) = self.cache.get::<DramaDetail>(&cache_key).await {
            return Ok(cached);
        }

        let detail_path = format!("/api/videos/{drama_id}");
        let rating_path = format!("/api/videos/{drama_id}/rating");

        let detail_fut = self.transport.request_json::<VideoDetailResponse>(
            EdgeScope::Dynamic,
            "GET",
            &detail_path,
            None,
        );
        let rating_fut = self.transport.request_json::<RatingResponse>(
            EdgeScope::User,
            "GET",
            &rating_path,
            None,
        );

        let (detail_res, rating_res) = tokio::join!(detail_fut, rating_fut);
        let raw_detail = detail_res?;
        let rating_count = rating_res.ok().and_then(|rating| rating.rating_count());
        let detail = raw_detail.to_drama_detail(rating_count, self.clock.now_secs());

        if let Err(err) = self
            .cache
            .put(
                &cache_key,
                &detail,
                DETAIL_FRESH_TTL_MS,
                DETAIL_STALE_TTL_MS,
            )
            .await
        {
            tracing::warn!(drama_id, error = %err, "failed to write detail cache");
        }

        Ok(detail)
    }

    /// Fetches episode-isolated read-only comments.
    pub async fn list_comments(
        &self,
        query: &CommentsQuery,
    ) -> Result<CommentsPage, ContractError> {
        let path = format!(
            "/api/videos/{}/comments?ep={}&page={}&size={}",
            query.drama_id,
            query.ep_num,
            query.page.page.max(1),
            query.page.size.max(1)
        );
        let raw: CommentsResponse = self
            .transport
            .request_json(EdgeScope::Dynamic, "GET", &path, None)
            .await?;
        let (items, page_info) = raw.into_items_and_page();

        Ok(CommentsPage {
            ep_num: query.ep_num,
            items,
            page_info,
        })
    }

    /// Fetches nested replies for a top-level comment.
    pub async fn list_comment_replies(
        &self,
        query: &CommentRepliesQuery,
    ) -> Result<CommentRepliesPage, ContractError> {
        let path = format!(
            "/api/videos/{}/comments/{}/replies?page={}&size={}",
            query.drama_id,
            query.comment_id,
            query.page.page.max(1),
            query.page.size.max(1)
        );
        let raw: RepliesResponse = self
            .transport
            .request_json(EdgeScope::Dynamic, "GET", &path, None)
            .await?;
        let (items, page_info) = raw.into_items_and_page();

        Ok(CommentRepliesPage { items, page_info })
    }

    /// Fetches hot search keywords with SWR caching.
    pub async fn get_hot_searches(&self) -> Result<Vec<HotSearchWord>, ContractError> {
        let raw: HotSearchResponse = self
            .fetch_swr(
                "hot:searches",
                EdgeScope::Public,
                "/api/search/hot",
                HOT_META_FRESH_TTL_MS,
                HOT_META_STALE_TTL_MS,
            )
            .await?;
        Ok(raw.to_contract())
    }

    /// Fetches hot Chinese tags with SWR caching.
    pub async fn get_hot_tags(&self) -> Result<Vec<HotTag>, ContractError> {
        let raw: HotTagsResponse = self
            .fetch_swr(
                "hot:tags",
                EdgeScope::Public,
                "/api/search/tags/hot",
                HOT_META_FRESH_TTL_MS,
                HOT_META_STALE_TTL_MS,
            )
            .await?;
        Ok(raw.to_contract())
    }

    /// Fetches autocomplete suggestions for a partial search query.
    pub async fn suggest_search(&self, keyword: &str) -> Result<SearchSuggest, ContractError> {
        let trimmed = keyword.trim();
        if trimmed.is_empty() {
            return Ok(SearchSuggest::default());
        }
        let encoded = encode_uri_component(trimmed);
        let path = format!("/api/search/suggest?q={encoded}");
        let raw: SearchSuggestResponse = self
            .transport
            .request_json(EdgeScope::Public, "GET", &path, None)
            .await?;
        Ok(raw.to_contract(self.clock.now_secs()))
    }

    /// Searches dramas by keyword with bounded local filter-refill.
    pub async fn search_dramas(
        &self,
        query: &SearchQuery,
        rules: &DislikeRules,
    ) -> Result<CatalogFeedPage, ContractError> {
        let trimmed = query.keyword.trim();
        if trimmed.is_empty() {
            return Err(ContractError::InvalidInput("搜索关键词不能为空".to_owned()));
        }

        let encoded = encode_uri_component(trimmed);
        let mut acc = FilterRefillAccumulator::new(
            query.target_visible_count.max(1),
            query.max_refill_pages.max(1),
        );
        let mut current_page = query.page.page.max(1);
        let page_size = query.page.size.max(1);

        loop {
            let path = format!("/api/search?q={encoded}&page={current_page}&size={page_size}");
            let raw: SearchResponse = self
                .transport
                .request_json(EdgeScope::Dynamic, "GET", &path, None)
                .await?;
            let (cards, page_info) = raw.into_cards_and_page(self.clock.now_secs());
            acc.ingest_page(cards, page_info, rules);

            if !acc.should_fetch_next(page_info) {
                break;
            }
            current_page = current_page.saturating_add(1);
        }

        Ok(acc.into_feed_page())
    }

    /// Searches dramas by exact Chinese tag name (URL-encoded) with bounded filter-refill.
    pub async fn search_by_tag(
        &self,
        query: &TagSearchQuery,
        rules: &DislikeRules,
    ) -> Result<CatalogFeedPage, ContractError> {
        let trimmed = query.tag.trim();
        if trimmed.is_empty() {
            return Err(ContractError::InvalidInput("标签名称不能为空".to_owned()));
        }

        let encoded_tag = encode_uri_component(trimmed);
        let mut acc = FilterRefillAccumulator::new(
            query.target_visible_count.max(1),
            query.max_refill_pages.max(1),
        );
        let mut current_page = query.page.page.max(1);
        let page_size = query.page.size.max(1);

        loop {
            let path =
                format!("/api/videos/tag/{encoded_tag}?page={current_page}&size={page_size}");
            let raw: VideoListResponse = self
                .transport
                .request_json(EdgeScope::Public, "GET", &path, None)
                .await?;
            let (cards, page_info) = raw.into_cards_and_page(self.clock.now_secs());
            acc.ingest_page(cards, page_info, rules);

            if !acc.should_fetch_next(page_info) {
                break;
            }
            current_page = current_page.saturating_add(1);
        }

        Ok(acc.into_feed_page())
    }

    /// Resolves a playback ticket, following 5m `/m3m/off/{bucket}.json` and 30m
    /// `/m3m/play/{id}/{bucket}.json` bucket dispatch when returned by upstream.
    pub async fn resolve_playback_ticket(
        &self,
        drama_id: i64,
        ep_num: Option<u32>,
    ) -> Result<PlaybackTicketResponse, ContractError> {
        let path = match ep_num {
            Some(ep) => format!("/api/videos/{drama_id}/episodes/{ep}/playback"),
            None => format!("/api/videos/{drama_id}/playback"),
        };

        let mut ticket: PlaybackTicketResponse = self
            .transport
            .request_json(EdgeScope::Playback, "POST", &path, None)
            .await?;

        if has_direct_stream(&ticket) {
            return Ok(ticket);
        }

        if let Some(bucket) = ticket.bucket.clone() {
            let play_path = ticket
                .play_url
                .clone()
                .unwrap_or_else(|| format!("/m3m/play/{drama_id}/{bucket}.json"));
            let off_path = ticket
                .off_url
                .clone()
                .unwrap_or_else(|| format!("/m3m/off/{bucket}.json"));

            let bucket_resp = match self
                .fetch_bucket_cached(&play_path, PLAY_BUCKET_TTL_MS)
                .await
            {
                Ok(resp) => Some(resp),
                Err(_) => self
                    .fetch_bucket_cached(&off_path, OFF_BUCKET_TTL_MS)
                    .await
                    .ok(),
            };

            if let Some(dispatch) = bucket_resp {
                merge_bucket_dispatch(&mut ticket, dispatch, ep_num);
            }
        }

        Ok(ticket)
    }

    /// Resolves a batch of hover-preview muted HLS streams, strictly enforcing max 20 IDs.
    pub async fn resolve_preview_batch(
        &self,
        query: &PreviewBatchQuery,
    ) -> Result<PreviewBatchResponse, ContractError> {
        if query.drama_ids.len() > MAX_PREVIEW_BATCH_IDS {
            return Err(ContractError::InvalidInput(format!(
                "单次预览批量解析最多支持 {MAX_PREVIEW_BATCH_IDS} 个剧集 ID"
            )));
        }
        if query.drama_ids.is_empty() {
            return Ok(PreviewBatchResponse::default());
        }

        let body = serde_json::json!({ "ids": query.drama_ids });
        self.transport
            .request_json(
                EdgeScope::Playback,
                "POST",
                "/api/media/playback/previews",
                Some(body),
            )
            .await
    }

    /// Renews an expired signed image URL via `POST /api/edge/image`.
    pub async fn renew_image_url(
        &self,
        raw_url: &str,
    ) -> Result<EdgeImageRenewResponse, ContractError> {
        if raw_url.trim().is_empty() {
            return Err(ContractError::InvalidInput("图片地址不能为空".to_owned()));
        }
        let body = serde_json::json!({ "url": raw_url });
        self.transport
            .request_json(EdgeScope::Dynamic, "POST", "/api/edge/image", Some(body))
            .await
    }

    async fn fetch_swr<T>(
        &self,
        cache_key: &str,
        scope: EdgeScope,
        path: &str,
        fresh_ttl_ms: i64,
        stale_ttl_ms: i64,
    ) -> Result<T, ContractError>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
    {
        match self.cache.get::<T>(cache_key).await {
            SwrLookup::Fresh(value) => Ok(value),
            SwrLookup::Stale(stale_value) => {
                let transport = Arc::clone(&self.transport);
                let cache = Arc::clone(&self.cache);
                let key = cache_key.to_owned();
                let target_path = path.to_owned();
                drop(tokio::spawn(async move {
                    if let Ok(fresh) = transport
                        .request_json::<T>(scope, "GET", &target_path, None)
                        .await
                        && let Err(err) = cache.put(&key, &fresh, fresh_ttl_ms, stale_ttl_ms).await
                    {
                        tracing::warn!(key = %key, error = %err, "failed to refresh swr cache");
                    }
                }));
                Ok(stale_value)
            }
            SwrLookup::Miss => {
                let fresh: T = self
                    .transport
                    .request_json(scope, "GET", path, None)
                    .await?;
                if let Err(err) = self
                    .cache
                    .put(cache_key, &fresh, fresh_ttl_ms, stale_ttl_ms)
                    .await
                {
                    tracing::warn!(cache_key, error = %err, "failed to populate swr cache");
                }
                Ok(fresh)
            }
        }
    }

    async fn fetch_bucket_cached(
        &self,
        path: &str,
        ttl_ms: i64,
    ) -> Result<BucketDispatchResponse, ContractError> {
        let cache_key = format!("bucket:{path}");
        if let SwrLookup::Fresh(cached) = self.cache.get::<BucketDispatchResponse>(&cache_key).await
        {
            return Ok(cached);
        }
        let fresh: BucketDispatchResponse = self.transport.get_raw_json(path).await?;
        if let Err(err) = self.cache.put(&cache_key, &fresh, ttl_ms, ttl_ms).await {
            tracing::warn!(cache_key = %cache_key, error = %err, "failed to populate bucket cache");
        }
        Ok(fresh)
    }
}

fn encode_uri_component(input: &str) -> String {
    utf8_percent_encode(input, NON_ALPHANUMERIC).to_string()
}

fn has_direct_stream(ticket: &PlaybackTicketResponse) -> bool {
    if !ticket.video_url.is_empty() || !ticket.video_url_hevc.is_empty() {
        return true;
    }
    ticket.streams.as_ref().is_some_and(|streams| {
        streams.hevc.as_deref().is_some_and(|url| !url.is_empty())
            || streams.main.as_deref().is_some_and(|url| !url.is_empty())
    })
}

fn merge_bucket_dispatch(
    ticket: &mut PlaybackTicketResponse,
    dispatch: BucketDispatchResponse,
    ep_num: Option<u32>,
) {
    if let Some(target_ep) = ep_num
        && let Some(ep_entry) = dispatch.episodes.iter().find(|ep| ep.ep_num == target_ep)
    {
        if ep_entry.streams.is_some() {
            ticket.streams.clone_from(&ep_entry.streams);
        }
        if !ep_entry.video_url.is_empty() {
            ticket.video_url.clone_from(&ep_entry.video_url);
        }
        if !ep_entry.video_url_hevc.is_empty() {
            ticket.video_url_hevc.clone_from(&ep_entry.video_url_hevc);
        }
    }

    if ticket.streams.is_none() {
        ticket.streams = dispatch.streams;
    }
    if ticket.video_url.is_empty() {
        ticket.video_url = dispatch.video_url;
    }
    if ticket.video_url_hevc.is_empty() {
        ticket.video_url_hevc = dispatch.video_url_hevc;
    }
    if ticket.poster.is_empty() {
        ticket.poster = dispatch.poster;
    }
    if ticket.key.is_empty() {
        ticket.key = dispatch.key;
    }
    if ticket.iv.is_empty() {
        ticket.iv = dispatch.iv;
    }
    if ticket.expires_at.is_none() {
        ticket.expires_at = dispatch.expires_at;
    }
}
