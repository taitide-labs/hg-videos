//! Headless integration tests for `nsh-app-hg-videos`.

use std::sync::Arc;

use hg_client_pages::hg_videos_shell;
use hg_gateway_port::GatewayHandle;
use hg_gateway_transports::{FakeGateway, FakeSeed};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

#[component]
fn FakeApp() -> impl IntoElement {
    let gateway = GatewayHandle::new(Arc::new(FakeGateway::new(FakeSeed::RichDefault)));
    hg_videos_shell(gateway)
}

#[test]
fn app_shell_boots_and_navigates_all_sections() -> Result<(), String> {
    let mut app =
        Headless::start(EngineConfig::new(Root::of::<FakeApp>())).map_err(|err| err.to_string())?;
    app.wait_for("短剧")?;
    app.wait_for("最近更新")?;

    app.press("排行榜")?;
    app.wait_for("热播榜")?;

    app.press("搜索")?;
    app.wait_for("热门搜索")?;

    app.press("设置")?;
    app.wait_for("外观主题")?;
    Ok(())
}
