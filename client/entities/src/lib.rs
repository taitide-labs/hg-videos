//! 客户端业务实体层：可复用视频卡片与信号驱动的目录只读状态仓库。

/// 目录、榜单、搜索、详情与观看历史只读状态仓库。
pub mod catalog_store;
/// 可复用视频摘要卡片组件。
pub mod video_card;

#[cfg(test)]
mod tests;
