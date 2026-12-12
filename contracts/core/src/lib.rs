//! 跨端南北向契约核心原语与 RFC 9457 错误模型。

use core::fmt;

/// 协议无关的契约请求标记。
pub trait ContractRequest: Send + 'static {
    /// 与请求对应的响应载荷类型。
    type Response: Send + 'static;
}

/// RFC 9457 归一错误模型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProblemDetails {
    /// 机器可读错误类型 URN，例如 `urn:hg:upstream:network`。
    pub problem_type: String,
    /// 面向开发者的简短错误标题。
    pub title: String,
    /// HTTP 语义状态码。
    pub status: u16,
    /// 面向用户的可读错误详情。
    pub detail: String,
    /// 标识该错误是否支持客户端直接重试。
    pub retryable: bool,
}

impl ProblemDetails {
    /// 构造可重试的网络异常。
    #[must_use]
    pub fn network(detail: impl Into<String>) -> Self {
        Self {
            problem_type: "urn:hg:upstream:network".to_owned(),
            title: "网络连接异常".to_owned(),
            status: 503,
            detail: detail.into(),
            retryable: true,
        }
    }

    /// 构造契约校验失败异常。
    #[must_use]
    pub fn invalid_request(detail: impl Into<String>) -> Self {
        Self {
            problem_type: "urn:hg:contract:invalid_request".to_owned(),
            title: "请求参数不合法".to_owned(),
            status: 400,
            detail: detail.into(),
            retryable: false,
        }
    }

    /// 构造资源不存在异常。
    #[must_use]
    pub fn not_found(detail: impl Into<String>) -> Self {
        Self {
            problem_type: "urn:hg:catalog:not_found".to_owned(),
            title: "内容不存在".to_owned(),
            status: 404,
            detail: detail.into(),
            retryable: false,
        }
    }

    /// 构造路由未注册异常。
    #[must_use]
    pub fn unrouted(request_name: &str) -> Self {
        Self {
            problem_type: "urn:hg:gateway:unrouted".to_owned(),
            title: "契约路由未注册".to_owned(),
            status: 501,
            detail: format!("未找到契约 {request_name} 的处理器"),
            retryable: false,
        }
    }
}

impl fmt::Display for ProblemDetails {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({}): {}", self.title, self.status, self.detail)
    }
}

impl std::error::Error for ProblemDetails {}

/// 通用分页请求参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageRequest {
    /// 页码，从 1 开始。
    pub page: u32,
    /// 每页条目数量。
    pub size: u32,
}

impl Default for PageRequest {
    fn default() -> Self {
        Self { page: 1, size: 20 }
    }
}

/// 通用分页响应模型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageResponse<T> {
    /// 当前页条目列表。
    pub items: Vec<T>,
    /// 当前页码。
    pub page: u32,
    /// 每页大小。
    pub size: u32,
    /// 符合条件的总条目数。
    pub total: u32,
    /// 是否存在下一页。
    pub has_more: bool,
}

/// 客户端发布特性开关。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReleaseFlag {
    /// 启用卡片悬停预览批量拉取。
    HoverPreview,
    /// 优先选择 HEVC 硬件解码流。
    PreferHevcStream,
    /// 显示开发态契约剧本切换栏。
    DevScenarioBar,
}
