use contracts_catalog::types::{EpisodeNumber, VideoId};
use contracts_core::ProblemDetails;
use contracts_playback::types::{PlaybackManifest, StreamCodec, StreamSource};

use super::{
    DesktopKey, GestureCommit, GestureLock, GestureSessionStart, GestureUpdate, PlaybackAction,
    PlaybackEvent, PlaybackMachine, PlaybackSpeed, PlaybackState, SOURCE_MAX_AGE_MS,
    TouchGestureRecognizer,
};

fn make_manifest(
    video_id: VideoId,
    ep: EpisodeNumber,
    with_hevc: bool,
    ttl_ms: u64,
) -> PlaybackManifest {
    let resolved_at_ms = 1_797_000_000_000;
    let expires_at_ms = resolved_at_ms + ttl_ms;
    PlaybackManifest {
        video_id,
        ep,
        main: StreamSource {
            url: format!("fake://hls/main/{}/ep{}.m3u8", video_id.0, ep.0),
            codec: StreamCodec::H264MpegTs,
            expires_at_ms,
            requires_cdn_auth: true,
        },
        hevc: with_hevc.then(|| StreamSource {
            url: format!("fake://hls/hevc/{}/ep{}.m3u8", video_id.0, ep.0),
            codec: StreamCodec::HevcFmp4,
            expires_at_ms,
            requires_cdn_auth: true,
        }),
        preview: None,
        resolved_at_ms,
    }
}

#[test]
fn drops_stale_manifest_response_on_rapid_episode_switch() {
    let mut fsm = PlaybackMachine::new(true);
    let a1 = fsm.transition(PlaybackEvent::SelectEpisode {
        video_id: VideoId(1001),
        ep: EpisodeNumber(1),
        duration_seconds: 185,
        start_position_seconds: 0,
    });
    assert_eq!(fsm.state, PlaybackState::Resolving);
    assert_eq!(fsm.request_seq, 1);
    assert_eq!(a1.len(), 1);

    let a2 = fsm.transition(PlaybackEvent::SelectEpisode {
        video_id: VideoId(1001),
        ep: EpisodeNumber(2),
        duration_seconds: 210,
        start_position_seconds: 15,
    });
    assert_eq!(fsm.request_seq, 2);
    assert!(matches!(
        a2.first(),
        Some(PlaybackAction::ResolveManifest {
            seq: 2,
            ep: EpisodeNumber(2),
            ..
        })
    ));

    let stale_actions = fsm.transition(PlaybackEvent::ManifestResolved {
        seq: 1,
        manifest: make_manifest(VideoId(1001), EpisodeNumber(1), true, 180_000),
    });
    assert!(stale_actions.is_empty());
    assert_eq!(fsm.state, PlaybackState::Resolving);
    assert_eq!(fsm.ep, Some(EpisodeNumber(2)));

    let stale_fail = fsm.transition(PlaybackEvent::ManifestFailed {
        seq: 1,
        problem: ProblemDetails::network("stale error"),
    });
    assert!(stale_fail.is_empty());
    assert_eq!(fsm.state, PlaybackState::Resolving);

    let fresh_actions = fsm.transition(PlaybackEvent::ManifestResolved {
        seq: 2,
        manifest: make_manifest(VideoId(1001), EpisodeNumber(2), false, 180_000),
    });
    assert_eq!(fsm.state, PlaybackState::Buffering);
    assert!(!fsm.using_hevc);
    assert_eq!(fsm.codec_label(), "H.264 高清");
    assert!(matches!(
        fresh_actions.first(),
        Some(PlaybackAction::LoadStream {
            codec: StreamCodec::H264MpegTs,
            position_seconds: 15,
            ..
        })
    ));
}

#[test]
fn handles_hevc_decode_fallback_and_retry_recovery() {
    let mut fsm = PlaybackMachine::new(true);
    let _resolve = fsm.transition(PlaybackEvent::SelectEpisode {
        video_id: VideoId(1001),
        ep: EpisodeNumber(1),
        duration_seconds: 185,
        start_position_seconds: 12,
    });
    let _load = fsm.transition(PlaybackEvent::ManifestResolved {
        seq: 1,
        manifest: make_manifest(VideoId(1001), EpisodeNumber(1), true, 180_000),
    });
    assert!(fsm.using_hevc);
    assert_eq!(fsm.codec_label(), "HEVC 超清");

    let fallback = fsm.transition(PlaybackEvent::DecodeFailed {
        problem: ProblemDetails::network("hevc decoder error"),
    });
    assert_eq!(fsm.state, PlaybackState::Buffering);
    assert!(!fsm.using_hevc);
    assert!(!fsm.prefer_hevc);
    assert_eq!(fsm.codec_label(), "H.264 高清");
    assert!(matches!(
        fallback.first(),
        Some(PlaybackAction::LoadStream {
            codec: StreamCodec::H264MpegTs,
            position_seconds: 12,
            ..
        })
    ));

    let fatal = fsm.transition(PlaybackEvent::DecodeFailed {
        problem: ProblemDetails::network("main stream decoder error"),
    });
    assert!(fatal.is_empty());
    assert_eq!(fsm.state, PlaybackState::Failed);
    assert!(fsm.error.is_some());

    let retry = fsm.transition(PlaybackEvent::Retry);
    assert_eq!(fsm.state, PlaybackState::Resolving);
    assert_eq!(fsm.request_seq, 2);
    assert!(retry.len() == 1);
}

#[test]
fn triggers_silent_source_refresh_before_expiry_and_preserves_anchor() {
    let mut fsm = PlaybackMachine::new(true);
    let _s = fsm.transition(PlaybackEvent::SelectEpisode {
        video_id: VideoId(1001),
        ep: EpisodeNumber(1),
        duration_seconds: 185,
        start_position_seconds: 0,
    });
    let _l = fsm.transition(PlaybackEvent::ManifestResolved {
        seq: 1,
        manifest: make_manifest(VideoId(1001), EpisodeNumber(1), true, 45_000),
    });
    let _p = fsm.transition(PlaybackEvent::FirstFrameReady);
    assert_eq!(fsm.state, PlaybackState::Playing);

    let tick_actions = fsm.transition(PlaybackEvent::Tick {
        elapsed_seconds: 25,
        now_ms: 1_797_000_025_000,
    });
    assert_eq!(fsm.position_seconds, 25);
    assert_eq!(fsm.state, PlaybackState::RefreshingSource);
    assert!(matches!(
        tick_actions.first(),
        Some(PlaybackAction::ResolveManifest { seq: 2, .. })
    ));

    let resumed = fsm.transition(PlaybackEvent::ManifestResolved {
        seq: 2,
        manifest: make_manifest(VideoId(1001), EpisodeNumber(1), true, 10_800_000),
    });
    assert_eq!(fsm.state, PlaybackState::Playing);
    assert_eq!(fsm.position_seconds, 25);
    assert!(matches!(
        resumed.first(),
        Some(PlaybackAction::LoadStream {
            position_seconds: 25,
            ..
        })
    ));

    let max_age_tick = fsm.transition(PlaybackEvent::Tick {
        elapsed_seconds: 10,
        now_ms: 1_797_000_000_000 + SOURCE_MAX_AGE_MS,
    });
    assert_eq!(fsm.state, PlaybackState::RefreshingSource);
    assert!(matches!(
        max_age_tick.first(),
        Some(PlaybackAction::ResolveManifest { seq: 3, .. })
    ));

    let refresh_err = fsm.transition(PlaybackEvent::ManifestFailed {
        seq: 3,
        problem: ProblemDetails::network("refresh failed"),
    });
    assert!(refresh_err.is_empty());
    assert_eq!(fsm.state, PlaybackState::Failed);
}

fn start_playing_machine(duration_seconds: u32) -> PlaybackMachine {
    let mut fsm = PlaybackMachine::new(true);
    let _s = fsm.transition(PlaybackEvent::SelectEpisode {
        video_id: VideoId(1001),
        ep: EpisodeNumber(1),
        duration_seconds,
        start_position_seconds: 0,
    });
    let _l = fsm.transition(PlaybackEvent::ManifestResolved {
        seq: 1,
        manifest: make_manifest(VideoId(1001), EpisodeNumber(1), true, 10_800_000),
    });
    let _f = fsm.transition(PlaybackEvent::FirstFrameReady);
    fsm
}

#[test]
fn transitions_play_pause_seek_and_speed_cycle() {
    let mut fsm = start_playing_machine(100);
    assert_eq!(fsm.state, PlaybackState::Playing);

    let _k_space = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::Space));
    assert_eq!(fsm.state, PlaybackState::Paused);
    let _k_space2 = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::Space));
    assert_eq!(fsm.state, PlaybackState::Playing);

    let _sb = fsm.transition(PlaybackEvent::SeekBegin);
    assert_eq!(fsm.state, PlaybackState::Seeking);
    let _sp = fsm.transition(PlaybackEvent::SeekPreview {
        target_seconds: 999,
    });
    assert_eq!(fsm.position_seconds, 100);
    let sc = fsm.transition(PlaybackEvent::SeekCommit { target_seconds: 40 });
    assert_eq!(fsm.state, PlaybackState::Buffering);
    assert_eq!(fsm.position_seconds, 40);
    assert!(matches!(
        sc.first(),
        Some(PlaybackAction::SeekStream {
            position_seconds: 40
        })
    ));
    let _f2 = fsm.transition(PlaybackEvent::FirstFrameReady);

    let _c1 = fsm.transition(PlaybackEvent::CycleSpeed);
    assert_eq!(fsm.speed, PlaybackSpeed::S1_25);
    let _c2 = fsm.transition(PlaybackEvent::CycleSpeed);
    assert_eq!(fsm.speed, PlaybackSpeed::S1_5);
    let _c3 = fsm.transition(PlaybackEvent::CycleSpeed);
    assert_eq!(fsm.speed, PlaybackSpeed::S2_0);
    let _c4 = fsm.transition(PlaybackEvent::CycleSpeed);
    assert_eq!(fsm.speed, PlaybackSpeed::S0_5);
    let _c5 = fsm.transition(PlaybackEvent::CycleSpeed);
    assert_eq!(fsm.speed, PlaybackSpeed::S1_0);
}

#[test]
fn transitions_desktop_keys_and_auto_advance_next() {
    let mut fsm = start_playing_machine(100);
    let _kr = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::Right));
    assert_eq!(fsm.position_seconds, 5);
    let _kl = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::Left));
    assert_eq!(fsm.position_seconds, 0);
    let _kr2 = fsm.transition(PlaybackEvent::SeekBy { delta_seconds: 40 });
    assert_eq!(fsm.position_seconds, 40);
    let _kl_clamp = fsm.transition(PlaybackEvent::SeekBy {
        delta_seconds: -200,
    });
    assert_eq!(fsm.position_seconds, 0);

    let _kd = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::Down));
    assert!((fsm.volume - 0.9).abs() < 0.01);
    let _ku = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::Up));
    assert!((fsm.volume - 1.0).abs() < 0.01);
    let _km = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::M));
    assert!(fsm.muted);
    let _kf = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::F));
    assert!(fsm.fullscreen);
    let _ke = fsm.transition(PlaybackEvent::KeyInput(DesktopKey::Escape));
    assert!(!fsm.fullscreen);

    let end_actions = fsm.transition(PlaybackEvent::Tick {
        elapsed_seconds: 120,
        now_ms: 1_797_000_050_000,
    });
    assert_eq!(fsm.state, PlaybackState::Ended);
    assert_eq!(fsm.position_seconds, 100);
    assert!(!end_actions.is_empty());

    let next_actions = fsm.transition(PlaybackEvent::AutoAdvanceNext {
        next_ep: EpisodeNumber(2),
        duration_seconds: 180,
    });
    assert_eq!(fsm.state, PlaybackState::Resolving);
    assert_eq!(fsm.ep, Some(EpisodeNumber(2)));
    assert!(matches!(
        next_actions.first(),
        Some(PlaybackAction::ResolveManifest {
            ep: EpisodeNumber(2),
            ..
        })
    ));
}

#[test]
fn disambiguates_mobile_gestures_with_slop_and_hysteresis() {
    let mut seek_rec = TouchGestureRecognizer::begin(GestureSessionStart {
        start_x: 180.0,
        start_y: 120.0,
        surface_width: 390.0,
        surface_height: 220.0,
        start_position: 30,
        duration_seconds: 180,
        start_brightness: 0.8,
        start_volume: 0.7,
        current_speed: PlaybackSpeed::S1_0,
    });
    assert_eq!(seek_rec.on_move(185.0, 124.0), GestureUpdate::None);
    assert_eq!(seek_rec.lock(), GestureLock::Undecided);

    let update = seek_rec.on_move(258.0, 124.0);
    assert_eq!(seek_rec.lock(), GestureLock::HorizontalSeek);
    assert!(matches!(update, GestureUpdate::SeekPreview { target_seconds } if target_seconds > 30));
    assert!(matches!(seek_rec.end(), Some(GestureCommit::SeekCommit(t)) if t > 30));

    let mut bright_rec = TouchGestureRecognizer::begin(GestureSessionStart {
        start_x: 60.0,
        start_y: 150.0,
        surface_width: 390.0,
        surface_height: 200.0,
        start_position: 30,
        duration_seconds: 180,
        start_brightness: 0.5,
        start_volume: 0.5,
        current_speed: PlaybackSpeed::S1_0,
    });
    let bright_up = bright_rec.on_move(62.0, 100.0);
    assert_eq!(bright_rec.lock(), GestureLock::LeftBrightness);
    assert!(matches!(bright_up, GestureUpdate::Brightness { value } if value > 0.5));
    assert_eq!(bright_rec.end(), None);

    let mut vol_rec = TouchGestureRecognizer::begin(GestureSessionStart {
        start_x: 310.0,
        start_y: 150.0,
        surface_width: 390.0,
        surface_height: 200.0,
        start_position: 30,
        duration_seconds: 180,
        start_brightness: 0.5,
        start_volume: 0.5,
        current_speed: PlaybackSpeed::S1_0,
    });
    let vol_down = vol_rec.on_move(312.0, 210.0);
    assert_eq!(vol_rec.lock(), GestureLock::RightVolume);
    assert!(matches!(vol_down, GestureUpdate::Volume { value } if value < 0.5));

    let mut long_rec = TouchGestureRecognizer::begin(GestureSessionStart {
        start_x: 200.0,
        start_y: 120.0,
        surface_width: 390.0,
        surface_height: 220.0,
        start_position: 30,
        duration_seconds: 180,
        start_brightness: 0.5,
        start_volume: 0.5,
        current_speed: PlaybackSpeed::S1_25,
    });
    assert_eq!(
        long_rec.on_long_press(),
        GestureUpdate::SpeedPreview {
            speed: PlaybackSpeed::S2_0
        }
    );
    assert_eq!(
        long_rec.end(),
        Some(GestureCommit::RestoreSpeed(PlaybackSpeed::S1_25))
    );
}
