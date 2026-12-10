#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Unit & integration tests for `Rgba`, `roles!`, `DepthRule`, `ToneRef`,
//! `SystemAppearance` and `fingerprint()` (CORE-004 Slice 1).

use ouro_config::{EnumMap, KeyEnum};
use ouro_theme::{
    BaseMaterial, ColorError, ColorScheme, Contrast, DepthRule, GlassRole, Rgba, SurfaceRole,
    SystemAppearance, Tone, ToneRef, moinstech,
};

#[test]
fn rgba_parse_all_valid_forms() {
    assert_eq!(
        Rgba::parse("#abc").ok(),
        Some(Rgba::new(0xaa, 0xbb, 0xcc, 0xff))
    );
    assert_eq!(
        Rgba::parse("#abcd").ok(),
        Some(Rgba::new(0xaa, 0xbb, 0xcc, 0xdd))
    );
    assert_eq!(
        Rgba::parse("#171918").ok(),
        Some(Rgba::new(0x17, 0x19, 0x18, 0xff))
    );
    assert_eq!(
        Rgba::parse("#171918E6").ok(),
        Some(Rgba::new(0x17, 0x19, 0x18, 0xe6))
    );
    assert_eq!(Rgba::parse("#ffdd00").ok(), Some(Rgba::hex(0xFFDD00)));
}

#[test]
fn rgba_parse_errors_report_exact_offsets() {
    assert!(matches!(
        Rgba::parse("171918"),
        Err(ColorError::MissingHash { .. })
    ));
    assert!(matches!(
        Rgba::parse("#12345"),
        Err(ColorError::InvalidLength { len: 5, .. })
    ));
    assert!(matches!(
        Rgba::parse("#17G918"),
        Err(ColorError::InvalidHexDigit {
            offset: 3,
            byte: b'G',
            ..
        })
    ));
    assert!(matches!(
        Rgba::parse("#171918Z0"),
        Err(ColorError::InvalidHexDigit {
            offset: 7,
            byte: b'Z',
            ..
        })
    ));
}

#[test]
fn rgba_alpha_and_conversions() {
    let ink = Rgba::hex(0x171918);
    assert_eq!(ink.with_alpha(0.90), Rgba::new(23, 25, 24, 230));
    assert_eq!(ink.with_alpha(0.55), Rgba::new(23, 25, 24, 140));
    assert_eq!(ink.with_alpha(-0.5).a, 0);
    assert_eq!(ink.with_alpha(1.5).a, 255);

    let srgb = Rgba::new(255, 0, 128, 255).to_srgb_f32();
    assert!((srgb[0] - 1.0).abs() < 1e-6);
    assert!((srgb[1] - 0.0).abs() < 1e-6);
    assert!((srgb[2] - 128.0 / 255.0).abs() < 1e-6);
    assert!((srgb[3] - 1.0).abs() < 1e-6);

    let premul = Rgba::new(255, 255, 255, 128).to_linear_premul();
    let expected_a = 128.0 / 255.0;
    assert!((premul[3] - expected_a).abs() < 1e-6);
    assert!((premul[0] - expected_a).abs() < 1e-5);
}

#[test]
fn wcag_contrast_and_over_match_reference_values() {
    let black = Rgba::hex(0x000000);
    let white = Rgba::hex(0xFFFFFF);
    assert!((black.contrast(white) - 21.0).abs() < 0.01);
    assert!((white.contrast(black) - 21.0).abs() < 0.01);
    assert!((black.contrast(black) - 1.0).abs() < 1e-5);

    // CORE-004 S2 documented contrast ratios:
    let ink = Rgba::hex(0x171918);
    let canvas = Rgba::hex(0xFAF9F6);
    let text_muted = canvas.with_alpha(0.62);

    let bar_over_white = ink.with_alpha(0.55).over(white);
    let bar_text_ratio = canvas.over(bar_over_white).contrast(bar_over_white);
    let bar_muted_ratio = text_muted.over(bar_over_white).contrast(bar_over_white);
    assert!(
        (bar_text_ratio - 3.74).abs() < 0.05,
        "expected ~3.74, got {bar_text_ratio}"
    );
    assert!(
        (bar_muted_ratio - 2.43).abs() < 0.05,
        "expected ~2.43, got {bar_muted_ratio}"
    );

    // Original S2 0.85 reference values (10.63 / 5.21) and E38 0.90 values (12.62 / 6.24).
    let panel85_over_white = ink.with_alpha(0.85).over(white);
    let panel85_text = canvas.over(panel85_over_white).contrast(panel85_over_white);
    let panel85_muted = text_muted
        .over(panel85_over_white)
        .contrast(panel85_over_white);
    assert!(
        (panel85_text - 10.63).abs() < 0.1,
        "expected ~10.63 for 0.85, got {panel85_text}"
    );
    assert!(
        (panel85_muted - 5.21).abs() < 0.1,
        "expected ~5.21 for 0.85, got {panel85_muted}"
    );

    let panel_over_white = ink.with_alpha(0.90).over(white);
    let panel_text_ratio = canvas.over(panel_over_white).contrast(panel_over_white);
    let panel_muted_ratio = text_muted.over(panel_over_white).contrast(panel_over_white);
    assert!(
        panel_text_ratio > 12.5,
        "expected >12.5 for E38 0.90, got {panel_text_ratio}"
    );
    assert!(
        (panel_muted_ratio - 5.89).abs() < 0.05,
        "expected ~5.89 for E38 0.90, got {panel_muted_ratio}"
    );
}

#[test]
fn roles_match_interfaces_contract_and_key_enum() {
    let surface_names: Vec<&str> = SurfaceRole::ALL.iter().map(|r| r.name()).collect();
    assert_eq!(
        surface_names,
        vec!["bar", "panel", "popup", "tooltip", "osd"]
    );
    assert_eq!(<SurfaceRole as KeyEnum>::ALL.len(), 5);
    assert_eq!(SurfaceRole::from_name("tile"), None);

    let glass_names: Vec<&str> = GlassRole::ALL.iter().map(|r| r.name()).collect();
    assert_eq!(
        glass_names,
        vec![
            "bar", "pill", "panel", "tile", "popup", "tooltip", "osd", "knob"
        ]
    );
    assert_eq!(<GlassRole as KeyEnum>::ALL.len(), 8);
    assert_eq!(GlassRole::from_name("tile"), Some(GlassRole::Tile));

    // Verify EnumMap<SurfaceRole, String> works via ouro_config::KeyEnum.
    let mut map: EnumMap<SurfaceRole, String> = EnumMap::new();
    map.insert(SurfaceRole::Panel, "tinted".to_owned());
    assert_eq!(
        map.get(SurfaceRole::Panel).map(String::as_str),
        Some("tinted")
    );
    assert_eq!(map.get(SurfaceRole::Bar), None);
}

#[test]
fn depth_rule_and_tone_ref_resolution() {
    let fixed = DepthRule::Fixed(12.5);
    assert_eq!(fixed.eval(10.0), 12.5);
    assert_eq!(fixed.eval(100.0), 12.5);

    let bar_rule = DepthRule::Divide {
        by: 3.0,
        min: 4.0,
        max: 14.0,
    };
    for h in [1.0_f32, 12.0, 24.5, 37.75, 42.0, 128.0] {
        let expected = (h / 3.0_f32).clamp(4.0, 14.0);
        assert_eq!(bar_rule.eval(h).to_bits(), expected.to_bits());
    }

    assert_eq!(
        ToneRef::BaseDark.resolve(BaseMaterial::Regular),
        BaseMaterial::Regular.dark_tone()
    );
    assert_eq!(
        ToneRef::BaseLight.resolve(BaseMaterial::Regular),
        BaseMaterial::Regular.light_tone()
    );
    let custom = Tone {
        lift: 0.1,
        luminance: 0.5,
        luminance_mix: 0.2,
        lighten: 0.3,
        darken_to: 0.4,
        darken: 0.5,
    };
    assert_eq!(
        ToneRef::Explicit(custom).resolve(BaseMaterial::Clear),
        custom
    );
}

#[test]
fn system_appearance_portal_decoding() {
    assert_eq!(ColorScheme::from_portal(0), ColorScheme::NoPreference);
    assert_eq!(ColorScheme::from_portal(1), ColorScheme::Dark);
    assert_eq!(ColorScheme::from_portal(2), ColorScheme::Light);
    assert_eq!(ColorScheme::from_portal(99), ColorScheme::NoPreference);

    assert_eq!(Contrast::from_portal(0), Contrast::Normal);
    assert_eq!(Contrast::from_portal(1), Contrast::High);
    assert_eq!(Contrast::from_portal(42), Contrast::Normal);

    let app = SystemAppearance {
        color_scheme: ColorScheme::Dark,
        contrast: Contrast::Normal,
    };
    assert_eq!(app.color_scheme, ColorScheme::Dark);
}

#[test]
fn fingerprint_changes_iff_token_changes() {
    let base = moinstech();
    let fp1 = base.fingerprint();
    let fp2 = base.fingerprint();
    assert_eq!(fp1, fp2);
    assert_ne!(fp1, 0);

    let mut mutated_color = base.clone();
    mutated_color.color.text = Rgba::hex(0xFFFFFF);
    assert_ne!(mutated_color.fingerprint(), fp1);
    assert_eq!(mutated_color.glass_fingerprint(), base.glass_fingerprint());
    assert_ne!(
        mutated_color.non_glass_fingerprint(),
        base.non_glass_fingerprint()
    );

    let mut mutated_glass = base.clone();
    mutated_glass.glass.bar.refraction = 0.5;
    assert_ne!(mutated_glass.fingerprint(), fp1);
    assert_ne!(mutated_glass.glass_fingerprint(), base.glass_fingerprint());
    assert_eq!(
        mutated_glass.non_glass_fingerprint(),
        base.non_glass_fingerprint()
    );
}
