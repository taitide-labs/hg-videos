//! 播放流、悬停预览与本地续播进度数据类型。

use contracts_catalog::types::{EpisodeNumber, VideoId};

/// 悬停预览单批最大作品数，与上游接口上限保持一致。
pub const MAX_HOVER_PREVIEW_BATCH: usize = 20;

/// 流媒体编码与封装格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StreamCodec {
    /// HLS v6 fMP4 HEVC（优先硬件解码）。
    HevcFmp4,
    /// HLS v3 MPEG-TS H.264（兜底主路流）。
    H264MpegTs,
}

impl StreamCodec {
    /// 返回面向用户的清晰度与编码标识。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HevcFmp4 => "HEVC 超清",
            Self::H264MpegTs => "H.264 高清",
        }
    }
}

/// 单路可播放流描述。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamSource {
    /// 播放清单地址。
    pub url: String,
    /// 编码与封装类型。
    pub codec: StreamCodec,
    /// 签名过期时间戳（毫秒）。
    pub expires_at_ms: u64,
    /// 是否需要注入 CDN 鉴权请求头。
    pub requires_cdn_auth: bool,
}

/// 播放解析清单。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaybackManifest {
    /// 目标视频标识。
    pub video_id: VideoId,
    /// 目标分集集号。
    pub ep: EpisodeNumber,
    /// 兜底主路流（必选）。
    pub main: StreamSource,
    /// 可选 HEVC 流，缺失时客户端回退主路流。
    pub hevc: Option<StreamSource>,
    /// 可选悬停预览短流。
    pub preview: Option<StreamSource>,
    /// 清单解析时间戳（毫秒）。
    pub resolved_at_ms: u64,
}

impl PlaybackManifest {
    /// 按硬件能力与开关选择首选流，缺失 HEVC 时自动回退主路流。
    #[must_use]
    pub fn preferred_stream(&self, prefer_hevc: bool) -> &StreamSource {
        if prefer_hevc && let Some(hevc) = self.hevc.as_ref() {
            return hevc;
        }
        &self.main
    }
}

/// 列表卡片悬停预览条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoverPreviewItem {
    /// 视频标识。
    pub video_id: VideoId,
    /// 预览片段地址。
    pub preview_url: String,
    /// 预览时长（秒）。
    pub duration_seconds: u32,
}

/// 本地观看历史与续播锚点。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchProgress {
    /// 视频标识。
    pub video_id: VideoId,
    /// 观看集号。
    pub ep: EpisodeNumber,
    /// 当前播放位置（秒）。
    pub position_seconds: u32,
    /// 分集总时长（秒）。
    pub duration_seconds: u32,
    /// 最近观看时间戳（毫秒）。
    pub updated_at_ms: u64,
}
