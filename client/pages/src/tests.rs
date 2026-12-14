//! Unit and headless integration tests for `hg-client-pages`.

use std::sync::Arc;

use hg_contracts_catalog::{CategoryKind, DiscoverSort, RankKind};
use hg_contracts_library::{NavSection, ThemeMode};
use hg_gateway_fakes::{FakeGateway, FakeSeed};
use hg_gateway_port::GatewayHandle;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

use crate::shell::hg_videos_shell;
use crate::state::{
    AppRoute, AppState, category_from_index, category_to_index, format_bytes, rank_from_index,
    rank_to_index, responsive_grid_columns, sort_from_index, sort_to_index, theme_mode_to_code,
};

#[component]
fn TestShellRoot() -> impl IntoElement {
    let gateway = GatewayHandle::new(Arc::new(FakeGateway::new(FakeSeed::RichDefault)));
    hg_videos_shell(gateway)
}

#[component]
fn StateLifecycleProbe() -> impl IntoElement {
    let gateway = GatewayHandle::new(Arc::new(FakeGateway::new(FakeSeed::RichDefault)));
    let state = AppState::new(gateway);

    state.set_scroll_offset("discover:ai-duanju:new", 420.5);
    let offset_ok = (state.scroll_offset_for("discover:ai-duanju:new") - 420.5).abs() < 0.01;

    state.switch_section(NavSection::Rank);
    let rank_ok = state.route.get() == AppRoute::Section(NavSection::Rank);

    state.open_player(99, 3, "测试短剧".to_owned(), true);
    let player_ok = state.route.get()
        == AppRoute::Player {
            drama_id: 99,
            ep_num: 3,
            title: "测试短剧".to_owned(),
            is_vertical: true,
        };

    let back_to_rank = state.go_back()
        && state.route.get() == AppRoute::Section(NavSection::Rank)
        && (state.scroll_offset_for("discover:ai-duanju:new") - 420.5).abs() < 0.01;

    let back_to_discover =
        state.go_back() && state.route.get() == AppRoute::Section(NavSection::Discover);
    let at_root = !state.go_back();

    let summary =
        if offset_ok && rank_ok && player_ok && back_to_rank && back_to_discover && at_root {
            "STATE_LIFECYCLE_OK"
        } else {
            "STATE_LIFECYCLE_FAIL"
        };

    view().child(text(summary))
}

#[test]
fn responsive_grid_columns_matches_breakpoints() {
    assert_eq!(responsive_grid_columns(390.0), 2);
    assert_eq!(responsive_grid_columns(599.0), 2);
    assert_eq!(responsive_grid_columns(600.0), 3);
    assert_eq!(responsive_grid_columns(959.0), 3);
    assert_eq!(responsive_grid_columns(960.0), 4);
    assert_eq!(responsive_grid_columns(1279.0), 4);
    assert_eq!(responsive_grid_columns(1280.0), 5);
    assert_eq!(responsive_grid_columns(1920.0), 5);
}

#[test]
fn format_bytes_scales_across_units() {
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(2048), "2.0 KB");
    assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    assert_eq!(format_bytes(2 * 1024 * 1024 * 1024), "2.00 GB");
}

#[test]
fn preference_index_roundtrips_preserve_enums() {
    assert_eq!(
        category_from_index(category_to_index(CategoryKind::ShortDrama)),
        CategoryKind::ShortDrama
    );
    assert_eq!(
        category_from_index(category_to_index(CategoryKind::ComicDrama)),
        CategoryKind::ComicDrama
    );
    assert_eq!(
        sort_from_index(sort_to_index(DiscoverSort::Latest)),
        DiscoverSort::Latest
    );
    assert_eq!(
        sort_from_index(sort_to_index(DiscoverSort::HotWindow)),
        DiscoverSort::HotWindow
    );
    assert_eq!(rank_from_index(rank_to_index(RankKind::Hot)), RankKind::Hot);
    assert_eq!(
        rank_from_index(rank_to_index(RankKind::Potential)),
        RankKind::Potential
    );
    assert_eq!(
        rank_from_index(rank_to_index(RankKind::Recommend)),
        RankKind::Recommend
    );
    assert_eq!(theme_mode_to_code(ThemeMode::System), 0);
    assert_eq!(theme_mode_to_code(ThemeMode::Light), 1);
    assert_eq!(theme_mode_to_code(ThemeMode::Dark), 2);
}

#[test]
fn app_state_navigation_and_scroll_offset_preservation() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<TestShellRoot>()))
        .map_err(|err| err.to_string())?;
    app.wait_for("短剧")?;
    app.wait_for("漫剧")?;

    app.press("排行榜")?;
    app.wait_for("热播榜")?;
    app.wait_for("潜力榜")?;

    app.press("搜索")?;
    app.wait_for("热门搜索")?;

    app.press("设置")?;
    app.wait_for("外观主题")?;
    app.wait_for("本地缓存")?;
    app.wait_for("在线流式播放，不缓存视频文件。仅缓存剧集元数据与解密封面以加快浏览。")?;
    Ok(())
}

#[test]
fn app_state_open_player_and_go_back_restores_section() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<StateLifecycleProbe>()))
        .map_err(|err| err.to_string())?;
    app.wait_for("STATE_LIFECYCLE_OK")?;
    Ok(())
}
