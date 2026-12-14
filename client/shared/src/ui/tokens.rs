//! OKLCH semantic color tokens, WCAG 2.2 contrast guardrails, and concentric radii.

use nsh_base::{Theme, theme};
use nsh_core::prelude::*;

/// Concentric radius hierarchy (`inner = max(0, outer - gap)`).
pub const RADIUS_XL: f32 = 16.0;
/// Poster card outer radius.
pub const RADIUS_LG: f32 = 12.0;
/// Standard control radius (buttons, inputs, segmented control shell).
pub const RADIUS_MD: f32 = 10.0;
/// Segmented control inner pill (`10 - 2`).
pub const RADIUS_INSET: f32 = 8.0;
/// Compact inner badge radius (`12 - 6`).
pub const RADIUS_SM: f32 = 6.0;

/// Desktop compact control height in points.
pub const CONTROL_H_DESKTOP: f32 = 32.0;
/// Mobile touch target minimum height (48dp per Android guideline).
pub const CONTROL_H_MOBILE: f32 = 48.0;

/// Converts OKLCH `(l, c, h_deg)` into clamped 24-bit sRGB `0xRRGGBB`.
#[must_use]
pub fn oklch_to_rgb24(l: f64, c: f64, h_deg: f64) -> u32 {
    let h_rad = h_deg.to_radians();
    let a = c * h_rad.cos();
    let b = c * h_rad.sin();

    let l_ = l + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l - 0.089_484_177_5 * a - 1.291_485_548_0 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r_lin = 4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3;
    let g_lin = -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3;
    let b_lin = -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3;

    let r = linear_to_srgb_u8(r_lin);
    let g = linear_to_srgb_u8(g_lin);
    let bl = linear_to_srgb_u8(b_lin);
    (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(bl)
}

fn linear_to_srgb_u8(val: f64) -> u8 {
    let clamped = val.clamp(0.0, 1.0);
    let encoded = if clamped <= 0.003_130_8 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    };
    let scaled = (encoded * 255.0).round().clamp(0.0, 255.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "scaled is clamped to 0.0..=255.0 before integer cast"
    )]
    {
        scaled as u8
    }
}

/// Computes WCAG 2.2 relative luminance for a 24-bit sRGB color.
#[must_use]
pub fn relative_luminance(rgb24: u32) -> f64 {
    let r = srgb_u8_to_linear(((rgb24 >> 16) & 0xff) as u8);
    let g = srgb_u8_to_linear(((rgb24 >> 8) & 0xff) as u8);
    let b = srgb_u8_to_linear((rgb24 & 0xff) as u8);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn srgb_u8_to_linear(channel: u8) -> f64 {
    let s = f64::from(channel) / 255.0;
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Computes WCAG 2.2 contrast ratio (`1.0..=21.0`) between two 24-bit sRGB colors.
#[must_use]
pub fn contrast_ratio(fg_rgb24: u32, bg_rgb24: u32) -> f64 {
    let l1 = relative_luminance(fg_rgb24);
    let l2 = relative_luminance(bg_rgb24);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Builds an adaptive color from Light and Dark OKLCH coordinates.
#[must_use]
pub fn oklch_pair(light: (f64, f64, f64), dark: (f64, f64, f64)) -> AdaptiveColor {
    AdaptiveColor::rgb(
        oklch_to_rgb24(light.0, light.1, light.2),
        oklch_to_rgb24(dark.0, dark.1, dark.2),
    )
}

/// Semantic Liquid Glass color palette derived from OKLCH coordinates.
#[derive(Debug, Clone, Copy)]
pub struct GlassPalette {
    /// Main canvas background.
    pub background: AdaptiveColor,
    /// Primary foreground text.
    pub foreground: AdaptiveColor,
    /// Card and grouped settings surface.
    pub card: AdaptiveColor,
    /// Floating Liquid Glass surface (translucent).
    pub glass_surface: AdaptiveColor,
    /// 1px specular glass border.
    pub glass_border: AdaptiveColor,
    /// Muted fill for hover wash and skeletons.
    pub muted: AdaptiveColor,
    /// Secondary metadata foreground (`>= 4.5:1` WCAG AA).
    pub muted_foreground: AdaptiveColor,
    /// Primary Apple-blue accent.
    pub primary: AdaptiveColor,
    /// Foreground on primary surfaces.
    pub primary_foreground: AdaptiveColor,
    /// Destructive action accent.
    pub destructive: AdaptiveColor,
    /// Destructive foreground.
    pub destructive_foreground: AdaptiveColor,
    /// Structural hairline border.
    pub border: AdaptiveColor,
    /// Keyboard focus ring.
    pub ring: AdaptiveColor,
    /// New-release badge fill.
    pub badge_new: AdaptiveColor,
    /// Original badge fill.
    pub badge_original: AdaptiveColor,
    /// Hot badge fill.
    pub badge_hot: AdaptiveColor,
    /// Update indicator badge fill.
    pub badge_update: AdaptiveColor,
    /// Dark poster bottom scrim for guaranteed contrast on bright covers.
    pub scrim_bottom: AdaptiveColor,
    /// Dark capsule scrim for corner badges and progress pills.
    pub scrim_badge: AdaptiveColor,
    /// Crisp white foreground on dark poster scrims.
    pub on_scrim: AdaptiveColor,
}

/// Returns the canonical Apple Liquid Glass OKLCH semantic palette.
#[must_use]
pub fn palette() -> GlassPalette {
    GlassPalette {
        background: oklch_pair((0.985, 0.004, 250.0), (0.135, 0.008, 255.0)),
        foreground: oklch_pair((0.185, 0.012, 255.0), (0.955, 0.006, 250.0)),
        card: oklch_pair((0.996, 0.002, 250.0), (0.178, 0.010, 255.0)),
        glass_surface: oklch_pair((0.985, 0.005, 250.0), (0.190, 0.012, 255.0)).opacity(0.84),
        glass_border: oklch_pair((0.860, 0.008, 250.0), (0.950, 0.005, 250.0)).opacity(0.28),
        muted: oklch_pair((0.945, 0.006, 250.0), (0.225, 0.010, 255.0)),
        muted_foreground: oklch_pair((0.455, 0.012, 255.0), (0.695, 0.010, 250.0)),
        primary: oklch_pair((0.545, 0.195, 255.0), (0.665, 0.185, 252.0)),
        primary_foreground: oklch_pair((0.990, 0.002, 250.0), (0.140, 0.010, 255.0)),
        destructive: oklch_pair((0.555, 0.215, 25.0), (0.655, 0.205, 25.0)),
        destructive_foreground: oklch_pair((0.990, 0.002, 250.0), (0.140, 0.010, 255.0)),
        border: oklch_pair((0.895, 0.006, 250.0), (0.275, 0.010, 255.0)),
        ring: oklch_pair((0.565, 0.195, 255.0), (0.685, 0.185, 252.0)),
        badge_new: oklch_pair((0.520, 0.155, 155.0), (0.675, 0.155, 155.0)),
        badge_original: oklch_pair((0.520, 0.175, 285.0), (0.685, 0.170, 285.0)),
        badge_hot: oklch_pair((0.545, 0.195, 35.0), (0.705, 0.190, 38.0)),
        badge_update: oklch_pair((0.545, 0.195, 255.0), (0.665, 0.185, 252.0)),
        scrim_bottom: oklch_pair((0.100, 0.008, 255.0), (0.080, 0.008, 255.0)).opacity(0.84),
        scrim_badge: oklch_pair((0.140, 0.008, 255.0), (0.120, 0.008, 255.0)).opacity(0.76),
        on_scrim: oklch_pair((0.985, 0.002, 250.0), (0.985, 0.002, 250.0)),
    }
}

/// Registers the Apple Liquid Glass OKLCH theme into NSH's active token store.
pub fn install_liquid_glass_theme() {
    let pal = palette();
    let mut t = Theme::default();
    t.background = pal.background;
    t.foreground = pal.foreground;
    t.card = pal.card;
    t.card_foreground = pal.foreground;
    t.popover = pal.card;
    t.popover_foreground = pal.foreground;
    t.primary = pal.primary;
    t.primary_foreground = pal.primary_foreground;
    t.secondary = pal.muted;
    t.secondary_foreground = pal.foreground;
    t.muted = pal.muted;
    t.muted_foreground = pal.muted_foreground;
    t.accent = pal.muted;
    t.accent_foreground = pal.foreground;
    t.destructive = pal.destructive;
    t.border = pal.border;
    t.input = pal.border;
    t.ring = pal.ring;
    t.sidebar = pal.card;
    t.sidebar_foreground = pal.foreground;
    t.sidebar_accent = pal.muted;
    t.sidebar_accent_foreground = pal.foreground;
    t.sidebar_border = pal.border;
    t.radius = px(RADIUS_MD);
    t.set_color("glass-surface", pal.glass_surface);
    t.set_color("glass-border", pal.glass_border);
    t.set_color("badge-new", pal.badge_new);
    t.set_color("badge-original", pal.badge_original);
    t.set_color("badge-hot", pal.badge_hot);
    t.set_color("badge-update", pal.badge_update);
    t.set_color("scrim-bottom", pal.scrim_bottom);
    t.set_color("scrim-badge", pal.scrim_badge);
    t.set_color("on-scrim", pal.on_scrim);
    set_tokens(t);
}

/// Reads the current NSH theme.
#[must_use]
pub fn current_theme() -> std::sync::Arc<Theme> {
    theme()
}

/// Applies the user's selected appearance mode.
pub fn apply_appearance(mode: u8) {
    let appearance = match mode {
        1 => Appearance::Light,
        2 => Appearance::Dark,
        _ => Appearance::System,
    };
    set_color_scheme(appearance);
}
