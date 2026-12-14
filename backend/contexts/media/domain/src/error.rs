//! Domain error types for media manifest decoding, cover decryption, and routing.

use hg_contracts_core::{ContractError, ProblemDetails};
use thiserror::Error;

/// Pure domain errors for media decoding and validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MediaDomainError {
    /// Upstream manifest payload could not be decoded into a valid M3U8 playlist.
    #[error("无效的混淆清单格式")]
    InvalidManifest,
    /// Ciphertext length is empty or not a multiple of the 16-byte AES block size.
    #[error("密文长度无效：{0} 字节")]
    InvalidCiphertextLength(usize),
    /// Decrypted cover payload does not match any supported image magic header.
    #[error("无法识别封面图片格式")]
    UnknownImageFormat,
    /// URL could not be parsed.
    #[error("无效的 URL：{0}")]
    InvalidUrl(String),
}

impl MediaDomainError {
    /// Converts this domain error into a normalized `ContractError`.
    #[must_use]
    pub fn into_contract_error(self, instance: impl Into<String>) -> ContractError {
        match self {
            Self::InvalidUrl(url) => ContractError::InvalidInput(format!("无效 URL：{url}")),
            Self::InvalidManifest | Self::InvalidCiphertextLength(_) | Self::UnknownImageFormat => {
                ContractError::problem(ProblemDetails::contract_drift(instance, self.to_string()))
            }
        }
    }
}
