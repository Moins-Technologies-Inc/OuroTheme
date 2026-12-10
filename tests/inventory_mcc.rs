#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Acceptance 1: MoinsTech reproduces all 108 declarations across 50 rules of
//! `tests/fixtures/mcc-style.css` (OuroControlCenter `ea8cb3c`).

use ouro_theme::{FontWeight, Radius, Rgba, Theme, moinstech};

struct CssDecl {
    selector: String,
    property: String,
    value: String,
}

/// ~50-line CSS declaration scanner (CORE-004 acceptance 1: no external CSS crate).
fn scan_css_declarations(css: &str) -> (usize, Vec<CssDecl>) {
    let mut clean = String::with_capacity(css.len());
    let bytes = css.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes.get(i) == Some(&b'/') && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < bytes.len()
                && !(bytes.get(i) == Some(&b'*') && bytes.get(i + 1) == Some(&b'/'))
            {
                i += 1;
            }
            i += 2;
        } else {
            if let Some(ch) = css.get(i..).and_then(|s| s.chars().next()) {
                clean.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    let mut rules = 0usize;
    let mut decls = Vec::new();
    let mut rest = clean.as_str();
    while let Some(open) = rest.find('{') {
        let selector = rest
            .get(..open)
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let after_open = rest.get(open + 1..).unwrap_or("");
        let Some(close) = after_open.find('}') else {
            break;
        };
        let body = after_open.get(..close).unwrap_or("");
        rules += 1;
        for part in body.split(';') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some((prop, val)) = trimmed.split_once(':') {
                decls.push(CssDecl {
                    selector: selector.clone(),
                    property: prop.trim().to_owned(),
                    value: val.trim().to_owned(),
                });
            }
        }
        rest = after_open.get(close + 1..).unwrap_or("");
    }
    (rules, decls)
}

fn parse_css_color(s: &str) -> Option<Rgba> {
    let s = s.trim();
    if s.starts_with('#') {
        return Rgba::parse(s).ok();
    }
    if let Some(inner) = s.strip_prefix("rgba(").and_then(|x| x.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let r: u8 = parts.first()?.parse().ok()?;
            let g: u8 = parts.get(1)?.parse().ok()?;
            let b: u8 = parts.get(2)?.parse().ok()?;
            let a: f32 = parts.get(3)?.parse().ok()?;
            return Some(Rgba::new(r, g, b, (a * 255.0).round() as u8));
        }
    }
    None
}

fn resolve_color_token(theme: &Theme, token: &str) -> Option<Rgba> {
    ouro_theme::ColorToken::from_name(token).map(|t| t.get(&theme.color))
}

fn resolve_px_token(theme: &Theme, token: &str) -> Option<f32> {
    match token {
        "type.size_body" => Some(theme.typography.size_body),
        "type.size_title" => Some(theme.typography.size_title),
        "type.size_caption" => Some(theme.typography.size_caption),
        "type.size_small" => Some(theme.typography.size_small),
        "type.size_icon" => Some(theme.typography.size_icon),
        "type.size_icon_button" => Some(theme.typography.size_icon_button),
        "space.panel_padding" => Some(theme.space.panel_padding),
        "size.tile_min_height" => Some(theme.size.tile_min_height),
        "size.tile_icon" => Some(theme.size.tile_icon),
        "size.slider_track" => Some(theme.size.slider_track),
        "size.slider_knob" => Some(theme.size.slider_knob),
        "size.icon_button" => Some(theme.size.icon_button),
        "size.separator" => Some(theme.size.separator),
        "size.switch_knob" => Some(theme.size.switch_knob),
        "size.scrollbar" => Some(theme.size.scrollbar),
        "border.panel" => Some(theme.border.panel),
        "border.hover_ring" => Some(theme.border.hover_ring),
        "border.focus" => Some(theme.border.focus),
        "border.slider_knob" => Some(theme.border.slider_knob),
        "border.entry" => Some(theme.border.entry),
        _ => None,
    }
}

fn resolve_radius_token(theme: &Theme, token: &str) -> Option<Radius> {
    match token {
        "radius.panel" => Some(theme.radius.panel),
        "radius.control" => Some(theme.radius.control),
        "radius.pill" => Some(theme.radius.pill),
        "radius.tile" => Some(theme.radius.tile),
        "radius.card" => Some(theme.radius.card),
        "radius.row" => Some(theme.radius.row),
        "radius.entry" => Some(theme.radius.entry),
        _ => None,
    }
}

fn resolve_padding_token(theme: &Theme, token: &str) -> Option<(f32, f32)> {
    match token {
        "space.control_padding" => {
            Some((theme.space.control_padding.v, theme.space.control_padding.h))
        }
        "space.chip_padding" => Some((theme.space.chip_padding.v, theme.space.chip_padding.h)),
        "space.tile_padding" => Some((theme.space.tile_padding.v, theme.space.tile_padding.h)),
        "space.tile_expand_padding" => Some((
            theme.space.tile_expand_padding.v,
            theme.space.tile_expand_padding.h,
        )),
        "space.card_padding" => Some((theme.space.card_padding.v, theme.space.card_padding.h)),
        "space.media_button_padding" => Some((
            theme.space.media_button_padding.v,
            theme.space.media_button_padding.h,
        )),
        "space.row_padding" => Some((theme.space.row_padding.v, theme.space.row_padding.h)),
        _ => None,
    }
}

#[test]
fn moinstech_reproduces_all_108_mcc_style_declarations() {
    let css = include_str!("fixtures/mcc-style.css");
    let map_src = include_str!("fixtures/mcc-style-map.toml");
    let (rules, decls) = scan_css_declarations(css);
    assert_eq!(rules, 50, "expected 50 rules in mcc-style.css");
    assert_eq!(
        decls.len(),
        108,
        "expected 108 declarations in mcc-style.css"
    );

    let doc: toml_edit::DocumentMut = map_src.parse().expect("valid mcc-style-map.toml");
    let entries = doc
        .get("decl")
        .and_then(|v| v.as_array_of_tables())
        .expect("[[decl]] array of tables");
    assert_eq!(
        entries.len(),
        decls.len(),
        "every CSS declaration must have a 1:1 mapping row (no unmapped or orphaned rows)"
    );

    let theme = moinstech();
    for (idx, (decl, row)) in decls.iter().zip(entries.iter()).enumerate() {
        let row_sel = row.get("selector").and_then(|v| v.as_str()).unwrap_or("");
        let row_prop = row.get("property").and_then(|v| v.as_str()).unwrap_or("");
        assert_eq!(
            (row_sel, row_prop),
            (decl.selector.as_str(), decl.property.as_str()),
            "row {idx} selector/property mismatch"
        );

        if row.get("structural").is_some() {
            continue;
        }

        if let Some(tokens) = row.get("tokens").and_then(|v| v.as_array()) {
            let t0 = tokens
                .get(0)
                .and_then(|v| v.as_str())
                .expect("border token");
            let t1 = tokens
                .get(1)
                .and_then(|v| v.as_str())
                .expect("colour token");
            let width = resolve_px_token(&theme, t0).expect("resolved width token");
            let color = resolve_color_token(&theme, t1).expect("resolved color token");

            // CSS form: "1px solid <color>" or "inset 0 0 0 1px <color>"
            let (css_px, css_color) = if let Some(rest) = decl.value.strip_prefix("inset 0 0 0 ") {
                let (px_s, col_s) = rest.split_once(' ').expect("inset px + color");
                (
                    px_s.strip_suffix("px")
                        .expect("px")
                        .parse::<f32>()
                        .expect("f32"),
                    col_s,
                )
            } else {
                let (px_s, rest) = decl.value.split_once(" solid ").expect("border px + color");
                (
                    px_s.strip_suffix("px")
                        .expect("px")
                        .parse::<f32>()
                        .expect("f32"),
                    rest,
                )
            };
            assert_eq!(width, css_px, "row {idx} width mismatch");
            assert_eq!(
                Some(color),
                parse_css_color(css_color),
                "row {idx} compound colour mismatch"
            );
            continue;
        }

        let token = row
            .get("token")
            .and_then(|v| v.as_str())
            .expect("row must specify token, tokens, or structural");

        if row
            .get("combined_with_background")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            // `.list-sep` opacity: 0.15 is folded into `color.separator` alpha.
            let op: f32 = decl.value.parse().expect("opacity f32");
            let sep = resolve_color_token(&theme, token).expect("separator token");
            assert_eq!(
                sep.a,
                (op * 255.0).round() as u8,
                "row {idx} separator opacity"
            );
            continue;
        }

        if let Some(e38_alpha) = row.get("e38_alpha_override").and_then(|v| v.as_float()) {
            let css_col = parse_css_color(&decl.value).expect("css panel colour");
            let tok_col = resolve_color_token(&theme, token).expect("panel token");
            assert_eq!(
                (tok_col.r, tok_col.g, tok_col.b),
                (css_col.r, css_col.g, css_col.b)
            );
            assert_eq!(tok_col.a, (e38_alpha as f32 * 255.0).round() as u8);
            continue;
        }

        if let Some(combined_op) = row.get("combined_opacity").and_then(|v| v.as_float()) {
            let css_col = parse_css_color(&decl.value)
                .expect("css colour")
                .with_alpha(combined_op as f32);
            let tok_col = resolve_color_token(&theme, token).expect("colour token");
            assert_eq!(tok_col, css_col, "row {idx} combined opacity colour");
            continue;
        }

        if token == "type.family_with_fallback" {
            let expected = format!(
                "\"{}\", {}",
                theme.typography.family,
                theme.typography.fallback.join(", ")
            );
            assert_eq!(expected, decl.value, "row {idx} font-family");
        } else if token == "type.weight_title" {
            assert_eq!(theme.typography.weight_title, FontWeight::Bold);
            assert_eq!(decl.value, "bold");
        } else if token == "type.weight_strong" {
            assert_eq!(theme.typography.weight_strong, FontWeight::Bold);
            assert_eq!(decl.value, "bold");
        } else if token == "motion.state_change_ms" {
            assert_eq!(theme.motion.state_change_ms, 0);
            assert_eq!(decl.value, "none");
        } else if token == "opacity.unavailable" {
            let css_op: f32 = decl.value.parse().expect("opacity f32");
            assert_eq!(theme.opacity.unavailable, css_op);
        } else if let Some(tok_col) = resolve_color_token(&theme, token) {
            let css_col = parse_css_color(&decl.value).expect("css colour");
            assert_eq!(tok_col, css_col, "row {idx} colour mismatch for {token}");
        } else if let Some(tok_rad) = resolve_radius_token(&theme, token) {
            let expected = if decl.value == "999px" {
                Radius::Capsule
            } else {
                Radius::Px(
                    decl.value
                        .strip_suffix("px")
                        .expect("px")
                        .parse::<f32>()
                        .expect("f32"),
                )
            };
            assert_eq!(tok_rad, expected, "row {idx} radius mismatch for {token}");
        } else if let Some((v, h)) = resolve_padding_token(&theme, token) {
            let parts: Vec<f32> = decl
                .value
                .split_whitespace()
                .map(|p| {
                    p.strip_suffix("px")
                        .expect("px")
                        .parse::<f32>()
                        .expect("f32")
                })
                .collect();
            assert_eq!(parts, vec![v, h], "row {idx} padding mismatch for {token}");
        } else if let Some(tok_px) = resolve_px_token(&theme, token) {
            let css_px: f32 = decl
                .value
                .strip_suffix("px")
                .expect("px")
                .parse()
                .expect("f32");
            assert_eq!(tok_px, css_px, "row {idx} px mismatch for {token}");
        } else {
            panic!("unhandled token '{token}' at row {idx}");
        }
    }
}
