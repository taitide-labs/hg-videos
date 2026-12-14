//! Application shell and top-level pages (`Discover`, `Rank`, `Search`, `Player`, `Settings`).

pub mod discover;
pub mod player;
pub mod rank;
pub mod search;
pub mod settings;
pub mod shell;
pub mod state;

pub use shell::hg_videos_shell;
pub use state::{AppRoute, AppState, responsive_grid_columns};

#[cfg(test)]
mod tests;
