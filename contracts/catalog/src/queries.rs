//! 目录与搜索读操作契约定义。

use contracts_core::{ContractRequest, PageRequest, PageResponse};

use crate::types::{
    CommentItem, EpisodeNumber, RankKind, SearchScope, VideoCategory, VideoDetail, VideoId,
    VideoRating, VideoSort, VideoSummary,
};

/// 查询发现页或分类下的视频列表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListVideosQuery {
    /// 可选分类筛选，为空表示全站发现。
    pub category: Option<VideoCategory>,
    /// 排序策略。
    pub sort: VideoSort,
    /// 仅看原创。
    pub original_only: bool,
    /// 可选中文标签筛选。
    pub tag: Option<String>,
    /// 分页参数。
    pub page: PageRequest,
}

impl ContractRequest for ListVideosQuery {
    type Response = PageResponse<VideoSummary>;
}

/// 查询榜单视频列表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListRanksQuery {
    /// 榜单类型。
    pub kind: RankKind,
}

impl ContractRequest for ListRanksQuery {
    type Response = Vec<VideoSummary>;
}

/// 查询热门搜索词与热门标签。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchHotQuery {
    /// 搜索范围。
    pub scope: SearchScope,
}

/// 热门搜索返回载荷。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchHotResponse {
    /// 热门搜索关键词。
    pub hot_keywords: Vec<String>,
    /// 热门中文标签。
    pub hot_tags: Vec<String>,
}

impl ContractRequest for SearchHotQuery {
    type Response = SearchHotResponse;
}

/// 搜索联想词查询。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchSuggestQuery {
    /// 输入关键词（长度不超过 200）。
    pub query: String,
    /// 搜索范围。
    pub scope: SearchScope,
}

impl ContractRequest for SearchSuggestQuery {
    type Response = Vec<String>;
}

/// 关键词搜索结果查询。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchVideosQuery {
    /// 搜索关键词。
    pub query: String,
    /// 搜索范围。
    pub scope: SearchScope,
    /// 分页参数。
    pub page: PageRequest,
}

impl ContractRequest for SearchVideosQuery {
    type Response = PageResponse<VideoSummary>;
}

/// 获取视频详情。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetVideoDetailQuery {
    /// 目标视频标识。
    pub id: VideoId,
}

impl ContractRequest for GetVideoDetailQuery {
    type Response = VideoDetail;
}

/// 获取视频独立评分统计。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GetVideoRatingQuery {
    /// 目标视频标识。
    pub id: VideoId,
}

impl ContractRequest for GetVideoRatingQuery {
    type Response = VideoRating;
}

/// 按集号隔离获取只读评论列表。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListCommentsQuery {
    /// 目标视频标识。
    pub id: VideoId,
    /// 目标分集集号。
    pub ep: EpisodeNumber,
    /// 分页参数。
    pub page: PageRequest,
}

impl ContractRequest for ListCommentsQuery {
    type Response = PageResponse<CommentItem>;
}
