use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::Thread;
use std::time::{Duration, Instant};

use hg_contracts_catalog::{
    CategoryKind, CommentRepliesQuery, CommentsQuery, DiscoverQuery, DiscoverSort,
    PreviewBatchQuery, RankKind, RankQuery, SearchQuery, TagSearchQuery,
};
use hg_contracts_core::{ContractError, PageRequest};
use hg_contracts_library::{
    AppPreferences, FollowedDrama, NavSection, RecordProgressInput, ThemeMode,
};
use hg_contracts_media::{CoverVariant, PlaybackTarget};
use hg_gateway_fakes::{FakeGateway, FakeSeed};
use hg_gateway_port::Gateway;

struct ThreadWaker {
    thread: Thread,
}

impl Wake for ThreadWaker {
    fn wake(self: Arc<Self>) {
        self.thread.unpark();
    }
}

fn block_on<F: Future>(fut: F) -> F::Output {
    let mut boxed = Box::pin(fut);
    let waker = Waker::from(Arc::new(ThreadWaker {
        thread: std::thread::current(),
    }));
    let mut cx = Context::from_waker(&waker);
    loop {
        match boxed.as_mut().poll(&mut cx) {
            Poll::Ready(out) => return out,
            Poll::Pending => std::thread::park(),
        }
    }
}

#[test]
fn rich_default_discover_ranks_and_search() {
    let gw = FakeGateway::new(FakeSeed::RichDefault);

    let short_page = block_on(gw.list_discover(DiscoverQuery {
        category: CategoryKind::ShortDrama,
        sort: DiscoverSort::Latest,
        page: PageRequest { page: 1, size: 24 },
        target_visible_count: 24,
        max_refill_pages: 3,
    }))
    .expect("short drama feed");

    let comic_page = block_on(gw.list_discover(DiscoverQuery {
        category: CategoryKind::ComicDrama,
        sort: DiscoverSort::HotWindow,
        page: PageRequest { page: 1, size: 24 },
        target_visible_count: 24,
        max_refill_pages: 3,
    }))
    .expect("comic drama feed");

    let total_dramas = short_page.items.len() + comic_page.items.len();
    assert!(
        total_dramas >= 30,
        "expected >= 30 dramas, got {total_dramas}"
    );
    assert!(
        short_page
            .items
            .iter()
            .any(|c| c.badges.is_new && c.badges.is_original && c.badges.is_hot)
    );

    let hot_rank = block_on(gw.list_rank(RankQuery {
        kind: RankKind::Hot,
    }))
    .expect("hot rank");
    let potential_rank = block_on(gw.list_rank(RankQuery {
        kind: RankKind::Potential,
    }))
    .expect("potential rank");
    let recommend_rank = block_on(gw.list_rank(RankQuery {
        kind: RankKind::Recommend,
    }))
    .expect("recommend rank");
    assert!(!hot_rank.items.is_empty());
    assert!(!potential_rank.items.is_empty());
    assert!(!recommend_rank.items.is_empty());

    let hot_searches = block_on(gw.get_hot_searches()).expect("hot searches");
    let hot_tags = block_on(gw.get_hot_tags()).expect("hot tags");
    assert!(!hot_searches.is_empty());
    assert!(!hot_tags.is_empty());

    let suggest = block_on(gw.suggest_search("长安".to_owned())).expect("suggest search");
    assert!(!suggest.phrases.is_empty());
    assert!(!suggest.matched_dramas.is_empty());

    let search_res = block_on(gw.search_dramas(SearchQuery {
        keyword: "千金".to_owned(),
        page: PageRequest { page: 1, size: 10 },
        target_visible_count: 10,
        max_refill_pages: 2,
    }))
    .expect("search dramas");
    assert!(!search_res.items.is_empty());

    let tag_res = block_on(gw.search_by_tag(TagSearchQuery {
        tag: "漫改".to_owned(),
        page: PageRequest { page: 1, size: 20 },
        target_visible_count: 20,
        max_refill_pages: 2,
    }))
    .expect("search by tag");
    assert!(tag_res.items.len() >= 10);
}

#[test]
fn rich_default_detail_comments_media_and_cache() {
    let gw = FakeGateway::new(FakeSeed::RichDefault);

    let detail = block_on(gw.get_drama_detail(101)).expect("drama 101 detail");
    assert_eq!(detail.id, 101);
    assert_eq!(
        detail.episodes.len(),
        usize::try_from(detail.episode_count).unwrap_or(0)
    );
    assert!(detail.rating_count.is_some());

    let missing_err = block_on(gw.get_drama_detail(999_999)).expect_err("missing drama");
    assert!(!missing_err.is_retryable());

    let ep1_comments = block_on(gw.list_comments(CommentsQuery {
        drama_id: 101,
        ep_num: 1,
        page: PageRequest { page: 1, size: 5 },
    }))
    .expect("ep 1 comments");
    let ep2_comments = block_on(gw.list_comments(CommentsQuery {
        drama_id: 101,
        ep_num: 2,
        page: PageRequest { page: 1, size: 5 },
    }))
    .expect("ep 2 comments");
    assert_eq!(ep1_comments.ep_num, 1);
    assert_eq!(ep2_comments.ep_num, 2);
    let ep1_ids: HashSet<i64> = ep1_comments.items.iter().map(|c| c.id).collect();
    let ep2_ids: HashSet<i64> = ep2_comments.items.iter().map(|c| c.id).collect();
    assert!(ep1_ids.is_disjoint(&ep2_ids));

    let first_comment = ep1_comments.items.first().expect("pinned comment");
    let replies = block_on(gw.list_comment_replies(CommentRepliesQuery {
        drama_id: 101,
        comment_id: first_comment.id,
        page: PageRequest { page: 1, size: 4 },
    }))
    .expect("comment replies");
    assert_eq!(replies.items.len(), 4);
    assert!(replies.page_info.has_more());

    let previews = block_on(gw.resolve_previews(PreviewBatchQuery {
        drama_ids: vec![101, 102, 121],
    }))
    .expect("resolve previews");
    assert_eq!(previews.len(), 3);

    let too_many_previews = block_on(gw.resolve_previews(PreviewBatchQuery {
        drama_ids: (101..=125).collect(),
    }));
    assert!(matches!(
        too_many_previews,
        Err(ContractError::InvalidInput(_))
    ));

    let playback = block_on(gw.resolve_playback(PlaybackTarget::Video { drama_id: 101 }))
        .expect("resume playback from saved progress");
    assert_eq!(playback.ep_num, 5);
    assert!(playback.proxy_url.contains("/101/5.m3u8"));

    let cover_thumb = gw.resolve_cover_url("raw://101".to_owned(), CoverVariant::Thumb);
    let cover_full = gw.resolve_cover_url("raw://101".to_owned(), CoverVariant::Full);
    assert!(cover_thumb.contains("/thumb"));
    assert!(cover_full.contains("/full"));

    let stats_before = block_on(gw.get_cache_stats()).expect("cache stats");
    assert!(stats_before.total_bytes() > 0);
    let stats_after = block_on(gw.clear_cache()).expect("clear cache");
    assert_eq!(stats_after.total_bytes(), 0);
    assert_eq!(stats_after.max_quota_bytes, stats_before.max_quota_bytes);
}

#[test]
fn library_mutations_filter_catalog_and_persist_in_gateway_state() {
    let gw = FakeGateway::new(FakeSeed::RichDefault);

    let snapshot = block_on(gw.add_dislike_drama(101)).expect("dislike 101");
    assert!(snapshot.dislikes.drama_ids.contains(&101));

    let filter = block_on(gw.add_dislike_tag_filter(vec!["漫改".to_owned(), "喜剧".to_owned()]))
        .expect("add combo tag filter");
    assert_eq!(filter.tags, vec!["喜剧".to_owned(), "漫改".to_owned()]);

    let short_feed = block_on(gw.list_discover(DiscoverQuery {
        category: CategoryKind::ShortDrama,
        sort: DiscoverSort::Latest,
        page: PageRequest { page: 1, size: 24 },
        target_visible_count: 24,
        max_refill_pages: 2,
    }))
    .expect("short feed filtered");
    assert!(!short_feed.items.iter().any(|c| c.id == 101));
    assert!(short_feed.filtered_out_count >= 1);

    let comic_feed = block_on(gw.list_discover(DiscoverQuery {
        category: CategoryKind::ComicDrama,
        sort: DiscoverSort::Latest,
        page: PageRequest { page: 1, size: 24 },
        target_visible_count: 24,
        max_refill_pages: 2,
    }))
    .expect("comic feed filtered");
    assert!(
        !comic_feed
            .items
            .iter()
            .any(|c| c.tags.contains(&"漫改".to_owned()) && c.tags.contains(&"喜剧".to_owned()))
    );

    let followed = block_on(gw.toggle_follow(FollowedDrama {
        drama_id: 103,
        title: "云端心动信号".to_owned(),
        cover_url: "cover".to_owned(),
        followed_at_ms: 0,
        known_episode_count: 16,
    }))
    .expect("follow 103");
    assert!(followed);

    let progress = block_on(gw.record_watch_progress(RecordProgressInput {
        drama_id: 103,
        ep_num: 10,
        position_secs: 999.0,
        duration_secs: 180.0,
        latest_episode_count: 16,
    }))
    .expect("record progress 103");
    assert_eq!(progress.position_secs, 180.0);
    assert_eq!(progress.max_watched_ep, 10);

    let prefs = block_on(gw.save_preferences(AppPreferences {
        theme: ThemeMode::Dark,
        last_section: NavSection::Settings,
        discover_category_index: 1,
        discover_sort_index: 1,
        rank_kind_index: 1,
        scroll_offsets: vec![("rank".to_owned(), 400.0)],
        window_bounds: None,
        playback_rate: 5.0,
        volume: 2.0,
        muted: false,
    }))
    .expect("save prefs");
    assert_eq!(prefs.playback_rate, 3.0);
    assert_eq!(prefs.volume, 1.0);

    let after_restore = block_on(gw.remove_dislike_drama(101)).expect("undislike 101");
    assert!(!after_restore.dislikes.drama_ids.contains(&101));

    let after_rm_filter =
        block_on(gw.remove_dislike_tag_filter(filter.id)).expect("remove combo filter");
    assert!(after_rm_filter.dislikes.tag_filters.is_empty());
}

#[test]
fn empty_and_sparse_seeds_expose_boundary_states() {
    let empty_gw = FakeGateway::new(FakeSeed::Empty);
    let empty_feed = block_on(empty_gw.list_discover(DiscoverQuery {
        category: CategoryKind::ShortDrama,
        sort: DiscoverSort::Latest,
        page: PageRequest { page: 1, size: 12 },
        target_visible_count: 12,
        max_refill_pages: 3,
    }))
    .expect("empty feed");
    assert!(empty_feed.items.is_empty());
    assert!(empty_feed.exhausted);
    assert_eq!(
        block_on(empty_gw.get_cache_stats())
            .expect("empty stats")
            .total_bytes(),
        0
    );

    let sparse_gw = FakeGateway::new(FakeSeed::Sparse);
    let sparse_feed = block_on(sparse_gw.list_discover(DiscoverQuery {
        category: CategoryKind::ShortDrama,
        sort: DiscoverSort::Latest,
        page: PageRequest { page: 1, size: 12 },
        target_visible_count: 12,
        max_refill_pages: 3,
    }))
    .expect("sparse feed");
    assert_eq!(sparse_feed.items.len(), 2);
    assert!(sparse_feed.exhausted);
}

#[test]
fn heavy_filter_refill_and_fault_injection_behave_deterministically() {
    let refill_gw = FakeGateway::new(FakeSeed::HeavyFilterRefill);
    let page = block_on(refill_gw.list_discover(DiscoverQuery {
        category: CategoryKind::ShortDrama,
        sort: DiscoverSort::Latest,
        page: PageRequest { page: 1, size: 5 },
        target_visible_count: 6,
        max_refill_pages: 4,
    }))
    .expect("heavy filter refill");
    assert!(page.fetched_pages > 1);
    assert!(page.filtered_out_count > 0);
    assert!(!page.items.is_empty());

    let net_err_gw = FakeGateway::new(FakeSeed::NetworkError);
    let err = block_on(net_err_gw.list_rank(RankQuery {
        kind: RankKind::Hot,
    }))
    .expect_err("network error seed fails");
    assert!(err.is_retryable());
    net_err_gw.clear_faults();
    let recovered = block_on(net_err_gw.list_rank(RankQuery {
        kind: RankKind::Hot,
    }))
    .expect("recovers");
    assert!(!recovered.items.is_empty());

    let delayed_gw = FakeGateway::new(FakeSeed::Sparse).with_delay_ms(15);
    delayed_gw.fail_next(2);
    assert!(block_on(delayed_gw.get_hot_searches()).is_err());
    assert!(block_on(delayed_gw.get_hot_tags()).is_err());

    let start = Instant::now();
    let tags = block_on(delayed_gw.get_hot_tags()).expect("succeeds after fail_next");
    assert!(!tags.is_empty());
    assert!(start.elapsed() >= Duration::from_millis(10));
}
