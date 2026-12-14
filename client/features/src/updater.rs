//! Application update trigger delegating to NSH's built-in updater prompt.

use nsh_core::prelude::*;
use nsh_core::runtime::{UpdatePromptOptions, prompt_for_update};

/// Triggers an interactive update check via NSH's built-in updater prompt.
pub fn check_for_app_update() {
    drop(spawn(prompt_for_update(
        UpdatePromptOptions::default().quiet(false),
    )));
}

/// Triggers a silent background update check suitable for application startup.
pub fn check_for_app_update_quiet() {
    drop(spawn(prompt_for_update(
        UpdatePromptOptions::default().quiet(true),
    )));
}
