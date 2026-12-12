//! 播放与续播读操作契约。

use contracts_catalog::types::{EpisodeNumber, VideoId};
use contracts_core::ContractRequest;

use crate::types::{HoverPreviewItem, PlaybackManifest, WatchProgress};

/// 解析指定视频分集的播放清单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvePlaybackQuery {
    /// 视频标识。
    pub video_id: VideoId,
    /// 分集集号。
    pub ep: EpisodeNumber,
}

impl ContractRequest for ResolvePlaybackQuery {
    type Response = PlaybackManifest;
}

/// 批量获取列表卡片悬停预览（单批上限 20）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchHoverPreviewsQuery {
    /// 目标视频标识列表。
    pub video_ids: Vec<VideoId>,
}

impl ContractRequest for BatchHoverPreviewsQuery {
    type Response = Vec<HoverPreviewItem>;
}

/// 查询本地观看历史列表（按最近观看倒序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListWatchHistoryQuery {
    /// 返回条目上限。
    pub limit: u32,
}

impl ContractRequest for ListWatchHistoryQuery {
    type Response = Vec<WatchProgress>;
}
