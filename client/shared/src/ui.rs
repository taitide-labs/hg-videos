//! 应用级样式化基础控件库，统一封装 `nsh_base` 语义原语。

/// 角标与状态胶囊控件。
pub mod badge;
/// 统一样式化操作按钮。
pub mod button;
/// 分类与排序筛选胶囊。
pub mod chip;
/// 空态与 RFC 9457 错误重试面板。
pub mod state_panel;

#[cfg(test)]
mod tests;
