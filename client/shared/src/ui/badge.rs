//! 语义角标与状态胶囊控件（原创、热播、新片、集数与剧本标记）。

use nsh_base::theme;
use nsh_core::prelude::*;

/// 角标语义色调。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    /// 主品牌强调色（如「原创」）。
    Primary,
    /// 辅助强调色（如「热播」「新片」）。
    Accent,
    /// 柔和中性色（如集数与分类）。
    Muted,
    /// 告警与异常状态色。
    Destructive,
}

/// 构造只读状态角标。
pub fn pill_badge(label: impl IntoReactive<SharedString>, tone: BadgeTone) -> impl IntoElement {
    let bg = move || match tone {
        BadgeTone::Primary => theme().primary,
        BadgeTone::Accent => theme().accent,
        BadgeTone::Muted => theme().muted,
        BadgeTone::Destructive => theme().destructive,
    };
    let fg = move || match tone {
        BadgeTone::Primary => theme().primary_foreground,
        BadgeTone::Accent => theme().accent_foreground,
        BadgeTone::Muted => theme().muted_foreground,
        BadgeTone::Destructive => theme().primary_foreground,
    };
    view()
        .px_2()
        .py_1()
        .rounded(px(6.0))
        .bg(bg)
        .child(text(label).text_xs().text_color(fg))
}
