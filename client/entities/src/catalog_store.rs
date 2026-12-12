//! 基于 `GatewayHandle` 的信号化目录只读仓库。

use std::collections::BTreeMap;

use contracts_catalog::queries::{
    GetVideoDetailQuery, GetVideoRatingQuery, ListCommentsQuery, ListRanksQuery, ListVideosQuery,
    SearchHotQuery, SearchHotResponse, SearchSuggestQuery, SearchVideosQuery,
};
use contracts_catalog::types::{
    CommentItem, EpisodeNumber, RankKind, SearchScope, VideoCategory, VideoDetail, VideoId,
    VideoRating, VideoSort, VideoSummary,
};
use contracts_core::{PageRequest, PageResponse, ProblemDetails};
use contracts_playback::queries::ListWatchHistoryQuery;
use contracts_playback::types::WatchProgress;
use gateway_port::GatewayHandle;
use nsh_core::prelude::*;

/// 确定性兜底时间戳（与上游 72 小时新片窗口保持一致）。
const FALLBACK_NOW_SECS: u64 = 1_797_000_000;

/// 通用异步/同步加载状态。
#[derive(Clone, Debug, PartialEq)]
pub enum LoadState<T> {
    /// 尚未触发请求。
    Idle,
    /// 正在加载。
    Loading,
    /// 请求成功并持有结果。
    Ready(T),
    /// 请求失败并返回 RFC 9457 错误详情。
    Error(ProblemDetails),
}

/// 面向发现、榜单、搜索、详情与历史页面的信号化只读状态仓库。
#[derive(Clone, Copy)]
pub struct CatalogStore {
    gateway: Stored<GatewayHandle>,
    now_secs: Signal<u64>,
    /// 发现页分类筛选。
    pub discover_category: Signal<Option<VideoCategory>>,
    /// 发现页排序策略。
    pub discover_sort: Signal<VideoSort>,
    /// 发现页是否仅看原创。
    pub discover_original_only: Signal<bool>,
    /// 发现页列表加载状态。
    pub discover_state: Signal<LoadState<PageResponse<VideoSummary>>>,
    /// 当前选中榜单类型。
    pub ranks_kind: Signal<RankKind>,
    /// 榜单列表加载状态。
    pub ranks_state: Signal<LoadState<Vec<VideoSummary>>>,
    /// 搜索框当前输入文本。
    pub search_query: Signal<String>,
    /// 热门搜索词与标签状态。
    pub search_hot_state: Signal<LoadState<SearchHotResponse>>,
    /// 搜索联想词列表。
    pub search_suggestions: Signal<Vec<String>>,
    /// 搜索结果加载状态。
    pub search_results_state: Signal<LoadState<PageResponse<VideoSummary>>>,
    /// 当前详情页视频标识。
    pub active_video_id: Signal<Option<VideoId>>,
    /// 当前详情页选集集号。
    pub active_ep: Signal<EpisodeNumber>,
    /// 当前视频详情加载状态。
    pub detail_state: Signal<LoadState<VideoDetail>>,
    /// 当前视频独立评分加载状态。
    pub rating_state: Signal<LoadState<VideoRating>>,
    /// 当前分集隔离评论加载状态。
    pub comments_state: Signal<LoadState<PageResponse<CommentItem>>>,
    /// 本地观看历史列表状态。
    pub history_state: Signal<LoadState<Vec<WatchProgress>>>,
    title_cache: Signal<BTreeMap<VideoId, String>>,
}

impl CatalogStore {
    /// 使用注入的 `GatewayHandle` 构造仓库并初始化默认信号状态。
    #[must_use]
    pub fn new(gateway: GatewayHandle) -> Self {
        let clock_secs = (nsh_core::time::unix_ms() / 1_000.0) as u64;
        let initial_now = if clock_secs > 1_000_000_000 {
            clock_secs
        } else {
            FALLBACK_NOW_SECS
        };
        Self {
            gateway: stored(gateway),
            now_secs: signal(initial_now),
            discover_category: signal(None),
            discover_sort: signal(VideoSort::HotWindow),
            discover_original_only: signal(false),
            discover_state: signal(LoadState::Idle),
            ranks_kind: signal(RankKind::Hot),
            ranks_state: signal(LoadState::Idle),
            search_query: signal(String::new()),
            search_hot_state: signal(LoadState::Idle),
            search_suggestions: signal(Vec::new()),
            search_results_state: signal(LoadState::Idle),
            active_video_id: signal(None),
            active_ep: signal(EpisodeNumber(1)),
            detail_state: signal(LoadState::Idle),
            rating_state: signal(LoadState::Idle),
            comments_state: signal(LoadState::Idle),
            history_state: signal(LoadState::Idle),
            title_cache: signal(BTreeMap::new()),
        }
    }

    /// 返回底层只读契约网关句柄。
    #[must_use]
    pub fn gateway(&self) -> GatewayHandle {
        self.gateway.with(|g| g.clone())
    }

    /// 返回当前用于计算新片角标的基准时间戳（秒）。
    #[must_use]
    pub fn now_secs(&self) -> u64 {
        self.now_secs.get()
    }

    /// 覆盖基准时间戳（主要用于确定性测试）。
    pub fn set_now_secs(&self, now_secs: u64) {
        self.now_secs.set(now_secs);
    }

    /// 按当前发现页筛选条件查询视频列表。
    pub fn load_discover(&self) {
        self.discover_state.set(LoadState::Loading);
        let query = ListVideosQuery {
            category: self.discover_category.get_untracked(),
            sort: self.discover_sort.get_untracked(),
            original_only: self.discover_original_only.get_untracked(),
            tag: None,
            page: PageRequest::default(),
        };
        match self.gateway().send(query) {
            Ok(page) => {
                self.cache_summaries(&page.items);
                self.discover_state.set(LoadState::Ready(page));
            }
            Err(problem) => self.discover_state.set(LoadState::Error(problem)),
        }
    }

    /// 切换发现页分类并刷新列表。
    pub fn set_discover_category(&self, category: Option<VideoCategory>) {
        self.discover_category.set(category);
        self.load_discover();
    }

    /// 切换发现页排序策略并刷新列表。
    pub fn set_discover_sort(&self, sort: VideoSort) {
        self.discover_sort.set(sort);
        self.load_discover();
    }

    /// 切换发现页仅看原创开关并刷新列表。
    pub fn toggle_discover_original(&self) {
        self.discover_original_only.update(|v| *v = !*v);
        self.load_discover();
    }

    /// 按当前榜单类型加载榜单视频列表。
    pub fn load_ranks(&self) {
        self.ranks_state.set(LoadState::Loading);
        let query = ListRanksQuery {
            kind: self.ranks_kind.get_untracked(),
        };
        match self.gateway().send(query) {
            Ok(items) => {
                self.cache_summaries(&items);
                self.ranks_state.set(LoadState::Ready(items));
            }
            Err(problem) => self.ranks_state.set(LoadState::Error(problem)),
        }
    }

    /// 切换榜单类型并重新拉取。
    pub fn set_ranks_kind(&self, kind: RankKind) {
        self.ranks_kind.set(kind);
        self.load_ranks();
    }

    /// 加载热门搜索词与热门中文标签。
    pub fn load_search_hot(&self) {
        self.search_hot_state.set(LoadState::Loading);
        match self.gateway().send(SearchHotQuery {
            scope: SearchScope::All,
        }) {
            Ok(hot) => self.search_hot_state.set(LoadState::Ready(hot)),
            Err(problem) => self.search_hot_state.set(LoadState::Error(problem)),
        }
    }

    /// 根据已提交输入刷新搜索联想词。
    pub fn update_search_suggest(&self, query: &str) {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            self.search_suggestions.set(Vec::new());
            return;
        }
        match self.gateway().send(SearchSuggestQuery {
            query: trimmed.to_owned(),
            scope: SearchScope::All,
        }) {
            Ok(suggestions) => self.search_suggestions.set(suggestions),
            Err(_) => self.search_suggestions.set(Vec::new()),
        }
    }

    /// 执行关键词搜索。
    pub fn search_videos(&self, query: &str) {
        let trimmed = query.trim().to_owned();
        self.search_query.set(trimmed.clone());
        self.search_results_state.set(LoadState::Loading);
        match self.gateway().send(SearchVideosQuery {
            query: trimmed,
            scope: SearchScope::All,
            page: PageRequest::default(),
        }) {
            Ok(page) => {
                self.cache_summaries(&page.items);
                self.search_results_state.set(LoadState::Ready(page));
            }
            Err(problem) => self.search_results_state.set(LoadState::Error(problem)),
        }
    }

    /// 打开指定视频详情，并同步拉取独立评分与分集评论。
    pub fn open_detail(&self, id: VideoId, initial_ep: Option<EpisodeNumber>) {
        let ep = initial_ep.unwrap_or(EpisodeNumber(1));
        self.active_video_id.set(Some(id));
        self.active_ep.set(ep);
        self.detail_state.set(LoadState::Loading);
        self.rating_state.set(LoadState::Loading);
        self.comments_state.set(LoadState::Loading);

        match self.gateway().send(GetVideoDetailQuery { id }) {
            Ok(detail) => {
                self.cache_title(detail.id, &detail.title);
                self.detail_state.set(LoadState::Ready(detail));
            }
            Err(problem) => self.detail_state.set(LoadState::Error(problem)),
        }

        match self.gateway().send(GetVideoRatingQuery { id }) {
            Ok(rating) => self.rating_state.set(LoadState::Ready(rating)),
            Err(problem) => self.rating_state.set(LoadState::Error(problem)),
        }

        self.load_comments(id, ep);
    }

    /// 切换当前详情分集并按集号隔离刷新评论列表。
    pub fn select_detail_episode(&self, id: VideoId, ep: EpisodeNumber) {
        self.active_ep.set(ep);
        self.load_comments(id, ep);
    }

    /// 拉取指定视频和集号的只读评论。
    pub fn load_comments(&self, id: VideoId, ep: EpisodeNumber) {
        self.comments_state.set(LoadState::Loading);
        match self.gateway().send(ListCommentsQuery {
            id,
            ep,
            page: PageRequest::default(),
        }) {
            Ok(page) => self.comments_state.set(LoadState::Ready(page)),
            Err(problem) => self.comments_state.set(LoadState::Error(problem)),
        }
    }

    /// 拉取本地观看历史记录。
    pub fn load_history(&self) {
        self.history_state.set(LoadState::Loading);
        match self.gateway().send(ListWatchHistoryQuery { limit: 50 }) {
            Ok(items) => {
                self.hydrate_missing_titles(&items);
                self.history_state.set(LoadState::Ready(items));
            }
            Err(problem) => self.history_state.set(LoadState::Error(problem)),
        }
    }

    /// 返回缓存的视频标题，缺失时返回作品编号兜底文案。
    #[must_use]
    pub fn video_title(&self, id: VideoId) -> String {
        self.title_cache
            .with(|map| map.get(&id).cloned())
            .unwrap_or_else(|| format!("作品 #{}", id.0))
    }

    /// 剧本切换或全局刷新时重新拉取当前活跃视图数据。
    pub fn reload_all(&self) {
        self.load_discover();
        self.load_ranks();
        self.load_search_hot();
        let query = self.search_query.get_untracked();
        if !query.trim().is_empty() {
            self.search_videos(&query);
        }
        if let Some(id) = self.active_video_id.get_untracked() {
            let ep = self.active_ep.get_untracked();
            self.open_detail(id, Some(ep));
        }
        self.load_history();
    }

    fn cache_summaries(&self, items: &[VideoSummary]) {
        if items.is_empty() {
            return;
        }
        self.title_cache.update(|map| {
            for item in items {
                map.insert(item.id, item.title.clone());
            }
        });
    }

    fn cache_title(&self, id: VideoId, title: &str) {
        self.title_cache.update(|map| {
            map.insert(id, title.to_owned());
        });
    }

    fn hydrate_missing_titles(&self, items: &[WatchProgress]) {
        for item in items {
            let cached = self
                .title_cache
                .with_untracked(|map| map.contains_key(&item.video_id));
            if !cached
                && let Ok(detail) = self
                    .gateway()
                    .send(GetVideoDetailQuery { id: item.video_id })
            {
                self.cache_title(detail.id, &detail.title);
            }
        }
    }
}
