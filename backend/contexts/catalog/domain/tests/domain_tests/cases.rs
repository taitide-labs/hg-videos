//! Golden fixture replay, direct GET whitelist, and proptest verification for `hg-catalog-domain`.

use hg_catalog_domain::{
    FilterRefillAccumulator, SearchResponse, UpstreamEnvelope, VideoDetailResponse,
    VideoListResponse, canonicalize_public_path, compute_badges, format_episode_status,
    format_play_count, is_direct_public_get_eligible, is_drama_hidden,
    requires_dynamic_channel_for_sort,
};
use hg_contracts_catalog::DramaCard;
use hg_contracts_core::PageInfo;
use hg_contracts_library::{DislikeRules, DislikeTagFilter};
use proptest::prelude::*;

const FIXTURE_CATEGORY_HOT: &str =
    include_str!("../../../../../fixtures/upstream/category-hot-window.json");
const FIXTURE_VIDEO_117: &str =
    include_str!("../../../../../fixtures/upstream/video-117-detail.json");
const FIXTURE_SEARCH_RESULT: &str =
    include_str!("../../../../../fixtures/upstream/search-result.json");

#[test]
fn golden_fixture_category_hot_window_maps_cleanly() {
    let envelope: UpstreamEnvelope<VideoListResponse> =
        serde_json::from_str(FIXTURE_CATEGORY_HOT).expect("fixture json must parse");
    assert_eq!(envelope.status, 1);
    let data = envelope.data.expect("data must be present");
    let (cards, page_info) = data.into_cards_and_page(1_797_008_732);

    assert_eq!(cards.len(), 2);
    assert_eq!(page_info.page, 1);
    assert_eq!(page_info.pages, 1033);
    assert_eq!(page_info.size, 2);
    assert_eq!(page_info.total, 2066);
    assert!(page_info.has_more());

    let first = cards.first().expect("first card");
    assert_eq!(first.id, 2833);
    assert_eq!(first.episode_count, 17);
    assert_eq!(first.episode_status_label, "更新至 17 集");
    assert_eq!(first.play_count, 50_427_044);
    assert_eq!(first.play_count_label, "5042.7w");
    assert!(first.badges.is_hot);
    assert!(!first.badges.is_original);
    assert!(!first.badges.is_new);
    assert_eq!(first.author_name, "黄果官方");

    let second = cards.get(1).expect("second card");
    assert_eq!(second.id, 11734);
    assert!(second.badges.is_hot);
    assert!(second.badges.is_original);
    assert_eq!(second.tags, vec!["都市", "甜宠", "乱伦", "姐弟"]);
}

#[test]
fn golden_fixture_video_117_detail_maps_cleanly() {
    let envelope: UpstreamEnvelope<VideoDetailResponse> =
        serde_json::from_str(FIXTURE_VIDEO_117).expect("detail fixture must parse");
    assert_eq!(envelope.status, 1);
    let data = envelope.data.expect("detail data must be present");
    let detail = data.to_drama_detail(Some(421), 1_797_008_732);

    assert_eq!(detail.id, 117);
    assert_eq!(detail.title, "高三爱情故事");
    assert_eq!(detail.episode_count, 48);
    assert_eq!(detail.episodes.len(), 48);
    assert_eq!(detail.rating_count, Some(421));
    assert_eq!(detail.play_count, 48_868_961);
    assert_eq!(detail.like_count, 480_720);
    assert_eq!(detail.collect_count, 150_887);
    assert_eq!(detail.comment_count, 2894);
    assert_eq!(detail.author_name, "黄果官方");
    assert!(detail.badges.is_hot);
    assert!(detail.badges.is_original);

    let first_ep = detail.episodes.first().expect("first episode");
    assert_eq!(first_ep.ep_num, 1);
    assert_eq!(first_ep.duration_secs, 820);
    assert_eq!(first_ep.title, "第1集");
}

#[test]
fn golden_fixture_search_result_maps_cleanly() {
    let envelope: UpstreamEnvelope<SearchResponse> =
        serde_json::from_str(FIXTURE_SEARCH_RESULT).expect("search fixture must parse");
    assert_eq!(envelope.status, 1);
    let data = envelope.data.expect("search data must be present");
    assert_eq!(data.engine, "vector");
    assert_eq!(data.keyword, "神瞳");

    let (cards, page_info) = data.into_cards_and_page(1_797_008_732);
    assert_eq!(cards.len(), 1);
    assert!(!page_info.has_more());

    let first = cards.first().expect("matched card");
    assert_eq!(first.id, 12);
    assert_eq!(first.title, "神瞳觉醒 第一季");
    assert!(first.is_finished);
    assert_eq!(first.episode_status_label, "全 21 集");
    assert_eq!(first.play_count_label, "6749.2w");
    assert_eq!(first.author_name, "何为");
}

#[test]
fn direct_get_accepts_whitelisted_paths_and_params() {
    let valid = [
        "/api/search/hot",
        "/api/search/tags/hot",
        "/api/search/suggest?q=%E7%A5%9E%E7%9E%B3",
        "/api/videos/category/ai-duanju?page=1&size=24&sort=new",
        "/api/videos?cate_id=24&is_original=1&page=1&size=24",
    ];
    for path in valid {
        assert!(is_direct_public_get_eligible(path), "should allow {path}");
    }
}

#[test]
fn direct_get_rejects_disallowed_paths_and_params() {
    let too_long_q = format!("/api/search/suggest?q={}", "a".repeat(201));
    let invalid = [
        "/api/videos/117",
        "/api/videos/category/",
        "/api/videos/category/a/b",
        "/api/videos?page=0",
        "/api/videos?page=01",
        "/api/videos?page=12345678901",
        "/api/videos?page=1;size=24",
        "/api/videos?page=1&page=2",
        "/api/videos?sort=popular",
        "/api/videos?sort=random",
        "/api/videos?sort=rand",
        "/api/videos?is_original=2",
        "/api/videos?unknown=1",
        "/api/search/suggest?q=hello%0Aworld",
        too_long_q.as_str(),
    ];
    for path in invalid {
        assert!(!is_direct_public_get_eligible(path), "should reject {path}");
    }
}

#[test]
fn canonicalize_and_dynamic_sort_detection() {
    assert_eq!(
        canonicalize_public_path("/api/videos/category/ai-duanju?sort=new&page=1&size=24"),
        "/api/videos/category/ai-duanju?page=1&size=24&sort=new"
    );
    assert_eq!(
        canonicalize_public_path("/api/search/hot"),
        "/api/search/hot"
    );

    assert!(requires_dynamic_channel_for_sort("/api/videos?sort=random"));
    assert!(requires_dynamic_channel_for_sort(
        "/api/videos?page=1&sort=rand"
    ));
    assert!(!requires_dynamic_channel_for_sort("/api/videos?sort=new"));
}

#[test]
fn formatting_and_badge_helpers_match_spec() {
    assert_eq!(format_play_count(9_999), "9999");
    assert_eq!(format_play_count(10_000), "1.0w");
    assert_eq!(format_play_count(125_400), "12.5w");

    assert_eq!(format_episode_status(true, 21), "全 21 集");
    assert_eq!(format_episode_status(false, 17), "更新至 17 集");

    let badges = compute_badges(1, 1, 1_000_000, 1_259_199);
    assert!(badges.is_new);
    assert!(badges.is_original);
    assert!(badges.is_hot);

    let expired_new = compute_badges(0, 0, 1_000_000, 1_259_200);
    assert!(!expired_new.is_new);
    assert!(!expired_new.is_original);
    assert!(!expired_new.is_hot);
}

fn make_card(id: i64, tags: Vec<String>) -> DramaCard {
    DramaCard {
        id,
        title: format!("Drama {id}"),
        description: String::new(),
        cover_url: String::new(),
        raw_cover_url: String::new(),
        episode_count: 1,
        total_episodes: 10,
        is_finished: false,
        episode_status_label: "更新至 1 集".to_owned(),
        score: 9.0,
        tags,
        play_count: 100,
        play_count_label: "100".to_owned(),
        badges: compute_badges(0, 0, 0, 1_000),
        last_ep_at: 0,
        new_at: 0,
        author_name: String::new(),
    }
}

proptest! {
    #[test]
    fn prop_is_drama_hidden_order_independent_and_inclusion_based(
        drama_id in 1i64..1000,
        mut drama_tags in prop::collection::vec("[a-z]{1,6}", 0..8),
        filter_tags in prop::collection::vec("[a-z]{1,6}", 1..4),
    ) {
        let rules = DislikeRules {
            drama_ids: Vec::new(),
            tag_filters: vec![DislikeTagFilter {
                id: "f1".to_owned(),
                tags: filter_tags.clone(),
            }],
        };

        let expected = filter_tags.iter().all(|req| drama_tags.contains(req));
        let hidden_original = is_drama_hidden(drama_id, &drama_tags, &rules);
        prop_assert_eq!(hidden_original, expected);

        drama_tags.reverse();
        let hidden_reversed = is_drama_hidden(drama_id, &drama_tags, &rules);
        prop_assert_eq!(hidden_reversed, hidden_original);

        let mut reversed_filter_tags = filter_tags;
        reversed_filter_tags.reverse();
        let reversed_rules = DislikeRules {
            drama_ids: Vec::new(),
            tag_filters: vec![DislikeTagFilter {
                id: "f1".to_owned(),
                tags: reversed_filter_tags,
            }],
        };
        prop_assert_eq!(
            is_drama_hidden(drama_id, &drama_tags, &reversed_rules),
            hidden_original
        );
    }

    #[test]
    fn prop_filter_refill_never_exceeds_max_pages_and_stops_early(
        target_visible in 1usize..30,
        max_refill_pages in 1u32..8,
        total_upstream_pages in 1u32..12,
        page_size in 1usize..10,
        hide_every_n in 1usize..6,
    ) {
        let mut acc = FilterRefillAccumulator::new(target_visible, max_refill_pages);
        let rules = DislikeRules {
            drama_ids: Vec::new(),
            tag_filters: vec![DislikeTagFilter {
                id: "blocked".to_owned(),
                tags: vec!["blocked".to_owned()],
            }],
        };

        let mut current_page = 1u32;
        let mut next_id = 1i64;
        loop {
            let mut items = Vec::with_capacity(page_size);
            for offset in 0..page_size {
                let tags = if offset % hide_every_n == 0 {
                    vec!["blocked".to_owned()]
                } else {
                    vec!["ok".to_owned()]
                };
                items.push(make_card(next_id, tags));
                next_id += 1;
            }
            let page_info = PageInfo {
                page: current_page,
                pages: total_upstream_pages,
                size: u32::try_from(page_size).unwrap_or(1),
                total: u64::from(total_upstream_pages) * u64::try_from(page_size).unwrap_or(1),
            };

            let visible_before = acc.visible.len();
            acc.ingest_page(items, page_info, &rules);

            if !acc.should_fetch_next(page_info) {
                if acc.visible.len() >= target_visible {
                    prop_assert!(visible_before < target_visible);
                }
                break;
            }
            current_page += 1;
        }

        prop_assert!(acc.fetched_pages <= max_refill_pages);
        prop_assert!(acc.fetched_pages <= total_upstream_pages);

        let feed = acc.into_feed_page();
        prop_assert!(feed.fetched_pages <= max_refill_pages);
    }
}
