//! 目录上下文共享数据类型与枚举口径。

/// 视频唯一标识。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VideoId(pub u64);

/// 分集集号（从 1 开始）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EpisodeNumber(pub u32);

/// 一级视频分类路由。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VideoCategory {
    /// 短剧（`ai-duanju`）。
    ShortDrama,
    /// 漫剧（`ai-manju`）。
    ComicDrama,
    /// AI 换脸（`ai-huanlian`）。
    AiFaceSwap,
    /// AI 魔改（`ai-mogai`）。
    AiRemix,
}

impl VideoCategory {
    /// 返回所有一级分类枚举。
    #[must_use]
    pub const fn all() -> [Self; 4] {
        [
            Self::ShortDrama,
            Self::ComicDrama,
            Self::AiFaceSwap,
            Self::AiRemix,
        ]
    }

    /// 返回上游路径标识。
    #[must_use]
    pub const fn route(self) -> &'static str {
        match self {
            Self::ShortDrama => "ai-duanju",
            Self::ComicDrama => "ai-manju",
            Self::AiFaceSwap => "ai-huanlian",
            Self::AiRemix => "ai-mogai",
        }
    }

    /// 返回面向用户的中文分类名称。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ShortDrama => "短剧",
            Self::ComicDrama => "漫剧",
            Self::AiFaceSwap => "AI 换脸",
            Self::AiRemix => "AI 魔改",
        }
    }
}

/// 视频列表排序方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum VideoSort {
    /// 当前热播（`hot_window`）。
    #[default]
    HotWindow,
    /// 历史总热度（`hot`）。
    Hot,
    /// 最新上架（`new`）。
    New,
    /// 最近更新（`latest`）。
    Latest,
    /// 最多收藏（`collect`）。
    Collect,
}

impl VideoSort {
    /// 返回所有排序选项。
    #[must_use]
    pub const fn all() -> [Self; 5] {
        [
            Self::HotWindow,
            Self::Hot,
            Self::New,
            Self::Latest,
            Self::Collect,
        ]
    }

    /// 返回面向用户的中文排序文案。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::HotWindow => "当前热播",
            Self::Hot => "总热度",
            Self::New => "最新上架",
            Self::Latest => "最近更新",
            Self::Collect => "最多收藏",
        }
    }
}

/// 榜单类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RankKind {
    /// 热播榜（`hot`）。
    Hot,
    /// 推荐榜（`recommend`）。
    Recommend,
    /// 飙升榜（`potential`）。
    Potential,
}

impl RankKind {
    /// 返回全部榜单类型。
    #[must_use]
    pub const fn all() -> [Self; 3] {
        [Self::Hot, Self::Recommend, Self::Potential]
    }

    /// 返回榜单中文名称。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Hot => "热播榜",
            Self::Recommend => "推荐榜",
            Self::Potential => "飙升榜",
        }
    }
}

/// 搜索范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum SearchScope {
    /// 全部类型。
    #[default]
    All,
    /// 短视频。
    Video,
    /// 长视频。
    LongVideo,
}

/// 视频卡片列表摘要项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoSummary {
    /// 视频唯一标识。
    pub id: VideoId,
    /// 视频标题。
    pub title: String,
    /// 封面地址（契约层返回已归一地址或占位标识）。
    pub cover_url: String,
    /// 所属一级分类。
    pub category: VideoCategory,
    /// 是否原创作品。
    pub is_original: bool,
    /// 是否热播作品。
    pub is_hot: bool,
    /// 是否已完结。
    pub is_finished: bool,
    /// 当前总集数或已更新集数。
    pub episode_count: u32,
    /// 累计播放量。
    pub play_count: u64,
    /// 单集或主片时长（秒）。
    pub duration_seconds: u32,
    /// 最近更新时间戳（秒）。
    pub last_ep_at: u64,
    /// 新片标记时间戳（秒，72 小时内展示「新片」角标）。
    pub new_at: u64,
    /// 中文标签列表。
    pub tags: Vec<String>,
}

/// 分集概要信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpisodeSummary {
    /// 分集集号。
    pub ep: EpisodeNumber,
    /// 分集标题。
    pub title: String,
    /// 分集时长（秒）。
    pub duration_seconds: u32,
    /// 是否提供 HEVC 高效编码流。
    pub has_hevc: bool,
}

/// 视频详情模型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoDetail {
    /// 视频唯一标识。
    pub id: VideoId,
    /// 视频标题。
    pub title: String,
    /// 简介描述。
    pub description: String,
    /// 封面地址。
    pub cover_url: String,
    /// 所属一级分类。
    pub category: VideoCategory,
    /// 是否原创。
    pub is_original: bool,
    /// 是否热播。
    pub is_hot: bool,
    /// 是否完结。
    pub is_finished: bool,
    /// 累计播放量。
    pub play_count: u64,
    /// 点赞数。
    pub like_count: u64,
    /// 收藏数。
    pub collect_count: u64,
    /// 创建时间戳（秒）。
    pub created_at: u64,
    /// 分集列表。
    pub episodes: Vec<EpisodeSummary>,
    /// 中文标签列表。
    pub tags: Vec<String>,
}

/// 独立评分统计。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoRating {
    /// 综合评分（0.0 - 10.0）。
    pub score: f32,
    /// 参与评分人数。
    pub rating_cnt: u32,
}

/// 按集号隔离的只读评论项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentItem {
    /// 评论唯一标识。
    pub id: u64,
    /// 所属集号。
    pub ep: EpisodeNumber,
    /// 评论者展示名。
    pub author_name: String,
    /// 评论正文。
    pub content: String,
    /// 点赞数。
    pub like_count: u32,
    /// 回复数。
    pub reply_count: u32,
    /// 发布时间戳（秒）。
    pub created_at: u64,
}
