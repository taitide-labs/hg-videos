//! Black-box Event Modeling ("Static -> Dynamic -> Static") acceptance cases.

use std::sync::{Arc, mpsc};
use std::time::{Duration, SystemTime};

use hg_client_pages::hg_videos_shell;
use hg_gateway_fakes::{FakeGateway, FakeSeed};
use hg_gateway_port::GatewayHandle;
use nsh_core::element::{AnyValue, PropError, PropSpec, TsTypes};
use nsh_core::prelude::{Children, Component, IntoElement, NoEvent, Props, Scope, Slot};
use nsh_engine::{Clock, EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

const DESKTOP_VIEWPORT: Size<Points> = Size::new(Points(1280.0), Points(800.0));
const MOBILE_VIEWPORT: Size<Points> = Size::new(Points(390.0), Points(844.0));
const WAIT_TIMEOUT: Duration = Duration::from_secs(3);
const PLAYER_FLOW_DEADLINE: Duration = Duration::from_secs(6);
const MAX_COMMITS_PER_TAB_SWITCH: u64 = 25;
const MAX_NODE_LAYOUTS_PER_TAB_SWITCH: u64 = 2_500;

#[derive(Clone, Default)]
struct ShellHarnessProps {
    gateway: Option<Arc<FakeGateway>>,
}

impl PartialEq for ShellHarnessProps {
    fn eq(&self, other: &Self) -> bool {
        match (&self.gateway, &other.gateway) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }
}

impl Props for ShellHarnessProps {
    fn spec(_: &mut TsTypes) -> Vec<PropSpec> {
        Vec::new()
    }

    fn initial() -> Self {
        Self::default()
    }

    fn set(&mut self, _: &str, _: Option<AnyValue>) -> Result<bool, PropError> {
        Ok(false)
    }

    fn set_slot(&mut self, _: &str, _: Option<Slot>) -> bool {
        false
    }

    fn set_children(&mut self, _: Children) -> bool {
        false
    }
}

struct ShellHarness;

impl Component for ShellHarness {
    type Props = ShellHarnessProps;
    type Event = NoEvent;

    fn view(props: Self::Props, _: Scope<Self::Event>) -> impl IntoElement {
        let fake = props
            .gateway
            .expect("fake gateway must be provided to ShellHarness");
        hg_videos_shell(GatewayHandle::new(fake))
    }
}

struct TestApp {
    app: Headless,
    gateway: Arc<FakeGateway>,
}

fn boot_shell(seed: FakeSeed, viewport: Size<Points>) -> TestApp {
    let gateway = Arc::new(FakeGateway::new(seed));
    let root_gateway = Arc::clone(&gateway);
    let root = Root::new::<ShellHarness>(move || ShellHarnessProps {
        gateway: Some(Arc::clone(&root_gateway)),
    });
    let config = EngineConfig {
        viewport,
        clock: Clock::manual(SystemTime::UNIX_EPOCH),
        ..EngineConfig::new(root)
    };
    let app = Headless::start(config).expect("headless shell should boot cleanly");
    TestApp { app, gateway }
}

fn screen_contains_any(app: &Headless, candidates: &[&str]) -> bool {
    let texts = app.screen().texts();
    candidates
        .iter()
        .any(|needle| texts.iter().any(|shown| shown.contains(needle)))
}

fn format_screen_dump(app: &Headless) -> String {
    app.screen().texts().join(" | ")
}

fn ensure(condition: bool, message: impl FnOnce() -> String) -> Result<(), String> {
    if condition { Ok(()) } else { Err(message()) }
}

fn ensure_shows(app: &Headless, expected: &str, context: &str) -> Result<(), String> {
    ensure(app.screen().shows(expected), || {
        format!(
            "{context} (missing `{expected}`): {}",
            format_screen_dump(app)
        )
    })
}

fn measure_tab_transition(
    app: &mut Headless,
    tab_label: &str,
    expected_text: &str,
) -> Result<(u64, u64), String> {
    let before = app.work_counts()?;
    app.press(tab_label)?;
    app.wait_for_within(expected_text, WAIT_TIMEOUT)?;
    let after = app.work_counts()?;
    Ok((
        after.commits.saturating_sub(before.commits),
        after.layouts.saturating_sub(before.layouts),
    ))
}

fn run_player_episode_comments_flow() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::RichDefault, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;
    ensure_shows(
        app,
        "上次看到第 5 集",
        "dual-track watch progress on Discover",
    )?;
    ensure_shows(app, "有更新", "update watermark badge on Discover")?;

    app.press("错位千金的十二夜")?;
    app.wait_for_within("简介", WAIT_TIMEOUT)?;
    ensure_shows(app, "选集", "player sidebar tabs")?;
    ensure_shows(app, "评论", "player sidebar tabs")?;

    app.press("评论")?;
    app.wait_until("initial episode comment renders", WAIT_TIMEOUT, |screen| {
        screen
            .texts()
            .iter()
            .any(|t| t.contains("高能细节必须点赞"))
    })?;
    let comments_before = format_screen_dump(app);

    app.press("选集")?;
    let ep_target = if app.screen().shows("第 2 集") {
        "第 2 集"
    } else if app.screen().shows("02") {
        "02"
    } else {
        "2"
    };
    app.press(ep_target)?;
    app.press("评论")?;
    app.wait_until(
        "episode 2 isolated comments render",
        WAIT_TIMEOUT,
        |screen| screen.texts().iter().any(|t| t.contains("第 2 集")),
    )?;
    let comments_after = format_screen_dump(app);
    ensure(comments_before != comments_after, || {
        "switching episodes must update episode-isolated comments".to_owned()
    })?;

    if app.screen().shows("返回") {
        app.press("返回")?;
    } else {
        app.back()?;
    }
    app.wait_for_within("最近更新", WAIT_TIMEOUT)?;
    Ok(())
}

#[test]
fn discover_and_navigation_main_path() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::RichDefault, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;
    ensure_shows(app, "短剧", "discover categories")?;
    ensure_shows(app, "漫剧", "discover categories")?;
    ensure_shows(app, "最近更新", "discover sorts")?;
    ensure_shows(app, "正在热播", "discover sorts")?;
    ensure(
        !screen_contains_any(app, &["轮播", "推荐位", "Banner"]),
        || {
            format!(
                "discover must not render a carousel: {}",
                format_screen_dump(app)
            )
        },
    )?;

    app.press("漫剧")?;
    app.wait_for_within("万界炼器师", WAIT_TIMEOUT)?;
    ensure_shows(
        app,
        "山海图鉴异闻录",
        "comic drama list after switching category",
    )?;

    app.press("正在热播")?;
    app.wait_for_within("万界炼器师", WAIT_TIMEOUT)?;
    ensure_shows(app, "御剑飞行要考证", "hot window sort on comic dramas")?;

    Ok(())
}

#[test]
fn rank_and_search_flows() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::RichDefault, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;
    app.press("排行榜")?;
    app.wait_for_within("热播榜", WAIT_TIMEOUT)?;
    app.wait_for_within("万界炼器师", WAIT_TIMEOUT)?;

    app.press("潜力榜")?;
    app.wait_for_within("潜力榜", WAIT_TIMEOUT)?;
    app.wait_for_within("算法之下的微光", WAIT_TIMEOUT)?;

    app.press("推荐榜")?;
    app.wait_for_within("推荐榜", WAIT_TIMEOUT)?;
    app.wait_for_within("算法之下的微光", WAIT_TIMEOUT)?;

    app.press("搜索")?;
    app.wait_for_within("错位千金", WAIT_TIMEOUT)?;
    ensure(
        screen_contains_any(app, &["都市", "漫改", "悬疑"]),
        || {
            format!(
                "search page should render hot tags: {}",
                format_screen_dump(app)
            )
        },
    )?;

    let input_sel = if app.screen().matches("role:search").unwrap_or(false) {
        "role:search"
    } else if app.screen().matches("role:textbox").unwrap_or(false) {
        "role:textbox"
    } else {
        "text:/搜索/"
    };
    app.type_text(input_sel, "长安")?;
    app.submit("text:长安")?;
    app.wait_for_within("长安雾隐录", WAIT_TIMEOUT)?;

    Ok(())
}

#[test]
fn player_episode_isolated_comments_and_back_navigation() -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        drop(tx.send(run_player_episode_comments_flow()));
    });

    match rx.recv_timeout(PLAYER_FLOW_DEADLINE) {
        Ok(result) => result,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(
            "DEFECT: pressing drama card \"错位千金的十二夜\" on Discover did not open Player (简介/选集/评论 never rendered) and deadlocked the NSH engine thread (>6s)"
                .to_owned(),
        ),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err("player acceptance flow thread panicked before reporting".to_owned())
        }
    }
}

#[test]
fn ui_stack_empty_state() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::Empty, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_until("empty state renders", WAIT_TIMEOUT, |screen| {
        screen
            .texts()
            .iter()
            .any(|t| t.contains("暂无") || t.contains("空") || t.contains("没有"))
    })?;

    Ok(())
}

#[test]
fn ui_stack_sparse_state() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::Sparse, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;
    ensure_shows(app, "云端心动信号", "sparse state dramas")?;
    app.wait_until("sparse footer hint renders", WAIT_TIMEOUT, |screen| {
        screen
            .texts()
            .iter()
            .any(|t| t.contains("已显示全部") || t.contains("全部结果") || t.contains("没有更多"))
    })?;

    Ok(())
}

#[test]
fn ui_stack_network_error_and_retry_recovery() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::NetworkError, DESKTOP_VIEWPORT);
    let gateway = Arc::clone(&harness.gateway);
    let app = &mut harness.app;

    app.wait_for_within("重试", WAIT_TIMEOUT)?;
    ensure(
        screen_contains_any(app, &["网络", "失败", "异常", "重试"]),
        || {
            format!(
                "RFC 9457 error copy should be visible: {}",
                format_screen_dump(app)
            )
        },
    )?;

    gateway.clear_faults();
    app.press("重试")?;
    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;

    Ok(())
}

#[test]
fn ui_stack_heavy_filter_refill_bounded_and_clean() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::HeavyFilterRefill, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("云端心动信号", WAIT_TIMEOUT)?;
    ensure(!app.screen().shows("错位千金的十二夜"), || {
        format!(
            "filtered tag 霸总 drama must stay hidden: {}",
            format_screen_dump(app)
        )
    })?;
    ensure(
        app.screen().shows("深海回声号") || app.screen().shows("算法之下的微光"),
        || {
            format!(
                "bounded filter refill should populate non-filtered dramas: {}",
                format_screen_dump(app)
            )
        },
    )?;

    Ok(())
}

#[test]
fn settings_theme_switch_and_cache_clear() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::RichDefault, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;
    app.press("设置")?;
    app.wait_for_within("清空缓存", WAIT_TIMEOUT)?;

    ensure_shows(app, "浅色", "settings theme options")?;
    ensure_shows(app, "深色", "settings theme options")?;
    ensure_shows(app, "跟随系统", "settings theme options")?;
    ensure(
        screen_contains_any(app, &["零视频缓存", "不缓存视频", "不落盘", "仅缓存"]),
        || {
            format!(
                "settings should disclose zero-video-cache policy: {}",
                format_screen_dump(app)
            )
        },
    )?;

    app.press("深色")?;
    app.press("浅色")?;
    app.press("跟随系统")?;

    let stats_before = format_screen_dump(app);
    app.press("清空缓存")?;
    app.wait_until("cache stats clear to zero", WAIT_TIMEOUT, |screen| {
        screen
            .texts()
            .iter()
            .any(|t| t.contains("0 B") || t.contains("0.0"))
    })?;
    let stats_after = format_screen_dump(app);
    ensure(stats_before != stats_after, || {
        "clearing cache should update visible cache breakdown".to_owned()
    })?;

    Ok(())
}

#[test]
fn responsive_mobile_breakpoint_renders_and_navigates() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::RichDefault, MOBILE_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;
    ensure_shows(app, "短剧", "mobile discover categories")?;
    ensure_shows(app, "排行榜", "mobile bottom navigation")?;
    ensure_shows(app, "设置", "mobile bottom navigation")?;

    app.press("排行榜")?;
    app.wait_for_within("热播榜", WAIT_TIMEOUT)?;

    app.press("设置")?;
    app.wait_for_within("清空缓存", WAIT_TIMEOUT)?;

    Ok(())
}

#[test]
fn performance_budget_lock_on_tab_transitions() -> Result<(), String> {
    let mut harness = boot_shell(FakeSeed::RichDefault, DESKTOP_VIEWPORT);
    let app = &mut harness.app;

    app.wait_for_within("错位千金的十二夜", WAIT_TIMEOUT)?;

    let (rank_commits, rank_layouts) = measure_tab_transition(app, "排行榜", "热播榜")?;
    ensure(
        rank_commits <= MAX_COMMITS_PER_TAB_SWITCH
            && rank_layouts <= MAX_NODE_LAYOUTS_PER_TAB_SWITCH,
        || {
            format!(
                "Discover -> Rank exceeded budget: commits={rank_commits}, node_layouts={rank_layouts}"
            )
        },
    )?;

    let (settings_commits, settings_layouts) = measure_tab_transition(app, "设置", "清空缓存")?;
    ensure(
        settings_commits <= MAX_COMMITS_PER_TAB_SWITCH
            && settings_layouts <= MAX_NODE_LAYOUTS_PER_TAB_SWITCH,
        || {
            format!(
                "Rank -> Settings exceeded budget: commits={settings_commits}, node_layouts={settings_layouts}"
            )
        },
    )?;

    let (discover_commits, discover_layouts) =
        measure_tab_transition(app, "发现", "错位千金的十二夜")?;
    ensure(
        discover_commits <= MAX_COMMITS_PER_TAB_SWITCH
            && discover_layouts <= MAX_NODE_LAYOUTS_PER_TAB_SWITCH,
        || {
            format!(
                "Settings -> Discover exceeded budget: commits={discover_commits}, node_layouts={discover_layouts}"
            )
        },
    )?;

    let (rank_commits_2, rank_layouts_2) = measure_tab_transition(app, "排行榜", "热播榜")?;
    ensure(
        rank_commits_2 <= MAX_COMMITS_PER_TAB_SWITCH && rank_layouts_2 <= rank_layouts + 64,
        || {
            format!(
                "Repeated Discover -> Rank regressed: first=({rank_commits},{rank_layouts}), second=({rank_commits_2},{rank_layouts_2})"
            )
        },
    )?;

    Ok(())
}
