//! 客户端通信边界抽象端口，仅依赖 `contracts-core`。

use core::any::{Any, type_name};
use std::sync::Arc;

use contracts_core::{ContractRequest, ProblemDetails};

/// 类型擦除的跨端契约分发端口。
pub trait GatewayPort: Send + Sync {
    /// 分发任意契约请求并返回对应响应载荷或 RFC 9457 错误。
    fn dispatch_any(
        &self,
        request: Box<dyn Any + Send>,
    ) -> Result<Box<dyn Any + Send>, ProblemDetails>;
}

/// 面向客户端的强类型 Gateway 句柄。
#[derive(Clone)]
pub struct GatewayHandle {
    inner: Arc<dyn GatewayPort>,
}

impl GatewayHandle {
    /// 使用具体端口实现构造共享句柄。
    #[must_use]
    pub fn new(port: Arc<dyn GatewayPort>) -> Self {
        Self { inner: port }
    }

    /// 发送强类型契约请求并解包对应响应。
    pub fn send<R: ContractRequest>(&self, request: R) -> Result<R::Response, ProblemDetails> {
        let boxed = self.inner.dispatch_any(Box::new(request))?;
        boxed
            .downcast::<R::Response>()
            .map(|resp| *resp)
            .map_err(|_| ProblemDetails {
                problem_type: "urn:hg:gateway:response_type_mismatch".to_owned(),
                title: "契约响应类型不匹配".to_owned(),
                status: 500,
                detail: format!("请求 {} 返回了不匹配的响应载荷类型", type_name::<R>()),
                retryable: false,
            })
    }
}
