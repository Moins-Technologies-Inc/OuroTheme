#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Slice 2 unit tests: scales, variants, auto/high_contrast, v1->v2 migration,
//! contrast off/warn/enforce + glass warn_only, and glass_only reload detection.

use ouro_theme::{
    ColorScheme, ColorToken, Contrast, ContrastCheckMode, ContrastTarget, DepthRule, GlassRole,
    MOINSTECH_TOML, ResolveOptions, Rgba, SystemAppearance, ThemeMode, ThemeModeConfig,
    ThemeSource, WarningKind, load_toml_with_options,
};

const MULTI_VARIANT_TOML: &str = r##"
[theme]
name = "aurora"
display_name = "Aurora"
version = 2
modes = ["dark", "light"]

[palette]
ink = "#101214"
canvas = "#F8F9FA"
accent = "#FFCC00"
surface = "#1B1E22"
raised = "#282C32"

[color]
text = "canvas"
panel = "ink / 0.95"
tile_active = "accent"
text_on_accent = "ink"

[variants.light.palette]
ink = "#F2F4F7"
canvas = "#111315"
surface = "#E6E9EE"
raised = "#D8DDE6"

[variants.light.color]
text = "canvas"
panel = "ink / 0.95"

[variants.high_contrast.palette]
ink = "#000000"
canvas = "#FFFFFF"
accent = "#FFFF00"

[variants.high_contrast.color]
text = "canvas"
text_muted = "canvas"
panel = "ink"
"##;

const V1_MIGRATION_TOML: &str = r##"
[theme]
name = "legacy-glass"
display_name = "Legacy Glass"
version = 1
modes = ["dark"]

[glass.bar]
base = "regular"
depth = { ratio = 0.25, min = 4.0, max = 14.0 }
tint = "ink / 0.55"
radius = 19
fallback = "ink / 0.90"
"##;

const V0_MIGRATION_TOML: &str = r##"
[theme]
name = "ancient"
display_name = "Ancient"
version = 0
modes = ["dark"]
"##;

const FUTURE_VERSION_TOML: &str = r##"
[theme]
name = "future"
display_name = "Future Theme"
version = 99
modes = ["dark"]

[palette]
accent = "#00DD88"
"##;

#[test]
fn font_and_spacing_scales_multiply_tokens() {
    let base = load_toml_with_options(
        MOINSTECH_TOML,
        ThemeSource::Embedded,
        &ResolveOptions::default(),
    )
    .expect("base resolves");

    let opts = ResolveOptions {
        font_scale: 1.5,
        spacing_scale: 2.0,
        ..ResolveOptions::default()
    };
    let scaled =
        load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &opts).expect("scaled");

    assert!(
        (scaled.theme.typography.size_body - base.theme.typography.size_body * 1.5).abs() < 1e-4
    );
    assert!(
        (scaled.theme.typography.size_title - base.theme.typography.size_title * 1.5).abs() < 1e-4
    );
    assert!(
        (scaled.theme.typography.size_small - base.theme.typography.size_small * 1.5).abs() < 1e-4
    );
    assert!(
        (scaled.theme.typography.size_icon - base.theme.typography.size_icon * 1.5).abs() < 1e-4
    );
    assert!((scaled.theme.space.panel_padding - base.theme.space.panel_padding * 2.0).abs() < 1e-4);
    assert!(
        (scaled.theme.space.control_padding.v - base.theme.space.control_padding.v * 2.0).abs()
            < 1e-4
    );
    assert!(
        (scaled.theme.space.control_padding.h - base.theme.space.control_padding.h * 2.0).abs()
            < 1e-4
    );
    assert_ne!(scaled.theme.fingerprint(), base.theme.fingerprint());
}

#[test]
fn auto_mode_maps_portal_color_schemes_and_unknown_values() {
    let check = |scheme: ColorScheme, expected_mode: ThemeMode, expected_text: Rgba| {
        let opts = ResolveOptions {
            mode: ThemeModeConfig::Auto,
            system: SystemAppearance {
                color_scheme: scheme,
                contrast: Contrast::Normal,
            },
            ..ResolveOptions::default()
        };
        let out = load_toml_with_options(MULTI_VARIANT_TOML, ThemeSource::Embedded, &opts)
            .expect("multi-variant resolves");
        assert_eq!(out.theme.meta.mode, expected_mode);
        assert_eq!(out.theme.color.text, expected_text);
    };

    check(
        ColorScheme::NoPreference,
        ThemeMode::Dark,
        Rgba::hex(0xF8F9FA),
    );
    check(ColorScheme::Dark, ThemeMode::Dark, Rgba::hex(0xF8F9FA));
    check(ColorScheme::Light, ThemeMode::Light, Rgba::hex(0x111315));
    check(
        ColorScheme::from_portal(42),
        ThemeMode::Dark,
        Rgba::hex(0xF8F9FA),
    );

    // MoinsTech only has dark mode: auto + Light falls back to dark.
    let opts = ResolveOptions {
        mode: ThemeModeConfig::Auto,
        system: SystemAppearance {
            color_scheme: ColorScheme::Light,
            contrast: Contrast::Normal,
        },
        ..ResolveOptions::default()
    };
    let mt = load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &opts)
        .expect("moinstech fallback to dark");
    assert_eq!(mt.theme.meta.mode, ThemeMode::Dark);
}

#[test]
fn high_contrast_variant_selected_only_when_enabled_and_portal_high() {
    let disabled = ResolveOptions {
        follow_high_contrast: false,
        system: SystemAppearance {
            color_scheme: ColorScheme::Dark,
            contrast: Contrast::High,
        },
        ..ResolveOptions::default()
    };
    let out_off = load_toml_with_options(MULTI_VARIANT_TOML, ThemeSource::Embedded, &disabled)
        .expect("hc disabled");
    assert_eq!(out_off.theme.palette.ink, Rgba::hex(0x101214));

    let enabled = ResolveOptions {
        follow_high_contrast: true,
        system: SystemAppearance {
            color_scheme: ColorScheme::Dark,
            contrast: Contrast::High,
        },
        ..ResolveOptions::default()
    };
    let out_on = load_toml_with_options(MULTI_VARIANT_TOML, ThemeSource::Embedded, &enabled)
        .expect("hc enabled");
    assert_eq!(out_on.theme.palette.ink, Rgba::hex(0x000000));
    assert_eq!(out_on.theme.palette.canvas, Rgba::hex(0xFFFFFF));
    assert_eq!(out_on.theme.color.text_muted, Rgba::hex(0xFFFFFF));
}

#[test]
fn v1_to_v2_migration_converts_depth_ratio_with_warning_and_rejects_v0() {
    let out = load_toml_with_options(
        V1_MIGRATION_TOML,
        ThemeSource::Embedded,
        &ResolveOptions::default(),
    )
    .expect("v1 migrates to v2");
    assert_eq!(
        out.theme.glass.get(GlassRole::Bar).depth,
        DepthRule::Divide {
            by: 4.0,
            min: 4.0,
            max: 14.0,
        }
    );
    assert!(
        out.warnings
            .iter()
            .any(|w| w.kind == WarningKind::MigratedToken && w.token == "glass.bar.depth"),
        "expected migration warning for glass.bar.depth, got {:?}",
        out.warnings
    );

    let err = load_toml_with_options(
        V0_MIGRATION_TOML,
        ThemeSource::Embedded,
        &ResolveOptions::default(),
    );
    assert!(err.is_err(), "version 0 must fail migration");

    let future = load_toml_with_options(
        FUTURE_VERSION_TOML,
        ThemeSource::Embedded,
        &ResolveOptions::default(),
    )
    .expect("newer version loads known tokens");
    assert_eq!(future.theme.palette.accent, Rgba::hex(0x00DD88));
    assert!(
        future
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::NewerFormatVersion)
    );
}

#[test]
fn contrast_modes_and_glass_warn_only_ratios() {
    // MoinsTech bar_text and bar_text_muted over glass(bar) are warn-only (~3.74:1 and ~2.43:1).
    let enforce_opts = ResolveOptions {
        contrast_check: ContrastCheckMode::Enforce,
        ..ResolveOptions::default()
    };
    let mt = load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &enforce_opts)
        .expect("glass pairs must never reject under Enforce");

    let bar_text = mt
        .contrast
        .iter()
        .find(|r| {
            r.foreground == ColorToken::BarText
                && r.background == ContrastTarget::Glass(GlassRole::Bar)
        })
        .expect("bar_text report");
    assert!(bar_text.warn_only);
    assert!(
        (bar_text.worst_ratio - 3.74).abs() < 0.05,
        "got {}",
        bar_text.worst_ratio
    );

    let bar_muted = mt
        .contrast
        .iter()
        .find(|r| {
            r.foreground == ColorToken::BarTextMuted
                && r.background == ContrastTarget::Glass(GlassRole::Bar)
        })
        .expect("bar_text_muted report");
    assert!(bar_muted.warn_only);
    assert!(
        (bar_muted.worst_ratio - 2.43).abs() < 0.05,
        "got {}",
        bar_muted.worst_ratio
    );

    // Low-contrast non-glass pair: Off succeeds with no reports, Warn warns, Enforce rejects.
    let low_contrast = r##"
[theme]
name = "low"
version = 2
[palette]
ink = "#202020"
canvas = "#282828"
"##;
    let off = load_toml_with_options(
        low_contrast,
        ThemeSource::Embedded,
        &ResolveOptions {
            contrast_check: ContrastCheckMode::Off,
            ..ResolveOptions::default()
        },
    )
    .expect("off passes");
    assert!(off.contrast.is_empty());

    let warn = load_toml_with_options(
        low_contrast,
        ThemeSource::Embedded,
        &ResolveOptions {
            contrast_check: ContrastCheckMode::Warn,
            ..ResolveOptions::default()
        },
    )
    .expect("warn passes");
    assert!(
        warn.warnings
            .iter()
            .any(|w| w.kind == WarningKind::ContrastBelowThreshold && !w.warn_only)
    );

    let enforced = load_toml_with_options(low_contrast, ThemeSource::Embedded, &enforce_opts);
    assert!(
        enforced.is_err(),
        "enforce must reject non-glass contrast violation"
    );
}
