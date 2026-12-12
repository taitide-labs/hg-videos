use std::rc::Rc;

use client_entities::catalog_store::CatalogStore;
use gateway_fakes::{FakeScenario, StatefulFakeGateway};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

use crate::discover::discover_page;

#[component]
fn PagesSmokeHarness() -> impl IntoElement {
    let fake = StatefulFakeGateway::new(FakeScenario::Normal);
    let store = CatalogStore::new(fake.into_handle());
    store.set_now_secs(1_797_000_000);
    store.load_discover();
    let opened = signal(0_u64);
    let on_open = Rc::new(move |id: contracts_catalog::types::VideoId, _, _| {
        opened.set(id.0);
    });

    view()
        .flex_1()
        .child(discover_page(store, on_open))
        .child(text(move || format!("打开视频:{}", opened.get())))
}

#[test]
fn discover_page_filters_category_and_opens_video() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PagesSmokeHarness>()))
        .map_err(|e| e.to_string())?;
    app.wait_for("盛唐长安密档")?;
    app.press("id:discover-filters >> 漫剧")?;
    app.wait_for("雾港异闻录")?;
    app.press("雾港异闻录")?;
    app.wait_for("打开视频:1002")?;
    Ok(())
}
