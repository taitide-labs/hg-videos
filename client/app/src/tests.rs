use nsh_engine::{ColorScheme, EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

use super::App;

fn start_with_viewport(
    width: f32,
    height: f32,
    color_scheme: ColorScheme,
) -> Result<Headless, String> {
    let environment = Environment {
        color_scheme,
        ..Environment::default()
    };
    Headless::start(EngineConfig {
        viewport: Size::new(Points(width), Points(height)),
        environment,
        ..EngineConfig::new(Root::of::<App>())
    })
    .map_err(|err| err.to_string())
}

fn start_desktop_light() -> Result<Headless, String> {
    start_with_viewport(1280.0, 800.0, ColorScheme::Light)
}

fn start_desktop_dark() -> Result<Headless, String> {
    start_with_viewport(1280.0, 800.0, ColorScheme::Dark)
}

fn start_mobile_light() -> Result<Headless, String> {
    start_with_viewport(390.0, 844.0, ColorScheme::Light)
}

fn start_mobile_dark() -> Result<Headless, String> {
    start_with_viewport(390.0, 844.0, ColorScheme::Dark)
}

#[test]
fn desktop_navigation_filtering_and_dark_theme_work() -> Result<(), String> {
    let mut app = start_desktop_dark()?;
    app.wait_for("HG Videos")?;
    app.wait_for("盛唐长安密档")?;

    app.press("id:discover-filters >> 漫剧")?;
    app.wait_for("雾港异闻录")?;

    app.press("id:discover-filters >> 短剧")?;
    app.wait_for("云端逆袭：代码重构人生")?;

    app.press("id:discover-filters >> 原创")?;
    app.wait_for("云端逆袭：代码重构人生")?;

    app.press("id:nav-sidebar >> 榜单")?;
    app.wait_for("推荐榜")?;
    app.press("推荐榜")?;
    app.wait_for("#1")?;

    app.press("id:nav-sidebar >> 搜索")?;
    app.wait_for("热门搜索")?;

    app.press("id:nav-sidebar >> 历史")?;
    app.wait_for("暂无观看记录")?;
    Ok(())
}

#[test]
fn search_hot_keyword_and_typed_query_show_results() -> Result<(), String> {
    let mut app = start_desktop_light()?;
    app.wait_for("HG Videos")?;
    app.press("id:nav-sidebar >> 搜索")?;
    app.wait_for("热门搜索")?;

    app.press("id:search-hot >> 逆袭")?;
    app.wait_for("id:search-results >> 云端逆袭：代码重构人生")?;

    app.clear("text:逆袭")?;
    app.type_text("text:输入剧名或标签关键词", "雾港")?;
    app.submit("text:雾港")?;
    app.wait_for("id:search-results >> 雾港异闻录")?;
    Ok(())
}

#[test]
fn desktop_detail_switches_episode_isolates_comments_and_saves_history() -> Result<(), String> {
    let mut app = start_desktop_light()?;
    app.wait_for("云端逆袭：代码重构人生")?;
    app.press("云端逆袭：代码重构人生")?;

    app.wait_for("9.3 分")?;
    app.wait_for("HEVC 超清")?;
    app.wait_for("播放中")?;
    app.wait_for("text:/这一集转场节奏太稳了/")?;

    app.press("id:detail-episodes >> 第 2 集")?;
    app.wait_for("H.264 高清")?;
    app.wait_for("text:/第二集伏笔收回很干脆/")?;

    app.press("暂停")?;
    app.wait_for("已暂停")?;
    app.press("播放")?;
    app.wait_for("播放中")?;

    app.press("倍速 1.0x")?;
    app.wait_for("倍速 1.25x")?;

    app.press("+5s")?;
    app.wait_for("00:05 / 03:05")?;

    app.press("返回")?;
    app.press("id:nav-sidebar >> 历史")?;
    app.wait_for("云端逆袭：代码重构人生")?;
    app.wait_for("续播至 00:05 / 03:05")?;

    app.press("云端逆袭：代码重构人生")?;
    app.wait_for("00:05 / 03:05")?;
    Ok(())
}

#[test]
fn dev_scenarios_switch_offline_empty_no_hevc_and_extreme_text() -> Result<(), String> {
    let mut app = start_desktop_light()?;
    app.wait_for("盛唐长安密档")?;

    app.press("id:scenario-bar >> 断网故障")?;
    app.wait_for("网络连接异常")?;
    app.wait_for("HTTP 503")?;
    app.wait_for("重新加载")?;

    app.press("id:scenario-bar >> 空目录")?;
    app.wait_for("暂无相关作品")?;

    app.press("id:scenario-bar >> 极端长文")?;
    app.wait_for("text:/超长标题边界压测/")?;
    app.wait_for("9876.5w 播放")?;
    app.wait_for("更新至 128 集")?;

    app.press("id:scenario-bar >> 无 HEVC 回退")?;
    app.wait_for("云端逆袭：代码重构人生")?;
    app.press("云端逆袭：代码重构人生")?;
    app.wait_for("H.264 高清")?;
    Ok(())
}

#[test]
fn mobile_viewport_bottom_tabs_detail_tabs_and_back_work_in_light_and_dark() -> Result<(), String> {
    let mut dark_app = start_mobile_dark()?;
    dark_app.wait_for("id:nav-bottom-bar >> 发现")?;
    dark_app.press("id:nav-bottom-bar >> 榜单")?;
    dark_app.wait_for("飙升榜")?;

    let mut app = start_mobile_light()?;
    app.wait_for("id:nav-bottom-bar >> 发现")?;
    app.press("云端逆袭：代码重构人生")?;
    app.wait_for("HEVC 超清")?;
    app.wait_for("9.3 分")?;

    app.press("id:detail-episodes >> 第 2 集")?;
    app.press("评论")?;
    app.wait_for("text:/第二集伏笔收回很干脆/")?;

    app.press("简介")?;
    app.wait_for("text:/落魄架构师意外重返十年前/")?;

    app.back()?;
    app.wait_for("id:nav-bottom-bar >> 发现")?;
    Ok(())
}
