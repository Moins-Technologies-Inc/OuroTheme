#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Acceptance 1b: Every one of the 58 grassfield-trial colour values resolves to
//! a palette entry (+alpha), an ANSI entry, or a documented exclusion.

use ouro_theme::{Rgba, moinstech};

fn parse_fixture_color(literal: &str) -> Rgba {
    let trimmed = literal.trim();
    if trimmed.starts_with('#') {
        return Rgba::parse(trimmed).expect("valid hex literal");
    }
    let inner = trimmed
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
        .expect("rgba(...)");
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    assert_eq!(parts.len(), 4);
    let r: u8 = parts[0].parse().expect("r");
    let g: u8 = parts[1].parse().expect("g");
    let b: u8 = parts[2].parse().expect("b");
    let a: f32 = parts[3].parse().expect("a");
    Rgba::new(r, g, b, (a * 255.0).round() as u8)
}

#[test]
fn grassfield_58_colour_values_all_mapped_or_excluded() {
    let fixture = include_str!("fixtures/grassfield-colours.txt");
    let theme = moinstech();

    let mut count = 0usize;
    let mut palette_count = 0usize;
    let mut palette_alpha_count = 0usize;
    let mut ansi_count = 0usize;
    let mut excluded_count = 0usize;

    for raw_line in fixture.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("# ") || line == "#" {
            continue;
        }
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        assert_eq!(parts.len(), 3, "malformed fixture line: {line}");
        let expected = parse_fixture_color(parts[0]);
        let category = parts[1];
        let target = parts[2];
        count += 1;

        match category {
            "palette" => {
                palette_count += 1;
                let resolved = theme
                    .palette
                    .lookup(target)
                    .unwrap_or_else(|| panic!("missing palette entry '{target}'"));
                assert_eq!(resolved, expected, "palette '{target}' mismatch");
            }
            "palette_alpha" => {
                palette_alpha_count += 1;
                let resolved = theme
                    .palette
                    .resolve_ref(target, &[])
                    .unwrap_or_else(|e| panic!("failed resolving '{target}': {e}"));
                assert_eq!(resolved, expected, "palette_alpha '{target}' mismatch");
            }
            "ansi" => {
                ansi_count += 1;
                let idx: usize = target
                    .strip_prefix("color")
                    .expect("colorN")
                    .parse()
                    .expect("usize");
                let resolved = theme.ansi.get(idx).expect("ansi index in 0..16");
                assert_eq!(resolved, expected, "ansi '{target}' mismatch");
            }
            "excluded" => {
                excluded_count += 1;
                assert!(!target.is_empty(), "exclusion must state a reason");
            }
            other => panic!("unknown category '{other}'"),
        }
    }

    assert_eq!(
        count, 58,
        "expected exactly 58 grassfield-trial colour values"
    );
    assert_eq!(palette_count, 9);
    assert_eq!(palette_alpha_count, 27);
    assert_eq!(ansi_count, 12);
    assert_eq!(excluded_count, 10);
}
