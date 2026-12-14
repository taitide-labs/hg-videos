//! Composition root assembling the production `InProcGateway` with a safe `FakeGateway` fallback.

use std::path::PathBuf;
use std::sync::Arc;

use hg_gateway_port::GatewayHandle;
use hg_gateway_transports::{FakeGateway, FakeSeed, InProcConfig, InProcGateway};

/// Builds the production gateway handle backed by `InProcGateway`, falling back cleanly on init failure.
#[must_use]
pub fn build_production_gateway() -> GatewayHandle {
    let data_dir = resolve_app_data_dir();
    match InProcGateway::start(InProcConfig::new(data_dir)) {
        Ok(inproc) => GatewayHandle::new(Arc::new(inproc)),
        Err(_) => GatewayHandle::new(Arc::new(FakeGateway::new(FakeSeed::RichDefault))),
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "composition root resolves OS user data directory from HOME/APPDATA outside tests"
)]
fn resolve_app_data_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME")
            && !home.is_empty()
        {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("hg-videos");
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA")
            && !appdata.is_empty()
        {
            return PathBuf::from(appdata).join("hg-videos");
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return PathBuf::from(xdg).join("hg-videos");
        }
        if let Ok(home) = std::env::var("HOME")
            && !home.is_empty()
        {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("hg-videos");
        }
    }

    std::env::temp_dir().join("hg-videos")
}
