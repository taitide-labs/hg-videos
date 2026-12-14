//! Unit tests for `HoverPreviewMachine` and `PlayerModel` invariants.

use hg_contracts_catalog::PreviewStreamItem;

use crate::hover_preview::{ActivePreview, HoverPreviewMachine, MAX_PREVIEW_BATCH_SIZE};
use crate::player_model::{LONG_PRESS_BOOST_RATE, PlayerModel, SPEED_STEPS};

#[test]
fn hover_preview_chunking_deduplicates_and_caps_at_20() {
    let mut ids: Vec<i64> = (1..=45).collect();
    ids.extend([1, 2, 3, 20, 45]);

    let chunks = HoverPreviewMachine::chunk_preview_ids(&ids);
    assert_eq!(chunks.len(), 3);
    assert!(chunks.iter().all(|c| c.len() <= MAX_PREVIEW_BATCH_SIZE));
    assert_eq!(chunks.first().map(Vec::len), Some(20));
    assert_eq!(chunks.get(1).map(Vec::len), Some(20));
    assert_eq!(chunks.get(2).map(Vec::len), Some(5));
}

#[test]
fn hover_preview_scroll_suppression_clears_and_blocks_intents() {
    let mut machine = HoverPreviewMachine::new();
    machine.cache_urls(&[PreviewStreamItem {
        drama_id: 101,
        proxy_url: "http://127.0.0.1:9999/preview/101.m3u8".to_owned(),
        expires_at_ms: 9_999_999_999,
    }]);

    let token = machine.begin_hover(101);
    assert!(token.is_some());
    let committed = token.and_then(|t| machine.commit_hover(101, t));
    assert_eq!(
        committed,
        Some(ActivePreview {
            drama_id: 101,
            proxy_url: "http://127.0.0.1:9999/preview/101.m3u8".to_owned(),
        })
    );
    assert_eq!(machine.active_drama_id(), Some(101));

    machine.on_scroll_start();
    assert!(machine.is_scroll_suppressed());
    assert_eq!(machine.active_drama_id(), None);
    assert_eq!(machine.pending_drama_id(), None);
    assert_eq!(machine.begin_hover(101), None);

    machine.on_scroll_end();
    assert!(!machine.is_scroll_suppressed());
    assert!(machine.begin_hover(101).is_some());
}

#[test]
fn hover_preview_stale_intent_and_leave_cancel_safely() {
    let mut machine = HoverPreviewMachine::new();
    machine.cache_urls(&[
        PreviewStreamItem {
            drama_id: 1,
            proxy_url: "http://127.0.0.1:9999/1.m3u8".to_owned(),
            expires_at_ms: 9_999_999_999,
        },
        PreviewStreamItem {
            drama_id: 2,
            proxy_url: "http://127.0.0.1:9999/2.m3u8".to_owned(),
            expires_at_ms: 9_999_999_999,
        },
    ]);

    let t1 = machine.begin_hover(1);
    let t2 = machine.begin_hover(2);
    assert!(t1.is_some() && t2.is_some());

    assert_eq!(t1.and_then(|t| machine.commit_hover(1, t)), None);

    machine.end_hover(2);
    assert_eq!(t2.and_then(|t| machine.commit_hover(2, t)), None);
    assert_eq!(machine.active_drama_id(), None);
}

#[test]
fn player_model_speed_ladder_and_reset_follow_bilibili_steps() {
    let mut model = PlayerModel::new(0.8, 1.0, false);
    assert!((model.rate - 1.0).abs() < f32::EPSILON);

    assert!((model.speed_down() - 0.75).abs() < f32::EPSILON);
    assert!((model.speed_down() - 0.5).abs() < f32::EPSILON);
    assert!((model.speed_down() - 0.5).abs() < f32::EPSILON);

    for expected in SPEED_STEPS.iter().skip(1) {
        let actual = model.speed_up();
        assert!((actual - expected).abs() < f32::EPSILON);
    }
    assert!((model.speed_up() - 3.0).abs() < f32::EPSILON);

    assert!((model.reset_speed() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn player_model_long_press_boost_preserves_prior_rate() {
    let mut model = PlayerModel::new(1.0, 1.25, false);
    assert!(!model.is_boosting());

    let boosted = model.start_long_press_boost();
    assert!((boosted - LONG_PRESS_BOOST_RATE).abs() < f32::EPSILON);
    assert!(model.is_boosting());

    let still_boosted = model.start_long_press_boost();
    assert!((still_boosted - LONG_PRESS_BOOST_RATE).abs() < f32::EPSILON);

    let restored = model.end_long_press_boost();
    assert!((restored - 1.25).abs() < f32::EPSILON);
    assert!(!model.is_boosting());
}

#[test]
fn player_model_seek_volume_mute_and_pause_invariants() {
    let mut model = PlayerModel::new(0.5, 1.0, true);
    model.duration_secs = 120.0;

    assert!((model.seek_by(30.0) - 30.0).abs() < f64::EPSILON);
    assert!((model.seek_by(-50.0) - 0.0).abs() < f64::EPSILON);
    assert!((model.seek_by(200.0) - 120.0).abs() < f64::EPSILON);

    assert!(model.muted);
    let vol = model.adjust_volume(0.1);
    assert!((vol - 0.6).abs() < 1e-5);
    assert!(!model.muted);

    assert!((model.adjust_volume(1.0) - 1.0).abs() < f32::EPSILON);
    assert!((model.adjust_volume(-2.0) - 0.0).abs() < f32::EPSILON);

    assert!(model.toggle_mute());
    assert!(!model.toggle_mute());
    assert!(model.toggle_pause());
    assert!(!model.toggle_pause());
}

#[test]
fn player_model_vertical_swipe_and_timecode_formatting() {
    assert_eq!(
        PlayerModel::vertical_swipe_episode(-80.0, 64.0, 3, 10),
        Some(4)
    );
    assert_eq!(
        PlayerModel::vertical_swipe_episode(-80.0, 64.0, 10, 10),
        None
    );
    assert_eq!(
        PlayerModel::vertical_swipe_episode(80.0, 64.0, 3, 10),
        Some(2)
    );
    assert_eq!(PlayerModel::vertical_swipe_episode(80.0, 64.0, 1, 10), None);
    assert_eq!(PlayerModel::vertical_swipe_episode(20.0, 64.0, 3, 10), None);

    assert_eq!(PlayerModel::format_timecode(-5.0), "00:00");
    assert_eq!(PlayerModel::format_timecode(f64::NAN), "00:00");
    assert_eq!(PlayerModel::format_timecode(0.0), "00:00");
    assert_eq!(PlayerModel::format_timecode(65.9), "01:05");
    assert_eq!(PlayerModel::format_timecode(600.0), "10:00");
}
