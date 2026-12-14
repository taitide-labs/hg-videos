//! Adapter error types for local loopback media proxy and cover cache.

use hg_contracts_core::{ContractError, ProblemDetails};
use hg_media_domain::MediaDomainError;
use thiserror::Error;

/// Errors raised by the local media proxy server or cover disk cache.
#[derive(Debug, Error)]
pub enum MediaAdapterError {
    /// Pure domain decoding or validation failure.
    #[error(transparent)]
    Domain(#[from] MediaDomainError),
    /// Upstream HTTP transport failure.
    #[error("上游媒体请求失败：{0}")]
    Http(#[from] reqwest::Error),
    /// Local filesystem I/O failure.
    #[error("本地缓存读写失败：{0}")]
    Io(#[from] std::io::Error),
    /// Image decoding or thumbnail encoding failure.
    #[error("封面缩略图处理失败：{0}")]
    Image(String),
    /// Upstream returned a non-success HTTP status.
    #[error("上游返回异常状态码 {status}：{url}")]
    UpstreamStatus {
        /// Requested upstream URL.
        url: String,
        /// HTTP status code returned by upstream.
        status: u16,
    },
    /// Playback session ID was not found.
    #[error("播放会话不存在：{0}")]
    SessionNotFound(String),
    /// Caller supplied an invalid URL.
    #[error("无效的媒体 URL：{0}")]
    InvalidUrl(String),
    /// Manifest did not contain an fMP4 `#EXT-X-MAP` + segment list.
    #[error("清单不包含有效的 fMP4 分片信息")]
    NotFmp4Playlist,
}

impl MediaAdapterError {
    /// Converts this adapter error into a normalized `ContractError`.
    #[must_use]
    pub fn into_contract_error(self, instance: impl Into<String>) -> ContractError {
        let inst = instance.into();
        match self {
            Self::Domain(err) => err.into_contract_error(inst),
            Self::Http(err) => {
                ContractError::problem(ProblemDetails::network(inst, err.to_string()))
            }
            Self::UpstreamStatus { status: 404, .. } => {
                ContractError::problem(ProblemDetails::not_found(inst, self.to_string()))
            }
            Self::UpstreamStatus { status, .. } => {
                let mut details = ProblemDetails::network(inst, self.to_string());
                details.upstream_status = Some(status);
                ContractError::problem(details)
            }
            Self::SessionNotFound(id) => {
                ContractError::problem(ProblemDetails::not_found(inst, format!("会话 {id} 不存在")))
            }
            Self::InvalidUrl(url) => ContractError::InvalidInput(format!("无效 URL：{url}")),
            Self::Io(_) | Self::Image(_) | Self::NotFmp4Playlist => {
                ContractError::problem(ProblemDetails::contract_drift(inst, self.to_string()))
            }
        }
    }
}
