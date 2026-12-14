//! Application entry crate assembling the production gateway and root NSH component.

pub mod composition;

use hg_client_pages::hg_videos_shell;
use nsh_core::element::desktop;
use nsh_core::prelude::*;

use crate::composition::build_production_gateway;

#[cfg(test)]
mod tests;

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import from `hg-videos/native`.
#[native_module("hg-videos/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// The application's root component: mounts the desktop window and Liquid Glass shell.
#[component]
pub fn App() -> impl IntoElement {
    let gateway = build_production_gateway();
    desktop::window()
        .id("main")
        .restore_bounds(true)
        .title("HG Videos")
        .default_size(size(px(1200.0), px(800.0)))
        .content(move || hg_videos_shell(gateway.clone()))
}
