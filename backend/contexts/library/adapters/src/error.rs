//! Error types for local library persistence.

use hg_contracts_core::{ContractError, ProblemDetails};
use thiserror::Error;

/// Errors returned by `LibraryService` persistence and domain validation.
#[derive(Debug, Error)]
pub enum LibraryStorageError {
    /// Filesystem I/O failure.
    #[error("本地片库读写失败：{0}")]
    Io(#[from] std::io::Error),
    /// JSON serialization or deserialization failure.
    #[error("本地片库序列化失败：{0}")]
    Json(#[from] serde_json::Error),
    /// Domain validation failure.
    #[error("{0}")]
    Domain(#[from] ContractError),
}

impl From<LibraryStorageError> for ContractError {
    fn from(err: LibraryStorageError) -> Self {
        match err {
            LibraryStorageError::Domain(inner) => inner,
            LibraryStorageError::Io(inner) => Self::problem(ProblemDetails {
                problem_type: "urn:hg:local:storage_io".to_owned(),
                title: "本地片库读写失败".to_owned(),
                status: 500,
                detail: inner.to_string(),
                instance: "library.json".to_owned(),
                retryable: false,
                scope: Some("library".to_owned()),
                upstream_status: None,
                upstream_code: None,
            }),
            LibraryStorageError::Json(inner) => Self::problem(ProblemDetails {
                problem_type: "urn:hg:local:storage_corrupt".to_owned(),
                title: "本地片库数据损坏".to_owned(),
                status: 500,
                detail: inner.to_string(),
                instance: "library.json".to_owned(),
                retryable: false,
                scope: Some("library".to_owned()),
                upstream_status: None,
                upstream_code: None,
            }),
        }
    }
}
