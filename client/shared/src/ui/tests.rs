use contracts_core::ProblemDetails;
use nsh_core::prelude::*;
use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

use crate::ui::button::{ButtonVariant, action_button};
use crate::ui::chip::filter_chip;
use crate::ui::state_panel::error_state;

#[component]
fn SharedControlsHarness() -> impl IntoElement {
    let selected = signal(false);
    let retries = signal(0_u32);
    let problem = ProblemDetails::network("测试断网重试");

    view()
        .flex_1()
        .gap_3()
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
    Ok(())
}
