use nsh_engine::{EngineConfig, Root};
use nsh_testing::Headless;

use super::App;

#[test]
fn counts_taps() -> Result<(), String> {
    let mut app =
        Headless::start(EngineConfig::new(Root::of::<App>())).map_err(|err| err.to_string())?;
    app.wait_for("Count: 0")?;
    app.press("Tap")?;
    app.press("Tap")?;
    app.wait_for("Count: 2")?;
    Ok(())
}
