use std::collections::BTreeSet;

use hg_contracts_library::{
    AppPreferences, DislikeRules, EpisodeWatchStatus, FollowedDrama, NavSection,
    RecordProgressInput, ThemeMode,
};
use hg_library_domain::{
    add_drama_dislike, add_tag_filter, apply_toggle_follow, apply_watch_progress,
    clamp_preferences, episode_watch_status, format_progress_badge, make_tag_filter_id,
    normalize_tag_combo, remove_drama_dislike, remove_tag_filter, upsert_watch_progress,
};
use proptest::prelude::*;

fn arb_progress_input() -> impl Strategy<Value = RecordProgressInput> {
    (
        1_i64..=1000,
        1_u32..=200,
        -100.0_f64..=5000.0,
        0.0_f64..=3600.0,
        1_u32..=250,
    )
        .prop_map(
            |(drama_id, ep_num, position_secs, duration_secs, latest_episode_count)| {
                RecordProgressInput {
                    drama_id,
                    ep_num,
                    position_secs,
                    duration_secs,
                    latest_episode_count,
                }
            },
        )
}

proptest! {
    #[test]
    fn prop_dual_track_progress_is_monotonic_and_clamped(
        inputs in proptest::collection::vec(arb_progress_input(), 1..40),
        base_ts in 1_000_000_i64..=2_000_000_000
    ) {
        let mut current = None;
        let mut prev_max_ep = 0_u32;
        let mut prev_known_count = 0_u32;

        for (idx, mut input) in inputs.into_iter().enumerate() {
            input.drama_id = 42;
            let now_ms = base_ts + i64::try_from(idx).unwrap_or(0) * 1000;
            let next = apply_watch_progress(current.as_ref(), &input, now_ms);

            prop_assert_eq!(next.drama_id, 42);
            prop_assert_eq!(next.current_ep, input.ep_num);
            prop_assert_eq!(next.updated_at_ms, now_ms);
            prop_assert!(next.position_secs >= 0.0);
            prop_assert!(next.position_secs <= next.duration_secs);
            prop_assert!(next.max_watched_ep >= prev_max_ep);
            prop_assert!(next.max_watched_ep >= input.ep_num);
            prop_assert!(next.known_episode_count >= prev_known_count);
            prop_assert!(next.known_episode_count >= input.latest_episode_count);

            prev_max_ep = next.max_watched_ep;
            prev_known_count = next.known_episode_count;
            current = Some(next);
        }
    }

    #[test]
    fn prop_episode_watch_status_detects_rewatch_and_frontier(
        max_ep in 1_u32..=50,
        active_ep in 1_u32..=60,
        query_ep in 1_u32..=60,
    ) {
        let progress = apply_watch_progress(
            None,
            &RecordProgressInput {
                drama_id: 7,
                ep_num: max_ep,
                position_secs: 15.0,
                duration_secs: 120.0,
                latest_episode_count: 60,
            },
            1_000,
        );

        let status = episode_watch_status(Some(&progress), active_ep, query_ep);
        if query_ep == active_ep {
            if active_ep < max_ep {
                prop_assert_eq!(status, EpisodeWatchStatus::RewatchingOld);
            } else {
                prop_assert_eq!(status, EpisodeWatchStatus::Current);
            }
        } else if query_ep <= max_ep {
            prop_assert_eq!(status, EpisodeWatchStatus::Watched);
        } else {
            prop_assert_eq!(status, EpisodeWatchStatus::Unwatched);
        }
    }

    #[test]
    fn prop_update_watermark_clears_after_recording_latest_count(
        watched_ep in 1_u32..=30,
        initial_latest in 1_u32..=30,
        newer_latest in 1_u32..=60,
    ) {
        let first = apply_watch_progress(
            None,
            &RecordProgressInput {
                drama_id: 10,
                ep_num: watched_ep,
                position_secs: 5.0,
                duration_secs: 90.0,
                latest_episode_count: initial_latest,
            },
            500,
        );

        let badge = format_progress_badge(Some(&first), newer_latest);
        let expected_update = newer_latest > initial_latest && newer_latest > watched_ep;
        prop_assert_eq!(
            badge,
            Some((format!("上次看到第 {} 集", watched_ep), expected_update))
        );

        let refreshed = apply_watch_progress(
            Some(&first),
            &RecordProgressInput {
                drama_id: 10,
                ep_num: watched_ep,
                position_secs: 10.0,
                duration_secs: 90.0,
                latest_episode_count: newer_latest,
            },
            600,
        );
        prop_assert!(!refreshed.has_update(newer_latest));
    }

    #[test]
    fn prop_tag_combo_normalization_is_idempotent_and_order_independent(
        tags in proptest::collection::vec("[ \\t\\n\\u{4e00}-\\u{4e10}a-z]{0,8}", 0..16),
    ) {
        let once = normalize_tag_combo(tags.clone());
        let twice = normalize_tag_combo(once.clone());
        prop_assert_eq!(&once, &twice);

        let mut reversed = tags;
        reversed.reverse();
        let from_reversed = normalize_tag_combo(reversed);
        prop_assert_eq!(&once, &from_reversed);
        prop_assert_eq!(make_tag_filter_id(&once), make_tag_filter_id(&from_reversed));

        let unique: BTreeSet<&String> = once.iter().collect();
        prop_assert_eq!(unique.len(), once.len());
        for tag in &once {
            prop_assert!(!tag.is_empty());
            prop_assert_eq!(tag, tag.trim());
        }
        let mut sorted = once.clone();
        sorted.sort();
        prop_assert_eq!(once, sorted);
    }

    #[test]
    fn prop_clamp_preferences_enforces_bounds_and_idempotency(
        playback_rate in -10.0_f32..=10.0,
        volume in -5.0_f32..=5.0,
        offsets in proptest::collection::vec(("route_[0-9]{1,2}", -50.0_f32..=5000.0), 0..64),
    ) {
        let prefs = AppPreferences {
            theme: ThemeMode::Dark,
            last_section: NavSection::Discover,
            discover_category_index: 1,
            discover_sort_index: 1,
            rank_kind_index: 2,
            scroll_offsets: offsets,
            window_bounds: None,
            playback_rate,
            volume,
            muted: false,
        };
        let clamped = clamp_preferences(prefs);
        prop_assert!(clamped.playback_rate >= 0.5 && clamped.playback_rate <= 3.0);
        prop_assert!(clamped.volume >= 0.0 && clamped.volume <= 1.0);
        prop_assert!(clamped.scroll_offsets.len() <= 32);
        let reclamped = clamp_preferences(clamped.clone());
        prop_assert_eq!(clamped, reclamped);
    }
}

#[test]
fn format_progress_badge_returns_none_without_progress() {
    assert_eq!(format_progress_badge(None, 20), None);
}

#[test]
fn dislike_rules_pure_operations_handle_duplicates_and_empty_tags() {
    let empty_err = add_tag_filter(
        &DislikeRules::default(),
        vec!["  ".to_owned(), String::new()],
    );
    assert!(empty_err.is_err());

    let (rules, filter) = add_tag_filter(
        &DislikeRules::default(),
        vec![" 甜宠 ".to_owned(), "都市".to_owned(), "甜宠".to_owned()],
    )
    .expect("valid tag filter");
    assert_eq!(filter.tags, vec!["甜宠".to_owned(), "都市".to_owned()]);
    assert_eq!(rules.tag_filters.len(), 1);

    let (rules_dup, filter_dup) =
        add_tag_filter(&rules, vec!["都市".to_owned(), "甜宠".to_owned()])
            .expect("duplicate tag filter should be idempotent");
    assert_eq!(filter_dup.id, filter.id);
    assert_eq!(rules_dup.tag_filters.len(), 1);

    let rules = add_drama_dislike(&rules_dup, 117);
    let rules = add_drama_dislike(&rules, 117);
    assert_eq!(rules.drama_ids, vec![117]);

    let rules = remove_drama_dislike(&rules, 117);
    assert!(rules.drama_ids.is_empty());

    let rules = remove_tag_filter(&rules, &filter.id);
    assert!(rules.tag_filters.is_empty());
}

#[test]
fn follow_toggle_and_progress_upsert_work_deterministically() {
    let drama = FollowedDrama {
        drama_id: 2833,
        title: "测试剧".to_owned(),
        cover_url: "https://example.com/cover.jpg".to_owned(),
        followed_at_ms: 1000,
        known_episode_count: 17,
    };
    let (list, followed) = apply_toggle_follow(&[], drama.clone());
    assert!(followed);
    assert_eq!(list.len(), 1);

    let (list, followed) = apply_toggle_follow(&list, drama);
    assert!(!followed);
    assert!(list.is_empty());

    let (records, first) = upsert_watch_progress(
        &[],
        &RecordProgressInput {
            drama_id: 2833,
            ep_num: 6,
            position_secs: 45.0,
            duration_secs: 180.0,
            latest_episode_count: 17,
        },
        2000,
    );
    assert_eq!(first.max_watched_ep, 6);

    let (records, second) = upsert_watch_progress(
        &records,
        &RecordProgressInput {
            drama_id: 2833,
            ep_num: 2,
            position_secs: 12.0,
            duration_secs: 180.0,
            latest_episode_count: 17,
        },
        3000,
    );
    assert_eq!(records.len(), 1);
    assert_eq!(second.current_ep, 2);
    assert_eq!(second.max_watched_ep, 6);
}
