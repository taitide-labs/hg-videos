use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use hg_backend_core::FixedClock;
use hg_contracts_core::ContractError;
use hg_contracts_library::{
    AppPreferences, FollowedDrama, NavSection, RecordProgressInput, ThemeMode, WindowBounds,
};
use hg_library_adapters::{LibraryService, LibraryStorageError};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(1);

struct TestTempDir {
    path: PathBuf,
}

impl TestTempDir {
    fn new(prefix: &str) -> Self {
        let seq = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "hg-library-adapters-{prefix}-{}-{seq}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self { path: dir }
    }
}

impl Drop for TestTempDir {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.path));
    }
}

fn sample_follow(drama_id: i64) -> FollowedDrama {
    FollowedDrama {
        drama_id,
        title: format!("剧集 {drama_id}"),
        cover_url: format!("https://example.com/{drama_id}.webp"),
        followed_at_ms: 0,
        known_episode_count: 12,
    }
}

#[test]
fn in_memory_service_supports_all_library_operations() {
    let clock = Arc::new(FixedClock::new(1_700_000_000_000));
    let service = LibraryService::in_memory(Arc::clone(&clock) as Arc<dyn hg_backend_core::Clock>);

    assert!(service.snapshot().followed.is_empty());

    let followed = service
        .toggle_follow(sample_follow(101))
        .expect("follow drama");
    assert!(followed);
    assert_eq!(service.snapshot().followed.len(), 1);
    assert_eq!(
        service
            .snapshot()
            .followed
            .first()
            .map(|f| f.followed_at_ms),
        Some(1_700_000_000_000)
    );

    let unfollowed = service
        .toggle_follow(sample_follow(101))
        .expect("unfollow drama");
    assert!(!unfollowed);
    assert!(service.snapshot().followed.is_empty());

    let after_dislike = service.add_dislike_drama(202).expect("add dislike drama");
    assert_eq!(after_dislike.dislikes.drama_ids, vec![202]);

    let after_remove = service
        .remove_dislike_drama(202)
        .expect("remove dislike drama");
    assert!(after_remove.dislikes.drama_ids.is_empty());

    let filter = service
        .add_dislike_tag_filter(vec![" 悬疑 ".to_owned(), "都市".to_owned()])
        .expect("add tag filter");
    assert_eq!(filter.tags, vec!["悬疑".to_owned(), "都市".to_owned()]);
    assert_eq!(service.snapshot().dislikes.tag_filters.len(), 1);

    let after_tag_rm = service
        .remove_dislike_tag_filter(&filter.id)
        .expect("remove tag filter");
    assert!(after_tag_rm.dislikes.tag_filters.is_empty());

    let p1 = service
        .record_watch_progress(&RecordProgressInput {
            drama_id: 303,
            ep_num: 5,
            position_secs: 42.5,
            duration_secs: 180.0,
            latest_episode_count: 10,
        })
        .expect("record initial progress");
    assert_eq!(p1.max_watched_ep, 5);
    assert_eq!(p1.updated_at_ms, 1_700_000_000_000);

    clock.advance_ms(5_000);
    let p2 = service
        .record_watch_progress(&RecordProgressInput {
            drama_id: 303,
            ep_num: 2,
            position_secs: 999.0,
            duration_secs: 120.0,
            latest_episode_count: 11,
        })
        .expect("record rewatch progress");
    assert_eq!(p2.current_ep, 2);
    assert_eq!(p2.position_secs, 120.0);
    assert_eq!(p2.max_watched_ep, 5);
    assert_eq!(p2.known_episode_count, 11);
    assert_eq!(p2.updated_at_ms, 1_700_000_005_000);

    let prefs = service
        .save_preferences(AppPreferences {
            theme: ThemeMode::Dark,
            last_section: NavSection::Rank,
            discover_category_index: 1,
            discover_sort_index: 1,
            rank_kind_index: 2,
            scroll_offsets: vec![("discover".to_owned(), 128.0)],
            window_bounds: Some(WindowBounds {
                x: 10.0,
                y: 20.0,
                width: 1280.0,
                height: 800.0,
            }),
            playback_rate: 9.0,
            volume: -0.5,
            muted: true,
        })
        .expect("save preferences");
    assert_eq!(prefs.playback_rate, 3.0);
    assert_eq!(prefs.volume, 0.0);
    assert!(prefs.muted);
}

#[test]
fn file_backed_service_persists_atomically_across_restarts() {
    let temp = TestTempDir::new("atomic-restart");
    let clock = Arc::new(FixedClock::new(2_000_000_000_000));

    let expected_snapshot = {
        let service = LibraryService::open(
            &temp.path,
            Arc::clone(&clock) as Arc<dyn hg_backend_core::Clock>,
        )
        .expect("open new library service");

        assert!(
            service
                .toggle_follow(sample_follow(117))
                .expect("follow 117")
        );
        service.add_dislike_drama(999).expect("dislike 999");
        service
            .add_dislike_tag_filter(vec!["狗血".to_owned(), "霸总".to_owned()])
            .expect("add combo filter");

        clock.advance_ms(2_500);
        service
            .record_watch_progress(&RecordProgressInput {
                drama_id: 117,
                ep_num: 8,
                position_secs: 64.0,
                duration_secs: 200.0,
                latest_episode_count: 15,
            })
            .expect("record progress");

        service
            .save_preferences(AppPreferences {
                theme: ThemeMode::Light,
                last_section: NavSection::Search,
                discover_category_index: 1,
                discover_sort_index: 0,
                rank_kind_index: 1,
                scroll_offsets: vec![("search".to_owned(), 320.5)],
                window_bounds: None,
                playback_rate: 1.5,
                volume: 0.75,
                muted: false,
            })
            .expect("save preferences");

        assert!(temp.path.join("library.json").exists());
        assert!(!temp.path.join("library.json.tmp").exists());
        service.snapshot()
    };

    let reopened = LibraryService::open(&temp.path, clock).expect("reopen persisted library");
    assert_eq!(reopened.snapshot(), expected_snapshot);
}

#[test]
fn open_rejects_corrupt_json_and_converts_errors_to_contract_error() {
    let temp = TestTempDir::new("corrupt-json");
    std::fs::write(temp.path.join("library.json"), b"{not valid json").expect("write corrupt json");

    let clock = Arc::new(FixedClock::new(1_000));
    let err = LibraryService::open(&temp.path, clock).expect_err("corrupt json must fail");
    assert!(matches!(err, LibraryStorageError::Json(_)));

    let contract_err: ContractError = err.into();
    assert!(!contract_err.is_retryable());

    let clock_ok = Arc::new(FixedClock::new(1_000));
    let memory = LibraryService::in_memory(clock_ok);
    let empty_tag_err = memory
        .add_dislike_tag_filter(vec!["  ".to_owned()])
        .expect_err("empty tag filter must fail");
    let contract_invalid: ContractError = empty_tag_err.into();
    assert!(matches!(contract_invalid, ContractError::InvalidInput(_)));
}

#[test]
fn concurrent_mutations_keep_disk_and_memory_consistent() {
    let temp = TestTempDir::new("concurrent-writes");
    let clock = Arc::new(FixedClock::new(3_000_000_000_000));
    let service = Arc::new(
        LibraryService::open(
            &temp.path,
            Arc::clone(&clock) as Arc<dyn hg_backend_core::Clock>,
        )
        .expect("open library"),
    );

    let handles: Vec<_> = (1_i64..=8)
        .map(|worker_id| {
            let svc = Arc::clone(&service);
            std::thread::spawn(move || {
                svc.add_dislike_drama(worker_id * 10)
                    .expect("dislike drama");
                svc.record_watch_progress(&RecordProgressInput {
                    drama_id: worker_id,
                    ep_num: u32::try_from(worker_id).unwrap_or(1),
                    position_secs: 30.0,
                    duration_secs: 180.0,
                    latest_episode_count: 12,
                })
                .expect("record progress");
            })
        })
        .collect();

    for handle in handles {
        handle.join().expect("worker join");
    }

    let snapshot = service.snapshot();
    assert_eq!(snapshot.dislikes.drama_ids.len(), 8);
    assert_eq!(snapshot.progress.len(), 8);
    assert!(!temp.path.join("library.json.tmp").exists());

    let reopened = LibraryService::open(&temp.path, clock).expect("reopen after concurrency");
    assert_eq!(reopened.snapshot(), snapshot);
}
