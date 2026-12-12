//! 应用级样式化基础控件库，统一封装 `nsh_base` 语义原语。

/// 角标与状态胶囊控件。
pub mod badge;
/// 统一样式化操作按钮与导航按钮。
pub mod button;
/// 分类与排序筛选胶囊。
pub mod chip;
/// 统一 SVG 图标组件。
pub mod icon;
/// 受控且兼容 CJK 组合态的文本输入控件。
pub mod input;
/// 空态与 RFC 9457 错误重试面板。
pub mod state_panel;
/// 通用容器、区块标题、页签栏、分割线与进度条控件。
pub mod surface;

#[cfg(test)]
mod tests;
