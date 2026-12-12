//! 契约请求分发与各查询/命令处理函数。

use core::any::Any;
use core::cmp::Reverse;

use contracts_catalog::queries::{
    GetVideoDetailQuery, GetVideoRatingQuery, ListCommentsQuery, ListRanksQuery, ListVideosQuery,
    SearchHotQuery, SearchHotResponse, SearchSuggestQuery, SearchVideosQuery,
};
use contracts_catalog::types::{RankKind, VideoSort, VideoSummary};
use contracts_core::{PageRequest, PageResponse, ProblemDetails};
use contracts_playback::commands::SaveWatchProgressCommand;
use contracts_playback::queries::{
    BatchHoverPreviewsQuery, ListWatchHistoryQuery, ResolvePlaybackQuery,
};
use contracts_playback::types::{
    HoverPreviewItem, MAX_HOVER_PREVIEW_BATCH, PlaybackManifest, StreamCodec, StreamSource,
    WatchProgress,
};

use crate::scenario::FakeScenario;
use crate::seeds::BASE_NOW_SECS;
use crate::state::FakeState;

/// 将类型擦除请求路由至具体契约处理器。
pub fn dispatch(
    state: &mut FakeState,
    request: Box<dyn Any + Send>,
) -> Result<Box<dyn Any + Send>, ProblemDetails> {
    let request = match request.downcast::<SaveWatchProgressCommand>() {
        Ok(req) => return Ok(Box::new(handle_save_progress(state, *req))),
        Err(orig) => orig,
    };
    let request = match request.downcast::<ListWatchHistoryQuery>() {
        Ok(req) => return Ok(Box::new(handle_list_history(state, *req))),
        Err(orig) => orig,
    };
    if state.scenario == FakeScenario::Offline {
        return Err(ProblemDetails::network(
            "当前处于断网故障剧本，远端上游不可达，请切换剧本或点击重试",
        ));
    }
    dispatch_remote(state, request)
}

fn dispatch_remote(
    state: &mut FakeState,
    request: Box<dyn Any + Send>,
) -> Result<Box<dyn Any + Send>, ProblemDetails> {
    let request = match request.downcast::<ListVideosQuery>() {
        Ok(req) => return Ok(Box::new(handle_list_videos(state, &req))),
        Err(orig) => orig,
    };
    let request = match request.downcast::<ListRanksQuery>() {
        Ok(req) => return Ok(Box::new(handle_list_ranks(state, *req))),
        Err(orig) => orig,
    };
    let request = match request.downcast::<SearchHotQuery>() {
        Ok(req) => return Ok(Box::new(handle_search_hot(*req))),
        Err(orig) => orig,
    };
    let request = match request.downcast::<SearchSuggestQuery>() {
        Ok(req) => return handle_search_suggest(state, &req).map(|res| Box::new(res) as _),
        Err(orig) => orig,
    };
    let request = match request.downcast::<SearchVideosQuery>() {
        Ok(req) => return Ok(Box::new(handle_search_videos(state, &req))),
        Err(orig) => orig,
    };
    let request = match request.downcast::<GetVideoDetailQuery>() {
        Ok(req) => return handle_video_detail(state, *req).map(|res| Box::new(res) as _),
        Err(orig) => orig,
    };
    let request = match request.downcast::<GetVideoRatingQuery>() {
        Ok(req) => return handle_video_rating(state, *req).map(|res| Box::new(res) as _),
        Err(orig) => orig,
    };
    let request = match request.downcast::<ListCommentsQuery>() {
        Ok(req) => return Ok(Box::new(handle_list_comments(state, *req))),
        Err(orig) => orig,
    };
    let request = match request.downcast::<ResolvePlaybackQuery>() {
        Ok(req) => return handle_resolve_playback(state, *req).map(|res| Box::new(res) as _),
        Err(orig) => orig,
    };
    match request.downcast::<BatchHoverPreviewsQuery>() {
        Ok(req) => handle_batch_previews(state, *req).map(|res| Box::new(res) as _),
        Err(_) => Err(ProblemDetails::unrouted("unknown")),
    }
}

fn handle_list_videos(state: &FakeState, query: &ListVideosQuery) -> PageResponse<VideoSummary> {
    let mut items: Vec<VideoSummary> = state
        .entries
        .iter()
        .map(|entry| entry.summary.clone())
        .filter(|item| query.category.is_none_or(|cat| item.category == cat))
        .filter(|item| !query.original_only || item.is_original)
        .filter(|item| {
            query
                .tag
                .as_ref()
                .is_none_or(|tag| item.tags.iter().any(|t| t == tag))
        })
        .collect();
    sort_summaries(&mut items, query.sort);
    paginate(items, query.page)
}

fn sort_summaries(items: &mut [VideoSummary], sort: VideoSort) {
    match sort {
        VideoSort::HotWindow => {
            items.sort_by(|a, b| {
                b.is_hot
                    .cmp(&a.is_hot)
                    .then(b.play_count.cmp(&a.play_count))
            });
        }
        VideoSort::Hot | VideoSort::Collect => {
            items.sort_by_key(|item| Reverse(item.play_count));
        }
        VideoSort::New => {
            items.sort_by_key(|item| Reverse(item.new_at));
        }
        VideoSort::Latest => {
            items.sort_by_key(|item| Reverse(item.last_ep_at));
        }
    }
}

fn handle_list_ranks(state: &FakeState, query: ListRanksQuery) -> Vec<VideoSummary> {
    let mut items: Vec<VideoSummary> = state
        .entries
        .iter()
        .map(|entry| entry.summary.clone())
        .collect();
    match query.kind {
        RankKind::Hot => items.sort_by_key(|item| Reverse(item.play_count)),
        RankKind::Recommend => {
            items.sort_by(|a, b| {
                b.is_original
                    .cmp(&a.is_original)
                    .then(b.play_count.cmp(&a.play_count))
            });
        }
        RankKind::Potential => items.sort_by_key(|item| Reverse(item.new_at)),
    }
    items
}

fn handle_search_hot(_query: SearchHotQuery) -> SearchHotResponse {
    SearchHotResponse {
        hot_keywords: vec![
            "逆袭".to_owned(),
            "雾港".to_owned(),
            "机甲".to_owned(),
            "科幻".to_owned(),
        ],
        hot_tags: vec![
            "都市".to_owned(),
            "悬疑".to_owned(),
            "古风".to_owned(),
            "科幻".to_owned(),
            "治愈".to_owned(),
        ],
    }
}

fn handle_search_suggest(
    state: &FakeState,
    query: &SearchSuggestQuery,
) -> Result<Vec<String>, ProblemDetails> {
    if query.query.chars().count() > 200 {
        return Err(ProblemDetails::invalid_request(
            "搜索联想词长度不得超过 200",
        ));
    }
    let needle = query.query.trim();
    if needle.is_empty() {
        return Ok(Vec::new());
    }
    let mut suggestions: Vec<String> = state
        .entries
        .iter()
        .filter(|entry| {
            entry.summary.title.contains(needle)
                || entry.summary.tags.iter().any(|t| t.contains(needle))
        })
        .map(|entry| entry.summary.title.clone())
        .collect();
    suggestions.truncate(8);
    Ok(suggestions)
}

fn handle_search_videos(
    state: &FakeState,
    query: &SearchVideosQuery,
) -> PageResponse<VideoSummary> {
    let needle = query.query.trim();
    let items: Vec<VideoSummary> = state
        .entries
        .iter()
        .filter(|entry| {
            needle.is_empty()
                || entry.summary.title.contains(needle)
                || entry.detail.description.contains(needle)
                || entry.summary.tags.iter().any(|t| t.contains(needle))
        })
        .map(|entry| entry.summary.clone())
        .collect();
    paginate(items, query.page)
}

fn handle_video_detail(
    state: &FakeState,
    query: GetVideoDetailQuery,
) -> Result<contracts_catalog::types::VideoDetail, ProblemDetails> {
    state
        .entries
        .iter()
        .find(|entry| entry.detail.id == query.id)
        .map(|entry| entry.detail.clone())
        .ok_or_else(|| ProblemDetails::not_found(format!("未找到视频 {}", query.id.0)))
}

fn handle_video_rating(
    state: &FakeState,
    query: GetVideoRatingQuery,
) -> Result<contracts_catalog::types::VideoRating, ProblemDetails> {
    state
        .entries
        .iter()
        .find(|entry| entry.detail.id == query.id)
        .map(|entry| entry.rating)
        .ok_or_else(|| ProblemDetails::not_found(format!("未找到视频 {} 的评分", query.id.0)))
}

fn handle_list_comments(
    state: &FakeState,
    query: ListCommentsQuery,
) -> PageResponse<contracts_catalog::types::CommentItem> {
    let items = state
        .entries
        .iter()
        .find(|entry| entry.detail.id == query.id)
        .map(|entry| {
            entry
                .comments
                .iter()
                .filter(|comment| comment.ep == query.ep)
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    paginate(items, query.page)
}

fn handle_resolve_playback(
    state: &mut FakeState,
    query: ResolvePlaybackQuery,
) -> Result<PlaybackManifest, ProblemDetails> {
    let Some(entry) = state.entries.iter().find(|e| e.detail.id == query.video_id) else {
        return Err(ProblemDetails::not_found(format!(
            "未找到视频 {} 的播放清单",
            query.video_id.0
        )));
    };
    let episode = entry
        .detail
        .episodes
        .iter()
        .find(|ep| ep.ep == query.ep)
        .ok_or_else(|| {
            ProblemDetails::not_found(format!(
                "视频 {} 不存在第 {} 集",
                query.video_id.0, query.ep.0
            ))
        })?;
    state.resolve_seq += 1;
    let seq = state.resolve_seq;
    let resolved_at_ms = BASE_NOW_SECS * 1_000 + seq * 1_000;
    let ttl_ms = if state.scenario == FakeScenario::ExpiringStream {
        45_000
    } else {
        10_800_000
    };
    let expires_at_ms = resolved_at_ms + ttl_ms;
    let main = StreamSource {
        url: format!(
            "fake://hls/main/{}/ep{}.m3u8?seq={seq}",
            query.video_id.0, query.ep.0
        ),
        codec: StreamCodec::H264MpegTs,
        expires_at_ms,
        requires_cdn_auth: true,
    };
    let hevc = if episode.has_hevc && state.scenario != FakeScenario::NoHevcFallback {
        Some(StreamSource {
            url: format!(
                "fake://hls/hevc/{}/ep{}.m3u8?seq={seq}",
                query.video_id.0, query.ep.0
            ),
            codec: StreamCodec::HevcFmp4,
            expires_at_ms,
            requires_cdn_auth: true,
        })
    } else {
        None
    };
    let preview = Some(StreamSource {
        url: format!("fake://hls/preview/{}.m3u8", query.video_id.0),
        codec: StreamCodec::H264MpegTs,
        expires_at_ms,
        requires_cdn_auth: false,
    });
    Ok(PlaybackManifest {
        video_id: query.video_id,
        ep: query.ep,
        main,
        hevc,
        preview,
        resolved_at_ms,
    })
}

fn handle_batch_previews(
    state: &FakeState,
    query: BatchHoverPreviewsQuery,
) -> Result<Vec<HoverPreviewItem>, ProblemDetails> {
    if query.video_ids.len() > MAX_HOVER_PREVIEW_BATCH {
        return Err(ProblemDetails::invalid_request(format!(
            "悬停预览单批上限为 {MAX_HOVER_PREVIEW_BATCH} 个作品"
        )));
    }
    let items = query
        .video_ids
        .into_iter()
        .filter(|id| state.entries.iter().any(|entry| entry.summary.id == *id))
        .map(|video_id| HoverPreviewItem {
            video_id,
            preview_url: format!("fake://hls/preview/{}.m3u8", video_id.0),
            duration_seconds: 12,
        })
        .collect();
    Ok(items)
}

fn handle_save_progress(state: &mut FakeState, command: SaveWatchProgressCommand) -> WatchProgress {
    let progress = WatchProgress {
        video_id: command.video_id,
        ep: command.ep,
        position_seconds: command.position_seconds.min(command.duration_seconds),
        duration_seconds: command.duration_seconds,
        updated_at_ms: command.updated_at_ms,
    };
    state
        .watch_history
        .insert(command.video_id, progress.clone());
    progress
}

fn handle_list_history(state: &FakeState, query: ListWatchHistoryQuery) -> Vec<WatchProgress> {
    let mut items: Vec<WatchProgress> = state.watch_history.values().cloned().collect();
    items.sort_by_key(|item| Reverse(item.updated_at_ms));
    items.truncate(query.limit as usize);
    items
}

fn paginate<T>(items: Vec<T>, req: PageRequest) -> PageResponse<T> {
    let page = req.page.max(1);
    let size = req.size.max(1);
    let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
    let start = page.saturating_sub(1).saturating_mul(size) as usize;
    let paged: Vec<T> = items.into_iter().skip(start).take(size as usize).collect();
    let shown = u32::try_from(start.saturating_add(paged.len())).unwrap_or(u32::MAX);
    PageResponse {
        items: paged,
        page,
        size,
        total,
        has_more: shown < total,
    }
}
