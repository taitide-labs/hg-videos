//! Library pure domain dual-track progress, dislike filtering, follows, and preferences.

pub mod dislikes;
pub mod follows;
pub mod preferences;
pub mod progress;

pub use dislikes::{
    add_drama_dislike, add_tag_filter, make_tag_filter_id, normalize_tag_combo,
    remove_drama_dislike, remove_tag_filter,
};
pub use follows::{apply_toggle_follow, upsert_watch_progress};
pub use preferences::clamp_preferences;
pub use progress::{apply_watch_progress, episode_watch_status, format_progress_badge};
