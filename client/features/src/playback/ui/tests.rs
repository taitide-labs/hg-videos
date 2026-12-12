use std::rc::Rc;

use contracts_catalog::types::{EpisodeNumber, VideoId};
use contracts_playback::queries::ListWatchHistoryQuery;
use contracts_playback::types::WatchProgress;
use gateway_fakes::{FakeScenario, StatefulFakeGateway};
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

use super::{PlaybackTarget, playback_panel};

#[component]
fn PlaybackUiHarness() -> impl IntoElement {
    let fake = stored(StatefulFakeGateway::new(FakeScenario::Normal));
    let gateway = fake.with(|f| f.clone().into_handle());
    let target = signal(Some(PlaybackTarget {
        video_id: VideoId(1001),
        ep: EpisodeNumber(1),
        duration_seconds: 185,
        start_position_seconds: 0,
    }));
    let nonce = signal(0_u64);
    let history_pos = signal(0_u32);

    let gw_for_history = gateway.clone();
    let on_saved = Rc::new(move |_: &WatchProgress| {
        if let Ok(list) = gw_for_history.send(ListWatchHistoryQuery { limit: 10 })
            && let Some(first) = list.first()
        {
            history_pos.set(first.position_seconds);
        }
    });

    view()
        .flex_1()
        .gap_3()
        .child(playback_panel(
            gateway,
            move || target.get(),
            "云端逆袭：代码重构人生",
            move || nonce.get(),
            true,
            on_saved,
        ))
        .child(text(move || format!("已保存进度秒:{}", history_pos.get())))
        .child(client_shared::ui::button::action_button(
            "切无HEVC剧本",
            client_shared::ui::button::ButtonVariant::Secondary,
            move || {
                fake.with(|f| f.set_scenario(FakeScenario::NoHevcFallback));
                nonce.update(|n| *n += 1);
            },
        ))
        .child(client_shared::ui::button::action_button(
            "切断网剧本",
            client_shared::ui::button::ButtonVariant::Secondary,
            move || {
                fake.with(|f| f.set_scenario(FakeScenario::Offline));
                nonce.update(|n| *n += 1);
            },
        ))
}

#[test]
fn playback_panel_supports_controls_fallback_and_offline_retry() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<PlaybackUiHarness>()))
        .map_err(|e| e.to_string())?;

    app.wait_for("HEVC 超清")?;
    app.wait_for("播放中")?;
    app.wait_for("00:00 / 03:05")?;

    app.press("+5s")?;
    app.wait_for("00:05 / 03:05")?;
    app.wait_for("已保存进度秒:5")?;

    app.press("倍速 1.0x")?;
    app.wait_for("倍速 1.25x")?;

    app.press("暂停")?;
    app.wait_for("已暂停")?;
    app.press("播放")?;
    app.wait_for("播放中")?;

    app.press("换源")?;
    app.wait_for("text:/seq=2/")?;

    app.press("切无HEVC剧本")?;
    app.wait_for("H.264 高清")?;

    app.press("切断网剧本")?;
    app.wait_for("网络连接异常")?;
    app.wait_for("重新加载")?;
    Ok(())
}
