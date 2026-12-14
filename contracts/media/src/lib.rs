//! Media playback, cover resolution, and dual-layer cache contracts.

use serde::{Deserialize, Serialize};

/// Selected video codec path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum VideoCodec {
    /// HEVC fMP4 (`streams.hevc`, preferred when supported).
    HevcFmp4,
    /// H.264 MPEG-TS (`streams.main`, universal fallback).
    #[default]
    H264Ts,
}

/// Playback resolution target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaybackTarget {
    /// Drama default entry playback.
    Video {
        /// Drama ID.
        drama_id: i64,
    },
    /// Specific episode playback.
    Episode {
        /// Drama ID.
        drama_id: i64,
        /// 1-based episode number.
        ep_num: u32,
    },
}

/// Resolved playback stream fed into NSH native `video(...)`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedPlayback {
    /// Drama ID.
    pub drama_id: i64,
    /// Episode number.
    pub ep_num: u32,
    /// Local loopback proxy URL (`http://127.0.0.1:<port>/...`).
    pub proxy_url: String,
    /// Resolved decrypted poster URL.
    pub poster_url: String,
    /// Active codec path.
    pub codec: VideoCodec,
    /// Stream expiry timestamp (ms) before hot-swap refresh is needed.
    pub expires_at_ms: i64,
}

/// Requested cover image variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CoverVariant {
    /// Full-resolution decrypted original cover.
    Full,
    /// On-demand resized thumbnail for virtualized grids.
    #[default]
    Thumb,
}

/// Cache usage breakdown shown in Settings (never includes video files).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CacheStats {
    /// Disk bytes used by SWR metadata cache.
    pub metadata_bytes: u64,
    /// Disk bytes used by full-resolution decrypted covers.
    pub cover_full_bytes: u64,
    /// Disk bytes used by derived thumbnails.
    pub cover_thumb_bytes: u64,
    /// Cached metadata entry count.
    pub metadata_entries: usize,
    /// Cached cover entry count.
    pub cover_entries: usize,
    /// Configured total quota in bytes.
    pub max_quota_bytes: u64,
}

impl CacheStats {
    /// Total cached bytes across metadata and decrypted covers.
    #[must_use]
    pub const fn total_bytes(&self) -> u64 {
        self.metadata_bytes
            .saturating_add(self.cover_full_bytes)
            .saturating_add(self.cover_thumb_bytes)
    }
}
