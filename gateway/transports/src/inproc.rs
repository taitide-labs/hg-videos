//! In-process production gateway bridging `client/*` to `catalog`, `media`, and `library` adapters.

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use hg_backend_core::{Clock, SystemClock};
use hg_catalog_adapters::{CatalogService, SwrMetadataCache, UpstreamConfig, UpstreamTransport};
use hg_contracts_catalog::{
    CatalogFeedPage, CommentRepliesPage, CommentRepliesQuery, CommentsPage, CommentsQuery,
    DiscoverQuery, DramaCard, DramaDetail, HotSearchWord, HotTag, PreviewBatchQuery,
    PreviewStreamItem, RankQuery, RankResponse, SearchQuery, SearchSuggest, TagSearchQuery,
};
use hg_contracts_core::{ContractError, ProblemDetails};
use hg_contracts_library::{
    AppPreferences, DislikeTagFilter, FollowedDrama, LibrarySnapshot, RecordProgressInput,
    WatchProgress,
};
use hg_contracts_media::{CacheStats, CoverVariant, PlaybackTarget, ResolvedPlayback, VideoCodec};
use hg_gateway_port::{Gateway, GatewayFuture};
use hg_library_adapters::LibraryService;
use hg_media_adapters::{CoverCache, MediaProxyServer, PlaybackSessionConfig, RefreshUrlFn};
use hg_media_domain::{CdnAuthConfig, select_codec_stream};

/// Default SWR metadata cache quota (64 MiB).
pub const DEFAULT_METADATA_QUOTA_BYTES: u64 = 64 * 1024 * 1024;
/// Default dual-layer decrypted cover cache quota (256 MiB).
pub const DEFAULT_COVER_QUOTA_BYTES: u64 = 256 * 1024 * 1024;

/// Configuration for booting the local in-process gateway.
#[derive(Debug, Clone)]
pub struct InProcConfig {
    /// Application data directory for library persistence and caches.
    pub data_dir: PathBuf,
    /// Upstream API origin (defaults to `https://huangguoai.com`).
    pub upstream_base_url: String,
    /// Maximum SWR metadata cache quota in bytes.
    pub metadata_quota_bytes: u64,
    /// Maximum decrypted cover cache quota in bytes.
    pub cover_quota_bytes: u64,
}

impl InProcConfig {
    /// Creates a production configuration rooted at `data_dir`.
    #[must_use]
    pub fn new(data_dir: PathBuf) -> Self {
        Self {
            data_dir,
            upstream_base_url: "https://huangguoai.com".to_owned(),
            metadata_quota_bytes: DEFAULT_METADATA_QUOTA_BYTES,
            cover_quota_bytes: DEFAULT_COVER_QUOTA_BYTES,
        }
    }
}

/// Production `Gateway` running `CatalogService`, `MediaProxyServer`, and `LibraryService` in-process.
pub struct InProcGateway {
    runtime: Arc<tokio::runtime::Runtime>,
    catalog: Arc<CatalogService>,
    media_proxy: Arc<MediaProxyServer>,
    library: Arc<LibraryService>,
    clock: Arc<dyn Clock>,
}

impl InProcGateway {
    /// Initializes caches, local library persistence, and the loopback media proxy server.
    pub fn start(config: InProcConfig) -> Result<Self, ContractError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("hg-inproc")
            .build()
            .map_err(|err| {
                ContractError::problem(ProblemDetails::network(
                    "/runtime/init",
                    format!("异步运行时启动失败：{err}"),
                ))
            })?;

        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        let upstream_cfg = UpstreamConfig {
            base_url: config.upstream_base_url,
            ..UpstreamConfig::default()
        };
        let transport = Arc::new(UpstreamTransport::new(upstream_cfg, Arc::clone(&clock))?);
        let swr_cache = Arc::new(SwrMetadataCache::new(
            config.data_dir.join("cache").join("metadata"),
            config.metadata_quota_bytes,
            Arc::clone(&clock),
        ));
        let catalog = Arc::new(CatalogService::new(
            transport,
            swr_cache,
            Arc::clone(&clock),
        ));

        let cover_cache = Arc::new(CoverCache::new(
            config.data_dir.join("cache").join("covers"),
            config.cover_quota_bytes,
        ));
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|err| {
                ContractError::problem(ProblemDetails::network(
                    "/media/http",
                    format!("媒体代理客户端初始化失败：{err}"),
                ))
            })?;

        let media_proxy = runtime
            .block_on(MediaProxyServer::bind(http, cover_cache))
            .map_err(|err| err.into_contract_error("/media/proxy"))?;

        let library = Arc::new(
            LibraryService::open(&config.data_dir, Arc::clone(&clock))
                .map_err(ContractError::from)?,
        );

        Ok(Self {
            runtime: Arc::new(runtime),
            catalog,
            media_proxy: Arc::new(media_proxy),
            library,
            clock,
        })
    }

    /// Returns the loopback proxy base URL (`http://127.0.0.1:<port>`).
    #[must_use]
    pub fn media_proxy_base_url(&self) -> &str {
        self.media_proxy.base_url()
    }

    fn spawn_on_runtime<T, F>(&self, fut: F) -> GatewayFuture<T>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, ContractError>> + Send + 'static,
    {
        let handle = self.runtime.handle().clone();
        Box::pin(async move {
            handle.spawn(fut).await.unwrap_or_else(|err| {
                Err(ContractError::problem(ProblemDetails::network(
                    "/runtime/join",
                    format!("后台任务异常中止：{err}"),
                )))
            })
        })
    }

    fn rewrite_card_covers(proxy: &MediaProxyServer, cards: &mut [DramaCard]) {
        for card in cards {
            if !card.raw_cover_url.is_empty() {
                card.cover_url = proxy.cover_proxy_url(&card.raw_cover_url, CoverVariant::Thumb);
            }
        }
    }
}

fn supports_native_hevc() -> bool {
    cfg!(any(target_os = "macos", target_os = "android"))
}

fn default_cdn_auth() -> CdnAuthConfig {
    CdnAuthConfig::default()
}

impl Gateway for InProcGateway {
    fn list_discover(&self, query: DiscoverQuery) -> GatewayFuture<CatalogFeedPage> {
        let catalog = Arc::clone(&self.catalog);
        let library = Arc::clone(&self.library);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let rules = library.snapshot().dislikes;
            let mut page = catalog.list_discover(&query, &rules).await?;
            Self::rewrite_card_covers(&proxy, &mut page.items);
            Ok(page)
        })
    }

    fn list_rank(&self, query: RankQuery) -> GatewayFuture<RankResponse> {
        let catalog = Arc::clone(&self.catalog);
        let library = Arc::clone(&self.library);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let rules = library.snapshot().dislikes;
            let mut resp = catalog.list_rank(&query, &rules).await?;
            for entry in &mut resp.items {
                if !entry.card.raw_cover_url.is_empty() {
                    entry.card.cover_url =
                        proxy.cover_proxy_url(&entry.card.raw_cover_url, CoverVariant::Thumb);
                }
            }
            Ok(resp)
        })
    }

    fn get_drama_detail(&self, drama_id: i64) -> GatewayFuture<DramaDetail> {
        let catalog = Arc::clone(&self.catalog);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let mut detail = catalog.get_drama_detail(drama_id).await?;
            if !detail.raw_cover_url.is_empty() {
                detail.cover_url = proxy.cover_proxy_url(&detail.raw_cover_url, CoverVariant::Full);
            }
            Ok(detail)
        })
    }

    fn list_comments(&self, query: CommentsQuery) -> GatewayFuture<CommentsPage> {
        let catalog = Arc::clone(&self.catalog);
        self.spawn_on_runtime(async move { catalog.list_comments(&query).await })
    }

    fn list_comment_replies(
        &self,
        query: CommentRepliesQuery,
    ) -> GatewayFuture<CommentRepliesPage> {
        let catalog = Arc::clone(&self.catalog);
        self.spawn_on_runtime(async move { catalog.list_comment_replies(&query).await })
    }

    fn get_hot_searches(&self) -> GatewayFuture<Vec<HotSearchWord>> {
        let catalog = Arc::clone(&self.catalog);
        self.spawn_on_runtime(async move { catalog.get_hot_searches().await })
    }

    fn get_hot_tags(&self) -> GatewayFuture<Vec<HotTag>> {
        let catalog = Arc::clone(&self.catalog);
        self.spawn_on_runtime(async move { catalog.get_hot_tags().await })
    }

    fn suggest_search(&self, keyword: String) -> GatewayFuture<SearchSuggest> {
        let catalog = Arc::clone(&self.catalog);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let mut suggest = catalog.suggest_search(&keyword).await?;
            Self::rewrite_card_covers(&proxy, &mut suggest.matched_dramas);
            Ok(suggest)
        })
    }

    fn search_dramas(&self, query: SearchQuery) -> GatewayFuture<CatalogFeedPage> {
        let catalog = Arc::clone(&self.catalog);
        let library = Arc::clone(&self.library);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let rules = library.snapshot().dislikes;
            let mut page = catalog.search_dramas(&query, &rules).await?;
            Self::rewrite_card_covers(&proxy, &mut page.items);
            Ok(page)
        })
    }

    fn search_by_tag(&self, query: TagSearchQuery) -> GatewayFuture<CatalogFeedPage> {
        let catalog = Arc::clone(&self.catalog);
        let library = Arc::clone(&self.library);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let rules = library.snapshot().dislikes;
            let mut page = catalog.search_by_tag(&query, &rules).await?;
            Self::rewrite_card_covers(&proxy, &mut page.items);
            Ok(page)
        })
    }

    fn resolve_previews(&self, query: PreviewBatchQuery) -> GatewayFuture<Vec<PreviewStreamItem>> {
        let catalog = Arc::clone(&self.catalog);
        let proxy = Arc::clone(&self.media_proxy);
        let clock = Arc::clone(&self.clock);
        self.spawn_on_runtime(async move {
            let resp = catalog.resolve_preview_batch(&query).await?;
            let cdn_auth = default_cdn_auth();
            let expires_at_ms = clock.now_ms().saturating_add(3_600_000);
            let items = resp.to_contract(expires_at_ms, |_drama_id, raw_url| {
                proxy.register_playback_session(PlaybackSessionConfig {
                    manifest_url: raw_url.to_owned(),
                    cdn_auth: cdn_auth.clone(),
                    refresh_url: None,
                })
            });
            Ok(items)
        })
    }

    fn resolve_playback(&self, target: PlaybackTarget) -> GatewayFuture<ResolvedPlayback> {
        let catalog = Arc::clone(&self.catalog);
        let proxy = Arc::clone(&self.media_proxy);
        let clock = Arc::clone(&self.clock);
        self.spawn_on_runtime(async move {
            let (drama_id, ep_opt) = match target {
                PlaybackTarget::Video { drama_id } => (drama_id, None),
                PlaybackTarget::Episode { drama_id, ep_num } => (drama_id, Some(ep_num)),
            };
            let ticket = catalog.resolve_playback_ticket(drama_id, ep_opt).await?;
            let hevc_url = ticket
                .streams
                .as_ref()
                .and_then(|s| s.hevc.as_deref())
                .unwrap_or(&ticket.video_url_hevc);
            let main_url = ticket
                .streams
                .as_ref()
                .and_then(|s| s.main.as_deref())
                .unwrap_or(&ticket.video_url);

            let (codec, manifest_url) =
                select_codec_stream(hevc_url, main_url, supports_native_hevc()).ok_or_else(
                    || {
                        ContractError::problem(ProblemDetails::not_found(
                            format!("/playback/{drama_id}"),
                            "当前剧集暂无可用播放流",
                        ))
                    },
                )?;

            let cdn_auth = default_cdn_auth();
            let refresh_catalog = Arc::clone(&catalog);
            let refresh_fn: RefreshUrlFn = Arc::new(move || {
                let c = Arc::clone(&refresh_catalog);
                Box::pin(async move {
                    let refreshed =
                        c.resolve_playback_ticket(drama_id, ep_opt)
                            .await
                            .map_err(|err| {
                                hg_media_adapters::MediaAdapterError::UpstreamStatus {
                                    url: err.user_message().to_owned(),
                                    status: 502,
                                }
                            })?;
                    let h = refreshed
                        .streams
                        .as_ref()
                        .and_then(|s| s.hevc.as_deref())
                        .unwrap_or(&refreshed.video_url_hevc);
                    let m = refreshed
                        .streams
                        .as_ref()
                        .and_then(|s| s.main.as_deref())
                        .unwrap_or(&refreshed.video_url);
                    select_codec_stream(h, m, supports_native_hevc())
                        .map(|(_, u)| u)
                        .ok_or_else(|| hg_media_adapters::MediaAdapterError::UpstreamStatus {
                            url: format!("/playback/{drama_id}"),
                            status: 404,
                        })
                })
            });

            let session_cfg = PlaybackSessionConfig {
                manifest_url,
                cdn_auth,
                refresh_url: Some(refresh_fn),
            };
            let proxy_url = if cfg!(target_os = "windows") && codec == VideoCodec::HevcFmp4 {
                proxy.register_fmp4_session(session_cfg)
            } else {
                proxy.register_playback_session(session_cfg)
            };

            let ep_num = ep_opt.unwrap_or_else(|| ticket.ep_num.unwrap_or(1).max(1));
            let expires_at_ms = clock.now_ms().saturating_add(3_600_000);
            let poster_url = if ticket.poster.is_empty() {
                String::new()
            } else {
                proxy.cover_proxy_url(&ticket.poster, CoverVariant::Full)
            };
            Ok(ResolvedPlayback {
                drama_id,
                ep_num,
                proxy_url,
                poster_url,
                codec,
                expires_at_ms,
            })
        })
    }

    fn resolve_cover_url(&self, raw_url: String, variant: CoverVariant) -> String {
        if raw_url.is_empty() {
            return String::new();
        }
        self.media_proxy.cover_proxy_url(&raw_url, variant)
    }

    fn get_cache_stats(&self) -> GatewayFuture<CacheStats> {
        let catalog = Arc::clone(&self.catalog);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let meta = catalog.cache_stats();
            let mut cover = proxy.cover_cache().stats();
            cover.metadata_bytes = meta.bytes;
            cover.metadata_entries = meta.entries;
            cover.max_quota_bytes = cover.max_quota_bytes.saturating_add(meta.max_bytes);
            Ok(cover)
        })
    }

    fn clear_cache(&self) -> GatewayFuture<CacheStats> {
        let catalog = Arc::clone(&self.catalog);
        let proxy = Arc::clone(&self.media_proxy);
        self.spawn_on_runtime(async move {
            let meta = catalog.clear_cache().await?;
            proxy
                .cover_cache()
                .clear()
                .await
                .map_err(|err| err.into_contract_error("/media/cache/clear"))?;
            let mut cover = proxy.cover_cache().stats();
            cover.metadata_bytes = meta.bytes;
            cover.metadata_entries = meta.entries;
            cover.max_quota_bytes = cover.max_quota_bytes.saturating_add(meta.max_bytes);
            Ok(cover)
        })
    }

    fn get_library_snapshot(&self) -> GatewayFuture<LibrarySnapshot> {
        let snap = self.library.snapshot();
        Box::pin(async move { Ok(snap) })
    }

    fn toggle_follow(&self, drama: FollowedDrama) -> GatewayFuture<bool> {
        let res = self
            .library
            .toggle_follow(drama)
            .map_err(ContractError::from);
        Box::pin(async move { res })
    }

    fn add_dislike_drama(&self, drama_id: i64) -> GatewayFuture<LibrarySnapshot> {
        let res = self
            .library
            .add_dislike_drama(drama_id)
            .map_err(ContractError::from);
        Box::pin(async move { res })
    }

    fn remove_dislike_drama(&self, drama_id: i64) -> GatewayFuture<LibrarySnapshot> {
        let res = self
            .library
            .remove_dislike_drama(drama_id)
            .map_err(ContractError::from);
        Box::pin(async move { res })
    }

    fn add_dislike_tag_filter(&self, tags: Vec<String>) -> GatewayFuture<DislikeTagFilter> {
        let res = self
            .library
            .add_dislike_tag_filter(tags)
            .map_err(ContractError::from);
        Box::pin(async move { res })
    }

    fn remove_dislike_tag_filter(&self, filter_id: String) -> GatewayFuture<LibrarySnapshot> {
        let res = self
            .library
            .remove_dislike_tag_filter(&filter_id)
            .map_err(ContractError::from);
        Box::pin(async move { res })
    }

    fn record_watch_progress(&self, input: RecordProgressInput) -> GatewayFuture<WatchProgress> {
        let res = self
            .library
            .record_watch_progress(&input)
            .map_err(ContractError::from);
        Box::pin(async move { res })
    }

    fn save_preferences(&self, preferences: AppPreferences) -> GatewayFuture<AppPreferences> {
        let res = self
            .library
            .save_preferences(preferences)
            .map_err(ContractError::from);
        Box::pin(async move { res })
    }
}
