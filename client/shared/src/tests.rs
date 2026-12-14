//! Automated WCAG 2.2 AA contrast and concentric radius invariants for Liquid Glass tokens.

use super::ui::tokens::{
    RADIUS_INSET, RADIUS_LG, RADIUS_MD, RADIUS_SM, contrast_ratio, oklch_to_rgb24,
};

#[test]
fn light_and_dark_text_pairs_meet_wcag_aa_contrast() {
    let light_bg = oklch_to_rgb24(0.985, 0.004, 250.0);
    let light_fg = oklch_to_rgb24(0.185, 0.012, 255.0);
    let light_muted = oklch_to_rgb24(0.455, 0.012, 255.0);
    let light_primary = oklch_to_rgb24(0.545, 0.195, 255.0);
    let light_on_primary = oklch_to_rgb24(0.990, 0.002, 250.0);

    assert!(contrast_ratio(light_fg, light_bg) >= 12.0);
    assert!(contrast_ratio(light_muted, light_bg) >= 4.5);
    assert!(contrast_ratio(light_on_primary, light_primary) >= 4.5);

    let dark_bg = oklch_to_rgb24(0.135, 0.008, 255.0);
    let dark_fg = oklch_to_rgb24(0.955, 0.006, 250.0);
    let dark_muted = oklch_to_rgb24(0.695, 0.010, 250.0);
    let dark_primary = oklch_to_rgb24(0.665, 0.185, 252.0);
    let dark_on_primary = oklch_to_rgb24(0.140, 0.010, 255.0);

    assert!(contrast_ratio(dark_fg, dark_bg) >= 12.0);
    assert!(contrast_ratio(dark_muted, dark_bg) >= 4.5);
    assert!(contrast_ratio(dark_on_primary, dark_primary) >= 4.5);
}

#[test]
fn poster_scrim_and_badges_guarantee_high_contrast() {
    let scrim = oklch_to_rgb24(0.100, 0.008, 255.0);
    let on_scrim = oklch_to_rgb24(0.985, 0.002, 250.0);
    assert!(contrast_ratio(on_scrim, scrim) >= 15.0);

    let badge_new = oklch_to_rgb24(0.520, 0.155, 155.0);
    let badge_original = oklch_to_rgb24(0.520, 0.175, 285.0);
    let badge_hot = oklch_to_rgb24(0.545, 0.195, 35.0);
    assert!(contrast_ratio(on_scrim, badge_new) >= 4.5);
    assert!(contrast_ratio(on_scrim, badge_original) >= 4.5);
    assert!(contrast_ratio(on_scrim, badge_hot) >= 4.5);
}

#[test]
fn concentric_radii_maintain_monotonic_scale() {
    const {
        assert!(RADIUS_LG > RADIUS_MD);
        assert!(RADIUS_MD > RADIUS_INSET);
        assert!(RADIUS_INSET > RADIUS_SM);
    }
    assert!((RADIUS_MD - RADIUS_INSET - 2.0).abs() < f32::EPSILON);
}
