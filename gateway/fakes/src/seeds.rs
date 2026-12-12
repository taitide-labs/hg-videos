//! 契约替身种子数据构造器。

use contracts_catalog::types::{
    CommentItem, EpisodeNumber, EpisodeSummary, VideoCategory, VideoDetail, VideoId, VideoRating,
    VideoSummary,
};

/// 基准当前时间戳（秒），与 72 小时新片窗口保持稳定确定性。
pub const BASE_NOW_SECS: u64 = 1_797_000_000;

/// 单条完整种子记录，同时支撑列表、详情、评分与按集评论查询。
#[derive(Clone)]
pub struct SeedEntry {
    /// 列表摘要。
    pub summary: VideoSummary,
    /// 详情模型。
    pub detail: VideoDetail,
    /// 独立评分统计。
    pub rating: VideoRating,
    /// 按集号隔离的只读评论集合。
    pub comments: Vec<CommentItem>,
}

/// 生成标准剧本下的多分类多集种子数据。
#[must_use]
pub fn build_normal_seeds() -> Vec<SeedEntry> {
    vec![
        make_entry(
            1001,
            "云端逆袭：代码重构人生",
            "落魄架构师意外重返十年前，从零搭建国产流媒体引擎并揭开行业迷局。",
            VideoCategory::ShortDrama,
            true,
            true,
            true,
            24,
            128_500,
            185,
            BASE_NOW_SECS - 3_600,
            &["逆袭", "都市", "科技"],
            9.3,
            1_840,
        ),
        make_entry(
            1002,
            "雾港异闻录",
            "霓虹雨夜下的赛博漫剧，围绕失落胶片展开的悬疑追踪。",
            VideoCategory::ComicDrama,
            true,
            true,
            false,
            16,
            84_200,
            420,
            BASE_NOW_SECS - 72_000,
            &["悬疑", "赛博", "漫剧"],
            9.1,
            960,
        ),
        make_entry(
            1003,
            "盛唐光影换装志",
            "高精度 AI 换脸复刻敦煌壁画舞姿，展现一镜到底的视觉转场。",
            VideoCategory::AiFaceSwap,
            false,
            true,
            true,
            8,
            245_000,
            150,
            BASE_NOW_SECS - 400_000,
            &["古风", "视觉", "国潮"],
            8.8,
            620,
        ),
        make_entry(
            1004,
            "三国机甲魔改大乱斗",
            "将经典演义名场面魔改为蒸汽机甲决战，高燃节奏全程无尿点。",
            VideoCategory::AiRemix,
            true,
            false,
            false,
            12,
            56_700,
            210,
            BASE_NOW_SECS - 18_000,
            &["机甲", "热血", "魔改"],
            8.9,
            430,
        ),
        make_entry(
            1005,
            "深夜食堂的第七位客人",
            "都市治愈短剧，每一集用一道家常菜串起陌生人的重逢。",
            VideoCategory::ShortDrama,
            false,
            false,
            true,
            18,
            9_450,
            240,
            BASE_NOW_SECS - 600_000,
            &["治愈", "都市", "美食"],
            9.5,
            2_110,
        ),
        make_entry(
            1006,
            "星海漫游指南：折叠纪元",
            "硬核科幻动态漫，讲述人类在低维空间重建信号塔的故事。",
            VideoCategory::ComicDrama,
            true,
            true,
            false,
            9,
            193_800,
            540,
            BASE_NOW_SECS - 10_000,
            &["科幻", "漫剧", "硬核"],
            9.4,
            1_520,
        ),
    ]
}

/// 生成极端长文本与超大数字边界种子，用于布局压测。
#[must_use]
pub fn build_extreme_seeds() -> Vec<SeedEntry> {
    vec![
        make_entry(
            2001,
            "超长标题边界压测：当短剧标题超过两行且同时命中原创热播新片三大角标与超长英文编号 HG-2026-EXTREME-OVERFLOW-CHECK",
            "极端长简介压测文案，用于验证桌面端侧边栏与移动端底部抽屉在动态字号放大 1.5 倍时仍能保持基线对齐、行高舒适且不会遮挡分集网格或播放控制条。",
            VideoCategory::ShortDrama,
            true,
            true,
            false,
            128,
            98_765_432,
            3_661,
            BASE_NOW_SECS - 600,
            &["超长中文标签名称边界验证", "极端压测", "原创热播新片"],
            9.9,
            999_999,
        ),
        make_entry(
            2002,
            "极短",
            "极短简介。",
            VideoCategory::AiRemix,
            false,
            false,
            true,
            1,
            0,
            9,
            0,
            &["简"],
            0.0,
            0,
        ),
    ]
}

#[expect(clippy::too_many_arguments, reason = "种子构造辅助函数集中收口字段")]
fn make_entry(
    id: u64,
    title: &str,
    description: &str,
    category: VideoCategory,
    is_original: bool,
    is_hot: bool,
    is_finished: bool,
    episode_count: u32,
    play_count: u64,
    duration_seconds: u32,
    new_at: u64,
    tags: &[&str],
    score: f32,
    rating_cnt: u32,
) -> SeedEntry {
    let video_id = VideoId(id);
    let tag_vec: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
    let cover_url = format!("fake://cover/{id}.webp");
    let visible_episodes = episode_count.clamp(1, 12);
    let episodes: Vec<EpisodeSummary> = (1..=visible_episodes)
        .map(|ep| EpisodeSummary {
            ep: EpisodeNumber(ep),
            title: format!("第 {ep} 集"),
            duration_seconds,
            has_hevc: ep % 2 == 1,
        })
        .collect();
    let comments = vec![
        CommentItem {
            id: id * 100 + 1,
            ep: EpisodeNumber(1),
            author_name: "林深见鹿".to_owned(),
            content: "这一集转场节奏太稳了，画面质感完全在线。".to_owned(),
            like_count: 128,
            reply_count: 6,
            created_at: BASE_NOW_SECS - 1_200,
        },
        CommentItem {
            id: id * 100 + 2,
            ep: EpisodeNumber(2),
            author_name: "像素工匠".to_owned(),
            content: "第二集伏笔收回很干脆，HEVC 清晰度很锐利。".to_owned(),
            like_count: 64,
            reply_count: 2,
            created_at: BASE_NOW_SECS - 900,
        },
    ];
    let summary = VideoSummary {
        id: video_id,
        title: title.to_owned(),
        cover_url: cover_url.clone(),
        category,
        is_original,
        is_hot,
        is_finished,
        episode_count,
        play_count,
        duration_seconds,
        last_ep_at: BASE_NOW_SECS - 1_800,
        new_at,
        tags: tag_vec.clone(),
    };
    let detail = VideoDetail {
        id: video_id,
        title: title.to_owned(),
        description: description.to_owned(),
        cover_url,
        category,
        is_original,
        is_hot,
        is_finished,
        play_count,
        like_count: play_count / 12,
        collect_count: play_count / 25,
        created_at: BASE_NOW_SECS - 86_400,
        episodes,
        tags: tag_vec,
    };
    SeedEntry {
        summary,
        detail,
        rating: VideoRating { score, rating_cnt },
        comments,
    }
}
