use contracts_catalog::types::{EpisodeNumber, RankKind, VideoCategory, VideoId, VideoSort};
use contracts_playback::commands::SaveWatchProgressCommand;
use gateway_fakes::{FakeScenario, StatefulFakeGateway};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

use crate::catalog_store::{CatalogStore, LoadState};
use crate::video_card::video_card;

#[test]
fn catalog_store_executes_all_read_queries_and_isolates_comments() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<StoreTestHarness>()))
        .map_err(|e| e.to_string())?;
    app.wait_for("store_ok")?;
    Ok(())
}

#[component]
fn StoreTestHarness() -> impl IntoElement {
    let fake = StatefulFakeGateway::new(FakeScenario::Normal);
    let gateway = fake.into_handle();
    let saved = gateway.send(SaveWatchProgressCommand {
        video_id: VideoId(1001),
        ep: EpisodeNumber(2),
        position_seconds: 60,
        duration_seconds: 185,
        updated_at_ms: 1_797_000_050_000,
    });
    assert!(saved.is_ok());
    let store = CatalogStore::new(gateway);
    store.set_now_secs(1_797_000_000);
    store.load_discover();
    store.set_discover_category(Some(VideoCategory::ShortDrama));
    store.set_discover_sort(VideoSort::Hot);
    store.toggle_discover_original();
    store.set_ranks_kind(RankKind::Recommend);
    store.load_search_hot();
    store.update_search_suggest("逆袭");
    store.search_videos("逆袭");
    store.open_detail(VideoId(1001), Some(EpisodeNumber(1)));
    store.select_detail_episode(VideoId(1001), EpisodeNumber(2));
    store.load_history();

    assert!(
        matches!(store.discover_state.get_untracked(), LoadState::Ready(ref p) if !p.items.is_empty())
    );
    assert!(
        matches!(store.ranks_state.get_untracked(), LoadState::Ready(ref items) if !items.is_empty())
    );
    assert!(matches!(
        store.search_hot_state.get_untracked(),
        LoadState::Ready(_)
    ));
    assert!(!store.search_suggestions.get_untracked().is_empty());
    assert!(
        matches!(store.search_results_state.get_untracked(), LoadState::Ready(ref p) if !p.items.is_empty())
    );
    assert!(matches!(
        store.detail_state.get_untracked(),
        LoadState::Ready(_)
    ));
    assert!(matches!(
        store.rating_state.get_untracked(),
        LoadState::Ready(_)
    ));
    assert!(matches!(
        store.comments_state.get_untracked(),
        LoadState::Ready(ref p) if p.items.iter().all(|c| c.ep == EpisodeNumber(2))
    ));
    assert!(matches!(store.history_state.get_untracked(), LoadState::Ready(ref h) if h.len() == 1));
    assert_eq!(store.video_title(VideoId(1001)), "云端逆袭：代码重构人生");

    view().child(text("store_ok"))
}

#[component]
fn VideoCardHarness() -> impl IntoElement {
    let fake = StatefulFakeGateway::new(FakeScenario::Normal);
    let store = CatalogStore::new(fake.into_handle());
    store.set_now_secs(1_797_000_000);
    store.load_discover();
    let clicked = signal(0_u64);
    let summary = match store.discover_state.get_untracked() {
        LoadState::Ready(page) => page.items.into_iter().find(|v| v.id == VideoId(1001)),
        LoadState::Idle | LoadState::Loading | LoadState::Error(_) => None,
    };

    view()
        .flex_1()
        .child(summary.map(|item| {
            video_card(&item, store.now_secs(), Some(1), move |id| {
                clicked.set(id.0);
            })
        }))
        .child(text(move || format!("点击视频:{}", clicked.get())))
}

#[test]
fn video_card_renders_badges_tabular_counts_and_handles_press() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<VideoCardHarness>()))
        .map_err(|e| e.to_string())?;
    app.wait_for("云端逆袭：代码重构人生")?;
    app.wait_for("原创")?;
    app.wait_for("热播")?;
    app.wait_for("新片")?;
    app.wait_for("12.9w 播放")?;
    app.wait_for("全 24 集")?;
    app.wait_for("03:05")?;
    app.press("云端逆袭：代码重构人生")?;
    app.wait_for("点击视频:1001")?;
    Ok(())
}
