//! 上游约定展示口径格式化工具（播放量、时长、集数与新片窗口）。

#[cfg(test)]
mod tests;

/// 新片角标生效窗口（72 小时）。
pub const NEW_RELEASE_WINDOW_SECS: u64 = 259_200;

/// 格式化播放量：`>= 10000` 保留一位小数并以 `w` 结尾。
#[must_use]
pub fn format_play_count(count: u64) -> String {
    if count >= 10_000 {
        let tenths = (count + 500) / 1_000;
        let whole = tenths / 10;
        let frac = tenths % 10;
        format!("{whole}.{frac}w")
    } else {
        count.to_string()
    }
}

/// 格式化视频时长为 `MM:SS` 或 `HH:MM:SS`。
#[must_use]
pub fn format_duration(total_seconds: u32) -> String {
    let hours = total_seconds / 3_600;
    let minutes = (total_seconds % 3_600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// 格式化剧集更新状态文案。
#[must_use]
pub fn format_episode_status(is_finished: bool, episode_count: u32) -> String {
    if is_finished {
        format!("全 {episode_count} 集")
    } else {
        format!("更新至 {episode_count} 集")
    }
}

/// 判断是否命中 72 小时新片角标窗口。
#[must_use]
pub const fn is_new_release(new_at_secs: u64, now_secs: u64) -> bool {
    new_at_secs > 0 && now_secs.saturating_sub(new_at_secs) < NEW_RELEASE_WINDOW_SECS
}
