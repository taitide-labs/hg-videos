//! Core contract primitives, pagination, and RFC 9457 ProblemDetails error model.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Milliseconds since Unix epoch.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct TimestampMs(pub i64);

/// Pagination request parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PageRequest {
    /// 1-based page index.
    pub page: u32,
    /// Items requested per page.
    pub size: u32,
}

impl Default for PageRequest {
    fn default() -> Self {
        Self { page: 1, size: 24 }
    }
}

/// Pagination metadata returned by paged queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PageInfo {
    /// Current 1-based page index.
    pub page: u32,
    /// Total available pages.
    pub pages: u32,
    /// Configured page size.
    pub size: u32,
    /// Total item count.
    pub total: u64,
}

impl PageInfo {
    /// Returns true if another page is available after this one.
    #[must_use]
    pub const fn has_more(&self) -> bool {
        self.page < self.pages
    }
}

/// RFC 9457 ProblemDetails normalized across upstream, media, and storage boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProblemDetails {
    /// Machine-readable URN (`urn:hg:upstream:*` or `urn:hg:local:*`).
    #[serde(rename = "type")]
    pub problem_type: String,
    /// Short human-readable summary.
    pub title: String,
    /// HTTP-like status code.
    pub status: u16,
    /// Actionable detail message.
    pub detail: String,
    /// Resource path or operation identifier.
    pub instance: String,
    /// Whether retrying the operation may succeed.
    pub retryable: bool,
    /// Optional upstream gateway scope.
    pub scope: Option<String>,
    /// Optional raw upstream HTTP status.
    pub upstream_status: Option<u16>,
    /// Optional raw upstream business status code.
    pub upstream_code: Option<i64>,
}

impl ProblemDetails {
    /// Builds a retryable network problem.
    #[must_use]
    pub fn network(instance: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            problem_type: "urn:hg:upstream:network".to_owned(),
            title: "网络连接异常".to_owned(),
            status: 503,
            detail: detail.into(),
            instance: instance.into(),
            retryable: true,
            scope: None,
            upstream_status: None,
            upstream_code: None,
        }
    }

    /// Builds a contract drift or decode failure problem.
    #[must_use]
    pub fn contract_drift(instance: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            problem_type: "urn:hg:upstream:contract_drift".to_owned(),
            title: "上游数据格式异常".to_owned(),
            status: 502,
            detail: detail.into(),
            instance: instance.into(),
            retryable: false,
            scope: None,
            upstream_status: None,
            upstream_code: None,
        }
    }

    /// Builds a not-found problem.
    #[must_use]
    pub fn not_found(instance: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            problem_type: "urn:hg:upstream:not_found".to_owned(),
            title: "内容不存在".to_owned(),
            status: 404,
            detail: detail.into(),
            instance: instance.into(),
            retryable: false,
            scope: None,
            upstream_status: None,
            upstream_code: None,
        }
    }
}

/// Unified error returned across gateway boundaries.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum ContractError {
    /// Normalized RFC 9457 problem.
    #[error("{0:?}")]
    Problem(Box<ProblemDetails>),
    /// Invalid caller input.
    #[error("无效参数：{0}")]
    InvalidInput(String),
}

impl ContractError {
    /// Wraps a `ProblemDetails` into a `ContractError`.
    #[must_use]
    pub fn problem(details: ProblemDetails) -> Self {
        Self::Problem(Box::new(details))
    }

    /// Returns whether the error is retryable.
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Problem(problem) => problem.retryable,
            Self::InvalidInput(_) => false,
        }
    }

    /// Returns a concise user-facing message.
    #[must_use]
    pub fn user_message(&self) -> &str {
        match self {
            Self::Problem(problem) => {
                if problem.detail.is_empty() {
                    &problem.title
                } else {
                    &problem.detail
                }
            }
            Self::InvalidInput(msg) => msg,
        }
    }
}
