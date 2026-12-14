//! Unified 24x24 linear SVG icon family (1.75px stroke, currentColor).

use nsh_core::element::ImageSrc;
use nsh_core::prelude::*;

/// Semantic icon names across the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconName {
    /// Discover grid icon.
    Discover,
    /// Ranking trophy/flame icon.
    Rank,
    /// Search magnifying glass.
    Search,
    /// Settings sliders/gear.
    Settings,
    /// Play triangle.
    Play,
    /// Pause bars.
    Pause,
    /// Volume high.
    Volume,
    /// Volume muted.
    VolumeMute,
    /// Enter fullscreen.
    Fullscreen,
    /// Exit fullscreen.
    ExitFullscreen,
    /// Next episode / skip forward.
    SkipNext,
    /// Previous episode / skip back.
    SkipPrev,
    /// Playback speed gauge.
    Speed,
    /// Follow / star outline.
    Bookmark,
    /// Followed / star filled.
    BookmarkFilled,
    /// Dislike / eye-off.
    EyeOff,
    /// Filter funnel.
    Filter,
    /// Back arrow.
    ChevronLeft,
    /// Forward arrow.
    ChevronRight,
    /// Close X.
    Close,
    /// Refresh / retry.
    Refresh,
    /// Trash / clear cache.
    Trash,
    /// Update / download arrow.
    Sparkles,
    /// Warning triangle.
    AlertTriangle,
    /// More vertical dots.
    More,
    /// Sun (light theme).
    Sun,
    /// Moon (dark theme).
    Moon,
    /// Monitor (system theme).
    Monitor,
}

fn svg_paths(name: IconName) -> &'static str {
    match name {
        IconName::Discover => {
            r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>"#
        }
        IconName::Rank => {
            r#"<path d="M12 3c2.5 3.2 5 5.6 5 9.2a5 5 0 0 1-10 0c0-1.9.9-3.6 2-5 .3 1.4 1.2 2.2 2 2.2.8 0 1.4-.9 1-2.4-.3-1.2-.2-2.6 0-4z"/>"#
        }
        IconName::Search => r#"<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>"#,
        IconName::Settings => {
            r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.6 1.6 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.6 1.6 0 0 0-1.8-.3 1.6 1.6 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.2a1.6 1.6 0 0 0-1-1.5 1.6 1.6 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.6 1.6 0 0 0 .3-1.8 1.6 1.6 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.2a1.6 1.6 0 0 0 1.5-1 1.6 1.6 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.6 1.6 0 0 0 1.8.3h.1a1.6 1.6 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.2a1.6 1.6 0 0 0 1 1.5 1.6 1.6 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.6 1.6 0 0 0-.3 1.8v.1a1.6 1.6 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.2a1.6 1.6 0 0 0-1.4 1z"/>"#
        }
        IconName::Play => r#"<polygon points="6 4 20 12 6 20 6 4" fill="currentColor"/>"#,
        IconName::Pause => {
            r#"<rect x="6" y="4" width="4" height="16" rx="1" fill="currentColor"/><rect x="14" y="4" width="4" height="16" rx="1" fill="currentColor"/>"#
        }
        IconName::Volume => {
            r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M18.8 5.8a9 9 0 0 1 0 12.4"/>"#
        }
        IconName::VolumeMute => {
            r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="m22 9-6 6"/><path d="m16 9 6 6"/>"#
        }
        IconName::Fullscreen => {
            r#"<path d="M8 3H5a2 2 0 0 0-2 2v3"/><path d="M21 8V5a2 2 0 0 0-2-2h-3"/><path d="M3 16v3a2 2 0 0 0 2 2h3"/><path d="M16 21h3a2 2 0 0 0 2-2v-3"/>"#
        }
        IconName::ExitFullscreen => {
            r#"<path d="M8 3v3a2 2 0 0 1-2 2H3"/><path d="M21 8h-3a2 2 0 0 1-2-2V3"/><path d="M3 16h3a2 2 0 0 1 2 2v3"/><path d="M16 21v-3a2 2 0 0 1 2-2h3"/>"#
        }
        IconName::SkipNext => {
            r#"<polygon points="5 4 15 12 5 20 5 4"/><line x1="19" y1="5" x2="19" y2="19"/>"#
        }
        IconName::SkipPrev => {
            r#"<polygon points="19 20 9 12 19 4 19 20"/><line x1="5" y1="19" x2="5" y2="5"/>"#
        }
        IconName::Speed => r#"<path d="M12 14l4-4"/><path d="M3.3 19a10 10 0 1 1 17.4 0"/>"#,
        IconName::Bookmark => r#"<path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/>"#,
        IconName::BookmarkFilled => {
            r#"<path d="M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z" fill="currentColor"/>"#
        }
        IconName::EyeOff => {
            r#"<path d="M17.9 17.9A10.1 10.1 0 0 1 12 20c-7 0-11-8-11-8a18.5 18.5 0 0 1 5.1-5.9"/><path d="M9.9 4.2A9.1 9.1 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.2 3.2"/><line x1="2" y1="2" x2="22" y2="22"/>"#
        }
        IconName::Filter => r#"<polygon points="22 3 2 3 10 12.5 10 19 14 21 14 12.5 22 3"/>"#,
        IconName::ChevronLeft => r#"<path d="m15 18-6-6 6-6"/>"#,
        IconName::ChevronRight => r#"<path d="m9 18 6-6-6-6"/>"#,
        IconName::Close => r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#,
        IconName::Refresh => r#"<path d="M21 12a9 9 0 1 1-3-6.7L21 8"/><path d="M21 3v5h-5"/>"#,
        IconName::Trash => {
            r#"<path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/>"#
        }
        IconName::Sparkles => {
            r#"<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/>"#
        }
        IconName::AlertTriangle => {
            r#"<path d="M10.3 3.9 1.8 18a2 2 0 0 0 1.7 3h17a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/>"#
        }
        IconName::More => {
            r#"<circle cx="12" cy="5" r="1.5" fill="currentColor"/><circle cx="12" cy="12" r="1.5" fill="currentColor"/><circle cx="12" cy="19" r="1.5" fill="currentColor"/>"#
        }
        IconName::Sun => {
            r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.9 4.9 1.4 1.4"/><path d="m17.7 17.7 1.4 1.4"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.3 17.7-1.4 1.4"/><path d="m19.1 4.9-1.4 1.4"/>"#
        }
        IconName::Moon => r#"<path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"/>"#,
        IconName::Monitor => {
            r#"<rect x="2" y="3" width="20" height="14" rx="2"/><line x1="8" y1="21" x2="16" y2="21"/><line x1="12" y1="17" x2="12" y2="21"/>"#
        }
    }
}

/// Renders a crisp vector icon from the unified SVG family.
pub fn icon(
    name: IconName,
    size_pt: f32,
    tint: impl IntoReactive<AdaptiveColor> + 'static,
) -> impl IntoElement {
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        svg_paths(name)
    );
    svg(ImageSrc::svg_markup(&markup))
        .size(px(size_pt))
        .text_color(tint)
}
