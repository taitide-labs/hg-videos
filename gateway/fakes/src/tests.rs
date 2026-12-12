use contracts_catalog::queries::{
    GetVideoDetailQuery, ListCommentsQuery, ListVideosQuery, SearchSuggestQuery,
};
use contracts_catalog::types::{EpisodeNumber, VideoCategory, VideoId, VideoSort};
use contracts_core::PageRequest;
use contracts_playback::commands::SaveWatchProgressCommand;
use contracts_playback::queries::{
    BatchHoverPreviewsQuery, ListWatchHistoryQuery, ResolvePlaybackQuery,
};
use contracts_playback::types::{MAX_HOVER_PREVIEW_BATCH, StreamCodec};

use crate::{FakeScenario, StatefulFakeGateway};

#[test]
fn normal_scenario_filters_catalog_and_isolates_comments_by_episode() {
    let gateway = StatefulFakeGateway::new(FakeScenario::Normal).into_handle();
    let page = gateway
        .send(ListVideosQuery {
            category: Some(VideoCategory::ShortDrama),
            sort: VideoSort::HotWindow,
            original_only: true,
            tag: None,
            page: PageRequest::default(),
        })
        .ok();
    assert!(page.as_ref().is_some_and(|p| p.items.len() == 1));

    let ep1_comments = gateway
        .send(ListCommentsQuery {
            id: VideoId(1001),
            ep: EpisodeNumber(1),
            page: PageRequest::default(),
        })
        .ok();
    assert!(ep1_comments.as_ref().is_some_and(|p| p.items.len() == 1));
}

#[test]
fn offline_scenario_returns_retryable_problem_details_while_keeping_local_history() {
    let fake = StatefulFakeGateway::new(FakeScenario::Offline);
    let gateway = fake.into_handle();
    let err = gateway
        .send(GetVideoDetailQuery { id: VideoId(1001) })
        .err();
    assert!(err.as_ref().is_some_and(|p| p.retryable && p.status == 503));

    let saved = gateway
        .send(SaveWatchProgressCommand {
            video_id: VideoId(1001),
            ep: EpisodeNumber(2),
            position_seconds: 95,
            duration_seconds: 185,
            updated_at_ms: 1_797_000_123_000,
        })
        .ok();
    assert!(saved.is_some());

    let history = gateway.send(ListWatchHistoryQuery { limit: 10 }).ok();
    assert!(history.as_ref().is_some_and(|list| list.len() == 1));
}

#[test]
fn no_hevc_fallback_and_preview_batch_limit_are_enforced() {
    let gateway = StatefulFakeGateway::new(FakeScenario::NoHevcFallback).into_handle();
    let manifest = gateway
        .send(ResolvePlaybackQuery {
            video_id: VideoId(1001),
            ep: EpisodeNumber(1),
        })
        .ok();
    assert!(manifest.as_ref().is_some_and(
        |m| m.hevc.is_none() && m.preferred_stream(true).codec == StreamCodec::H264MpegTs
    ));

    let too_many: Vec<VideoId> = (1..=(MAX_HOVER_PREVIEW_BATCH as u64 + 1))
        .map(VideoId)
        .collect();
    let batch_err = gateway
        .send(BatchHoverPreviewsQuery {
            video_ids: too_many,
        })
        .err();
    assert!(batch_err.as_ref().is_some_and(|p| p.status == 400));

    let suggest_err = gateway
        .send(SearchSuggestQuery {
            query: "a".repeat(201),
            scope: contracts_catalog::types::SearchScope::All,
        })
        .err();
    assert!(suggest_err.as_ref().is_some_and(|p| p.status == 400));
}
