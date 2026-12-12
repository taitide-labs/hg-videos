//! 客户端开发态契约有状态替身与故障注入引擎。

mod handlers;
mod scenario;
mod seeds;
mod state;

#[cfg(test)]
mod tests;

use core::any::Any;
use std::sync::Arc;

use contracts_core::ProblemDetails;
use gateway_port::{GatewayHandle, GatewayPort};
use parking_lot::Mutex;

pub use crate::scenario::FakeScenario;
use crate::state::FakeState;

/// 线程安全的有状态契约替身。
#[derive(Clone)]
pub struct StatefulFakeGateway {
    state: Arc<Mutex<FakeState>>,
}

impl StatefulFakeGateway {
    /// 以指定初始剧本创建替身实例。
    #[must_use]
    pub fn new(scenario: FakeScenario) -> Self {
        Self {
            state: Arc::new(Mutex::new(FakeState::new(scenario))),
        }
    }

    /// 切换运行期剧本并重置目录种子数据。
    pub fn set_scenario(&self, scenario: FakeScenario) {
        self.state.lock().reset_scenario(scenario);
    }

    /// 获取当前生效剧本。
    #[must_use]
    pub fn scenario(&self) -> FakeScenario {
        self.state.lock().scenario
    }

    /// 包装为强类型 Gateway 句柄供客户端消费。
    #[must_use]
    pub fn into_handle(self) -> GatewayHandle {
        GatewayHandle::new(Arc::new(self))
    }
}

impl Default for StatefulFakeGateway {
    fn default() -> Self {
        Self::new(FakeScenario::Normal)
    }
}

impl GatewayPort for StatefulFakeGateway {
    fn dispatch_any(
        &self,
        request: Box<dyn Any + Send>,
    ) -> Result<Box<dyn Any + Send>, ProblemDetails> {
        let mut guard = self.state.lock();
        handlers::dispatch(&mut guard, request)
    }
}
