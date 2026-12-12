//! 客户端传输适配器与装配路由。

#[cfg(feature = "dev-fakes")]
use gateway_fakes::{FakeScenario, StatefulFakeGateway};
use gateway_port::GatewayHandle;

/// 开发态传输装配结果，同时暴露强类型端口句柄与剧本控制器。
#[cfg(feature = "dev-fakes")]
pub struct DevGatewayBundle {
    /// 注入客户端各业务层的抽象端口句柄。
    pub handle: GatewayHandle,
    /// 仅限开发态调试栏使用的剧本控制器。
    pub fake: StatefulFakeGateway,
}

/// 构造开发态有状态契约替身传输层。
#[cfg(feature = "dev-fakes")]
#[must_use]
pub fn build_dev_fake_gateway(initial: FakeScenario) -> DevGatewayBundle {
    let fake = StatefulFakeGateway::new(initial);
    let handle = fake.clone().into_handle();
    DevGatewayBundle { handle, fake }
}
