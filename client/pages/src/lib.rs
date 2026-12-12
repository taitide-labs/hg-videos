//! 客户端业务页面层：发现、榜单、搜索、观看历史与视频详情页。

use std::rc::Rc;

use contracts_catalog::types::{EpisodeNumber, VideoId};

/// 视频详情页：集成播控面板、评分、选集与按集隔离评论。
pub mod detail;
/// 发现页：分类筛选、排序与响应式卡片列表。
pub mod discover;
/// 观看历史页：本地续播记录与一键续播。
pub mod history;
/// 榜单页：热播榜、推荐榜、飙升榜。
pub mod ranks;
/// 搜索页：防抢搜输入框、热门词/标签、联想词与搜索结果。
pub mod search;

#[cfg(test)]
mod tests;

/// 打开视频详情回调（视频标识、可选起始集号、可选起始进度秒数）。
pub type OpenDetailCallback = Rc<dyn Fn(VideoId, Option<EpisodeNumber>, u32)>;
/// 返回上一级页面回调。
pub type BackCallback = Rc<dyn Fn()>;
/// 跳转发现页回调。
pub type GoDiscoverCallback = Rc<dyn Fn()>;
