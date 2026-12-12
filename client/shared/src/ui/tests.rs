use contracts_core::ProblemDetails;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

use crate::ui::button::{ButtonVariant, action_button, icon_action_button};
use crate::ui::chip::filter_chip;
use crate::ui::icon::IconKind;
use crate::ui::input::text_input;
use crate::ui::state_panel::error_state;
use crate::ui::surface::{
    card_container, interactive_card, progress_bar, section_header, tab_bar, tab_button,
};

#[component]
fn SharedControlsHarness() -> impl IntoElement {
    let selected = signal(false);
    let retries = signal(0_u32);
    let draft = signal(String::new());
    let committed = signal(String::new());
    let active_tab = signal("a");
    let problem = ProblemDetails::network("测试断网重试");

    view()
        .flex_1()
        .gap_3()
        .child(section_header("基础控件验收", Some("副标题".into())))
        .child(filter_chip(
            "短剧",
            move || selected.get(),
            move || selected.update(|v| *v = !*v),
        ))
        .child(text(move || {
            if selected.get() {
                "已选中短剧"
            } else {
                "未选中短剧"
            }
        }))
        .child(text_input(
            "输入关键词",
            draft,
            "搜索输入框",
            move |q| committed.set(format!("输入:{q}")),
            move |q| committed.set(format!("提交:{q}")),
        ))
        .child(text(move || committed.get()))
        .child(tab_bar(
            "测试页签",
            [
                tab_button(
                    "页签一",
                    move || active_tab.get() == "a",
                    move || active_tab.set("a"),
                ),
                tab_button(
                    "页签二",
                    move || active_tab.get() == "b",
                    move || active_tab.set("b"),
                ),
            ],
        ))
        .child(text(move || format!("当前页签:{}", active_tab.get())))
        .child(card_container().child(progress_bar(|| 45.0, "缓冲进度")))
        .child(interactive_card(
            "卡片动作",
            move || retries.update(|n| *n += 1),
            text("卡片内容"),
        ))
        .child(icon_action_button(
            "播放",
            IconKind::Play,
            "播放按钮",
            ButtonVariant::Secondary,
            move || retries.update(|n| *n += 1),
        ))
        .child(action_button(
            "触发动作",
            ButtonVariant::Primary,
            move || {
                retries.update(|n| *n += 1);
            },
        ))
        .child(error_state(&problem, move || retries.update(|n| *n += 1)))
        .child(text(move || format!("重试次数: {}", retries.get())))
}

#[test]
fn shared_controls_handle_chip_toggle_and_error_retry() -> Result<(), String> {
    let mut app = Headless::start(EngineConfig::new(Root::of::<SharedControlsHarness>()))
        .map_err(|e| e.to_string())?;
    app.wait_for("未选中短剧")?;
    app.press("短剧")?;
    app.wait_for("已选中短剧")?;
    app.press("重新加载")?;
    app.wait_for("重试次数: 1")?;

    app.type_text("text:输入关键词", "逆袭")?;
    app.wait_for("输入:逆袭")?;
    app.submit("text:逆袭")?;
    app.wait_for("提交:逆袭")?;

    app.press("页签二")?;
    app.wait_for("当前页签:b")?;
    app.press("卡片内容")?;
    app.wait_for("重试次数: 2")?;
    Ok(())
}
