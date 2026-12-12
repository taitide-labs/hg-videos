use super::{format_duration, format_episode_status, format_play_count, is_new_release};

#[test]
fn formats_play_count_per_upstream_contract() {
    assert_eq!(format_play_count(0), "0");
    assert_eq!(format_play_count(9_999), "9999");
    assert_eq!(format_play_count(10_000), "1.0w");
    assert_eq!(format_play_count(128_500), "12.9w");
}

#[test]
fn formats_duration_and_episode_status() {
    assert_eq!(format_duration(9), "00:09");
    assert_eq!(format_duration(185), "03:05");
    assert_eq!(format_duration(3_661), "01:01:01");
    assert_eq!(format_episode_status(true, 24), "全 24 集");
    assert_eq!(format_episode_status(false, 16), "更新至 16 集");
}

#[test]
fn evaluates_new_release_window() {
    let now = 1_797_000_000;
    assert!(is_new_release(now - 3_600, now));
    assert!(!is_new_release(now - 259_200, now));
    assert!(!is_new_release(0, now));
}
