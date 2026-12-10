#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Golden resolved MoinsTech TOML dump, contrast enforcement rules, and
//! `proptest` property tests (CORE-004 Slice 1).

use ouro_theme::{
    ColorToken, ContrastCheckMode, MOINSTECH_TOML, Rgba, ThemeError, ThemeSource,
    dump_resolved_toml, load_toml_str, load_toml_with_override, moinstech,
};
use proptest::prelude::*;

#[test]
fn golden_moinstech_resolved_toml_is_deterministic_and_complete() {
    let theme = moinstech();
    let dump1 = dump_resolved_toml(&theme);
    let dump2 = dump_resolved_toml(&theme);
    assert_eq!(dump1, dump2);
    assert!(dump1.contains("name = \"moinstech\""));
    assert!(dump1.contains("panel = \"#171918E6\""));
    assert!(dump1.contains("fallback = \"#171918E6\""));
    assert!(dump1.contains("tint = \"#3D403E8C\""));
    // Must parse back as valid TOML.
    let parsed: toml_edit::DocumentMut = dump1.parse().expect("golden dump is valid TOML");
    assert!(parsed.get("palette").is_some());
    assert!(parsed.get("ansi").is_some());
    assert!(parsed.get("color").is_some());
    assert!(parsed.get("glass").is_some());
}

#[test]
fn contrast_enforce_rejects_non_glass_but_warns_only_for_glass() {
    // Default MoinsTech passes Enforce: non-glass pairs pass, glass pairs are warn-only.
    let ok = load_toml_str(
        MOINSTECH_TOML,
        ThemeSource::Embedded,
        ContrastCheckMode::Enforce,
    )
    .expect("embedded MoinsTech must pass Enforce (glass pairs are warn-only)");
    assert!(
        ok.warnings
            .iter()
            .any(|w| w.warn_only && w.token.contains("bar_text")),
        "expected warn-only contrast warning for bar_text over glass(bar)"
    );

    // Override color.text to ink (same as panel) -> Enforce rejects!
    let bad = load_toml_with_override(
        MOINSTECH_TOML,
        "[color]\ntext = \"ink\"\n",
        ThemeSource::Embedded,
        ContrastCheckMode::Enforce,
    );
    assert!(matches!(bad, Err(ThemeError::ContrastViolation { .. })));

    // Under Warn, same override succeeds with a non-warn_only warning.
    let warned = load_toml_with_override(
        MOINSTECH_TOML,
        "[color]\ntext = \"ink\"\n",
        ThemeSource::Embedded,
        ContrastCheckMode::Warn,
    )
    .expect("Warn mode succeeds");
    assert!(
        warned
            .warnings
            .iter()
            .any(|w| !w.warn_only && w.token == "color.text")
    );
}

proptest! {
    #[test]
    fn resolution_is_total_for_any_valid_palette(
        r in any::<u8>(),
        g in any::<u8>(),
        b in any::<u8>(),
    ) {
        let hex = format!("#{r:02X}{g:02X}{b:02X}");
        let ov = format!("[palette]\naccent = \"{hex}\"\n");
        let outcome = load_toml_with_override(
            MOINSTECH_TOML,
            &ov,
            ThemeSource::Embedded,
            ContrastCheckMode::Off,
        ).expect("valid palette override must resolve");
        prop_assert_eq!(outcome.theme.palette.accent, Rgba::new(r, g, b, 255));
        prop_assert_eq!(outcome.theme.color.status, Rgba::new(r, g, b, 255));
    }

    #[test]
    fn overriding_one_color_token_changes_only_that_token_and_fingerprint(
        token_idx in 0..ColorToken::ALL.len(),
        alpha in 1u8..=254u8,
    ) {
        let base = moinstech();
        let tok = ColorToken::ALL[token_idx];
        let a_f32 = f32::from(alpha) / 255.0;
        // Pick a palette ref guaranteed to differ from current value.
        let candidate_ref = if tok.get(&base.color).r == 0xFF && tok.get(&base.color).g == 0x9E {
            format!("secondary / {a_f32:.6}")
        } else {
            format!("danger / {a_f32:.6}")
        };
        let ov = format!("[color]\n{} = \"{candidate_ref}\"\n", tok.key_name());
        let outcome = load_toml_with_override(
            MOINSTECH_TOML,
            &ov,
            ThemeSource::Embedded,
            ContrastCheckMode::Off,
        ).expect("valid color override");

        let new_val = tok.get(&outcome.theme.color);
        let old_val = tok.get(&base.color);
        prop_assert_ne!(new_val, old_val);
        prop_assert_ne!(outcome.theme.fingerprint(), base.fingerprint());

        for &other in ColorToken::ALL {
            if other != tok {
                prop_assert_eq!(
                    other.get(&outcome.theme.color),
                    other.get(&base.color),
                    "overriding {} must not alter {}",
                    tok.name(),
                    other.name()
                );
            }
        }
    }
}
