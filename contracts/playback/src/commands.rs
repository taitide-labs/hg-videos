//! 播放写操作契约。

use contracts_catalog::types::{EpisodeNumber, VideoId};
use contracts_core::ContractRequest;

use crate::types::WatchProgress;

/// 记录或更新本地观看续播进度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SaveWatchProgressCommand {
    /// 视频标识。
    pub video_id: VideoId,
    /// 分集集号。
    pub ep: EpisodeNumber,
    /// 当前播放位置（秒）。
    pub position_seconds: u32,
    /// 分集总时长（秒）。
    pub duration_seconds: u32,
    /// 记录时间戳（毫秒）。
    pub updated_at_ms: u64,
}

impl ContractRequest for SaveWatchProgressCommand {
    type Response = WatchProgress;
}
