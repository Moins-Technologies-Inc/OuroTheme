//! Pure `toml_edit` format-v2 theme parser, resolver, contrast checker and
//! embedded MoinsTech preset.

use crate::color::Rgba;
use crate::error::{SourceLocation, ThemeError, ThemeWarning, WarningKind};
use crate::glass::{BaseMaterial, GlassParams, GlassSet, Radius, ShadowParams};
use crate::theme_parse::{
    parse_borders, parse_glass_set, parse_icons, parse_motion, parse_opacities, parse_radii,
    parse_shadows, parse_sizes, parse_spacing, parse_typography,
};
use crate::tokens::{
    Ansi, Borders, ColorToken, Colors, ContrastTarget, FontWeight, Icons, Meta, Motion,
    MotionTiming, Opacities, Padding, PageKind, Palette, Radii, ReducedMotion, Shadows, Sizes,
    Spacing, Theme, ThemeMode, ThemeSource, Typography,
};
use ouro_runtime::error::Trace;
use std::sync::OnceLock;
use toml_edit::{DocumentMut, Item, Table, Value};

/// Embedded MoinsTech 2026 format-v2 TOML source.
pub const MOINSTECH_TOML: &str = include_str!("../themes/moinstech.toml");

const SUPPORTED_FORMAT_VERSION: u32 = 2;

/// Contrast validation enforcement policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ContrastCheckMode {
    /// Do not evaluate contrast pairs.
    Off,
    /// Report contrast violations as warnings.
    #[default]
    Warn,
    /// Reject themes with non-glass contrast violations; glass pairs stay warn-only.
    Enforce,
}

/// Evaluation result for one declared contrast pair.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContrastReport {
    /// Foreground colour token.
    pub foreground: ColorToken,
    /// Background colour or glass role.
    pub background: ContrastTarget,
    /// Worst-case WCAG 2.x contrast ratio (min over black and white backdrops).
    pub worst_ratio: f32,
    /// Minimum required contrast ratio.
    pub required: f32,
    /// Whether this pair is permanently warn-only.
    pub warn_only: bool,
    /// `true` if `worst_ratio >= required`.
    pub passed: bool,
}

/// Output of loading and resolving a theme TOML document.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadOutcome {
    /// Resolved immutable theme.
    pub theme: Theme,
    /// Non-fatal diagnostics collected during resolution and contrast checks.
    pub warnings: Vec<ThemeWarning>,
    /// Detailed contrast evaluation results.
    pub contrast: Vec<ContrastReport>,
}

/// Returns the resolved embedded MoinsTech dark preset.
///
/// ```
/// use ouro_theme::{GlassRole, Rgba, moinstech};
///
/// let theme = moinstech();
/// assert_eq!(theme.meta.name, "moinstech");
/// assert_eq!(theme.glass.get(GlassRole::Bar).fallback, Rgba::new(23, 25, 24, 230));
/// ```
#[must_use]
pub fn moinstech() -> Theme {
    static CACHED: OnceLock<Theme> = OnceLock::new();
    CACHED
        .get_or_init(|| {
            match load_toml_str_inner(
                MOINSTECH_TOML,
                ThemeSource::Embedded,
                ContrastCheckMode::Off,
                None,
            ) {
                Ok(outcome) => outcome.theme,
                Err(err) => {
                    tracing::error!(error = %err, "embedded MoinsTech theme failed to parse");
                    fallback_moinstech_const()
                }
            }
        })
        .clone()
}

/// Parses and resolves a format-v2 theme TOML string.
///
/// ```
/// use ouro_theme::{ContrastCheckMode, MOINSTECH_TOML, ThemeSource, load_toml_str};
///
/// let outcome = load_toml_str(MOINSTECH_TOML, ThemeSource::Embedded, ContrastCheckMode::Warn)
///     .expect("embedded theme is valid");
/// assert_eq!(outcome.theme.meta.name, "moinstech");
/// ```
pub fn load_toml_str(
    toml_src: &str,
    source: ThemeSource,
    contrast_mode: ContrastCheckMode,
) -> Result<LoadOutcome, ThemeError> {
    let base = moinstech();
    load_toml_str_inner(toml_src, source, contrast_mode, Some(&base))
}

/// Parses `base_toml`, merges `override_toml` on top, and resolves the combined theme.
///
/// ```
/// use ouro_theme::{ContrastCheckMode, MOINSTECH_TOML, Rgba, ThemeSource, load_toml_with_override};
///
/// let outcome = load_toml_with_override(
///     MOINSTECH_TOML,
///     "[palette]\naccent = \"#00AAFF\"\n",
///     ThemeSource::Embedded,
///     ContrastCheckMode::Off,
/// ).expect("valid override");
/// assert_eq!(outcome.theme.palette.accent, Rgba::hex(0x00AAFF));
/// assert_eq!(outcome.theme.color.status, Rgba::hex(0x00AAFF));
/// ```
pub fn load_toml_with_override(
    base_toml: &str,
    override_toml: &str,
    source: ThemeSource,
    contrast_mode: ContrastCheckMode,
) -> Result<LoadOutcome, ThemeError> {
    let mut base_doc = parse_doc(base_toml)?;
    let override_doc = parse_doc(override_toml)?;
    merge_tables(base_doc.as_table_mut(), override_doc.as_table());
    let merged = base_doc.to_string();
    let fallback = moinstech();
    load_toml_str_inner(&merged, source, contrast_mode, Some(&fallback))
}

/// Renders a deterministic canonical TOML dump of a resolved [`Theme`].
#[must_use]
pub fn dump_resolved_toml(theme: &Theme) -> String {
    crate::theme_dump::dump_resolved_toml(theme)
}

fn parse_doc(src: &str) -> Result<DocumentMut, ThemeError> {
    src.parse::<DocumentMut>().map_err(|err| {
        let location = err.span().map(|s| offset_to_line_col(src, s.start));
        ThemeError::Parse {
            message: err.message().to_owned(),
            location,
            trace: Trace::capture(),
        }
    })
}

fn merge_tables(dst: &mut Table, src: &Table) {
    for (k, v) in src.iter() {
        match (dst.get_mut(k), v) {
            (Some(Item::Table(dst_tbl)), Item::Table(src_tbl)) => {
                merge_tables(dst_tbl, src_tbl);
            }
            _ => {
                dst.insert(k, v.clone());
            }
        }
    }
}

fn offset_to_line_col(src: &str, offset: usize) -> SourceLocation {
    let mut line = 1usize;
    let mut col = 1usize;
    for (i, ch) in src.char_indices() {
        if i >= offset {
            break;
        }
        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    SourceLocation { line, col }
}

fn load_toml_str_inner(
    toml_src: &str,
    source: ThemeSource,
    contrast_mode: ContrastCheckMode,
    fallback: Option<&Theme>,
) -> Result<LoadOutcome, ThemeError> {
    let doc = parse_doc(toml_src)?;
    let mut warnings = Vec::new();
    let fb = fallback.cloned().unwrap_or_else(fallback_moinstech_const);

    // 1. [theme] metadata
    let mut meta = fb.meta.clone();
    meta.source = source;
    if let Some(tbl) = doc.get("theme").and_then(Item::as_table) {
        if let Some(s) = tbl.get("name").and_then(Item::as_str) {
            meta.name = s.to_owned();
        }
        if let Some(s) = tbl.get("display_name").and_then(Item::as_str) {
            meta.display_name = s.to_owned();
        }
        if let Some(v) = tbl.get("version").and_then(Item::as_integer)
            && let Ok(ver) = u32::try_from(v)
        {
            meta.version = ver;
            if ver > SUPPORTED_FORMAT_VERSION {
                warnings.push(ThemeWarning {
                    kind: WarningKind::NewerFormatVersion,
                    token: String::from("theme.version"),
                    message: format!(
                        "theme format version {ver} is newer than supported version {SUPPORTED_FORMAT_VERSION}"
                    ),
                    location: None,
                    warn_only: true,
                });
            }
        }
        if let Some(modes) = tbl.get("modes").and_then(Item::as_array)
            && let Some(first) = modes.get(0).and_then(Value::as_str)
        {
            meta.mode = match first {
                "light" => ThemeMode::Light,
                _ => ThemeMode::Dark,
            };
        }
    }

    // 2. [palette] (literals only; custom entries kept sorted)
    let mut palette = fb.palette;
    let mut custom_palette: Vec<(Box<str>, Rgba)> = Vec::new();
    if let Some(tbl) = doc.get("palette").and_then(Item::as_table) {
        for (k, item) in tbl.iter() {
            let s = item.as_str().ok_or_else(|| ThemeError::InvalidValue {
                token: format!("palette.{k}"),
                message: "palette entry must be a hex colour string".to_owned(),
                location: None,
                trace: Trace::capture(),
            })?;
            let color = Rgba::parse(s).map_err(|source| ThemeError::InvalidColor {
                token: format!("palette.{k}"),
                location: None,
                source,
            })?;
            if !palette.set_builtin(k, color) {
                custom_palette.push((k.into(), color));
            }
        }
        custom_palette.sort_by(|a, b| a.0.cmp(&b.0));
    }

    // 3. [ansi] (literals or palette refs)
    let mut ansi = fb.ansi;
    if let Some(tbl) = doc.get("ansi").and_then(Item::as_table) {
        for (k, item) in tbl.iter() {
            let Some(idx) = k
                .strip_prefix("color")
                .and_then(|n| n.parse::<usize>().ok())
            else {
                warnings.push(ThemeWarning {
                    kind: WarningKind::UnknownToken,
                    token: format!("ansi.{k}"),
                    message: format!("unknown ansi key '{k}'"),
                    location: None,
                    warn_only: true,
                });
                continue;
            };
            if idx >= 16 {
                warnings.push(ThemeWarning {
                    kind: WarningKind::UnknownToken,
                    token: format!("ansi.{k}"),
                    message: format!("ansi index {idx} out of range 0..16"),
                    location: None,
                    warn_only: true,
                });
                continue;
            }
            let s = item.as_str().ok_or_else(|| ThemeError::InvalidValue {
                token: format!("ansi.{k}"),
                message: "ansi entry must be a colour string".to_owned(),
                location: None,
                trace: Trace::capture(),
            })?;
            let color = palette
                .resolve_literal_or_ref(s, &custom_palette)
                .map_err(|source| ThemeError::InvalidColor {
                    token: format!("ansi.{k}"),
                    location: None,
                    source,
                })?;
            if let Some(slot) = ansi.colors.get_mut(idx) {
                *slot = color;
            }
        }
    }

    // 4. [color] (semantic palette refs only; missing keys inherit from MoinsTech defaults)
    let mut color = fb.color;
    let color_tbl = doc.get("color").and_then(Item::as_table);
    for (idx, &tok) in ColorToken::ALL.iter().enumerate() {
        let key = tok.key_name();
        let spec_opt = color_tbl.and_then(|t| t.get(key)).and_then(Item::as_str);
        if let Some(spec) = spec_opt {
            match palette.resolve_ref(spec, &custom_palette) {
                Ok(resolved) => tok.set(&mut color, resolved),
                Err(err) => {
                    warnings.push(ThemeWarning {
                        kind: WarningKind::UnknownPaletteRef,
                        token: tok.name().to_owned(),
                        message: err.to_string(),
                        location: None,
                        warn_only: false,
                    });
                }
            }
        } else if let Some(meta_entry) = Colors::META.get(idx)
            && let Ok(resolved) = palette.resolve_ref(meta_entry.default_ref, &custom_palette)
        {
            tok.set(&mut color, resolved);
        }
    }
    if let Some(tbl) = color_tbl {
        for (k, _) in tbl.iter() {
            if ColorToken::from_name(k).is_none() {
                warnings.push(ThemeWarning {
                    kind: WarningKind::UnknownToken,
                    token: format!("color.{k}"),
                    message: format!("unknown colour token '{k}'"),
                    location: None,
                    warn_only: true,
                });
            }
        }
    }

    // 5. Scales & glass
    let radius = parse_radii(doc.get("radius").and_then(Item::as_table), fb.radius)?;
    let space = parse_spacing(doc.get("space").and_then(Item::as_table), fb.space)?;
    let size = parse_sizes(doc.get("size").and_then(Item::as_table), fb.size)?;
    let typography = parse_typography(doc.get("type").and_then(Item::as_table), &fb.typography)?;
    let border = parse_borders(doc.get("border").and_then(Item::as_table), fb.border)?;
    let opacity = parse_opacities(doc.get("opacity").and_then(Item::as_table), fb.opacity)?;
    let shadow = parse_shadows(doc.get("shadow").and_then(Item::as_table), fb.shadow)?;
    let motion = parse_motion(doc.get("motion").and_then(Item::as_table), fb.motion)?;
    let icon = parse_icons(doc.get("icon").and_then(Item::as_table), &fb.icon)?;
    let glass = parse_glass_set(
        doc.get("glass").and_then(Item::as_table),
        fb.glass,
        &palette,
        &custom_palette,
        &mut warnings,
    )?;

    let theme = Theme {
        meta,
        palette,
        ansi,
        color,
        radius,
        space,
        size,
        typography,
        border,
        opacity,
        shadow,
        motion,
        glass,
        icon,
    };

    let contrast = evaluate_contrast(&theme, contrast_mode, &mut warnings)?;

    Ok(LoadOutcome {
        theme,
        warnings,
        contrast,
    })
}

fn evaluate_contrast(
    theme: &Theme,
    mode: ContrastCheckMode,
    warnings: &mut Vec<ThemeWarning>,
) -> Result<Vec<ContrastReport>, ThemeError> {
    if mode == ContrastCheckMode::Off {
        return Ok(Vec::new());
    }
    let black = Rgba::hex(0x000000);
    let white = Rgba::hex(0xFFFFFF);
    let mut reports = Vec::with_capacity(Colors::CONTRAST_RULES.len());

    for rule in Colors::CONTRAST_RULES {
        let fg = rule.foreground.get(&theme.color);
        let (bg_name, bg_color) = match rule.background {
            ContrastTarget::Color(tok) => (tok.name().to_owned(), tok.get(&theme.color)),
            ContrastTarget::Glass(role) => {
                let gp = theme.glass.get(role);
                let tint = gp.tint.unwrap_or(gp.fallback);
                (format!("glass({})", role.name()), tint)
            }
        };

        let over_black = bg_color.over(black);
        let over_white = bg_color.over(white);
        let r_black = fg.over(over_black).contrast(over_black);
        let r_white = fg.over(over_white).contrast(over_white);
        let worst_ratio = r_black.min(r_white);
        let passed = worst_ratio >= rule.min_ratio;

        reports.push(ContrastReport {
            foreground: rule.foreground,
            background: rule.background,
            worst_ratio,
            required: rule.min_ratio,
            warn_only: rule.warn_only,
            passed,
        });

        if !passed {
            if mode == ContrastCheckMode::Enforce && !rule.warn_only {
                return Err(ThemeError::ContrastViolation {
                    foreground: rule.foreground.name().to_owned(),
                    background: bg_name,
                    ratio: worst_ratio,
                    required: rule.min_ratio,
                    trace: Trace::capture(),
                });
            }
            warnings.push(ThemeWarning {
                kind: WarningKind::ContrastBelowThreshold,
                token: rule.foreground.name().to_owned(),
                message: format!(
                    "{} on {} {:.2}:1 (< {:.2}:1){}",
                    rule.foreground.name(),
                    bg_name,
                    worst_ratio,
                    rule.min_ratio,
                    if rule.warn_only { " (warn-only)" } else { "" }
                ),
                location: None,
                warn_only: rule.warn_only,
            });
        }
    }

    Ok(reports)
}

fn fallback_moinstech_const() -> Theme {
    let gp: GlassParams = BaseMaterial::Regular.default_params();
    Theme {
        meta: Meta {
            name: "moinstech".to_owned(),
            display_name: "MoinsTech 2026".to_owned(),
            version: SUPPORTED_FORMAT_VERSION,
            mode: ThemeMode::Dark,
            source: ThemeSource::Embedded,
        },
        palette: Palette::MOINSTECH,
        ansi: Ansi {
            colors: [Rgba::TRANSPARENT; 16],
        },
        color: Colors::zeroed(),
        radius: Radii {
            panel: Radius::Px(19.0),
            control: Radius::Px(12.0),
            pill: Radius::Capsule,
            tile: Radius::Px(16.0),
            card: Radius::Px(16.0),
            row: Radius::Px(12.0),
            entry: Radius::Px(10.0),
        },
        space: Spacing {
            panel_padding: 14.0,
            control_padding: Padding { v: 4.0, h: 8.0 },
            chip_padding: Padding { v: 2.0, h: 10.0 },
            tile_padding: Padding { v: 8.0, h: 10.0 },
            tile_expand_padding: Padding { v: 4.0, h: 10.0 },
            card_padding: Padding { v: 10.0, h: 12.0 },
            media_button_padding: Padding { v: 4.0, h: 12.0 },
            row_padding: Padding { v: 6.0, h: 8.0 },
        },
        size: Sizes {
            tile_min_height: 56.0,
            tile_icon: 32.0,
            slider_track: 8.0,
            slider_knob: 16.0,
            icon_button: 28.0,
            separator: 1.0,
            switch_knob: 18.0,
            scrollbar: 4.0,
        },
        typography: Typography {
            family: "FiraCode Nerd Font".to_owned(),
            fallback: vec!["monospace".to_owned()],
            size_body: 13.0,
            size_title: 15.0,
            weight_title: FontWeight::Bold,
            size_caption: 12.0,
            size_small: 11.0,
            weight_strong: FontWeight::Bold,
            size_icon: 18.0,
            size_icon_button: 16.0,
        },
        border: Borders {
            panel: 1.0,
            hover_ring: 1.0,
            focus: 2.0,
            slider_knob: 2.0,
            entry: 1.0,
        },
        opacity: Opacities { unavailable: 0.5 },
        shadow: Shadows {
            panel: ShadowParams::NONE,
        },
        motion: Motion {
            state_change_ms: 0,
            page_ms: 160,
            page_kind: PageKind::Slide,
            open: MotionTiming::Spring {
                duration: 0.45,
                bounce: 0.0,
            },
            close: MotionTiming::Spring {
                duration: 0.30,
                bounce: 0.0,
            },
            reduced: ReducedMotion {
                page_kind: PageKind::None,
                open: MotionTiming::Ms(0),
                close: MotionTiming::Ms(0),
            },
        },
        glass: GlassSet {
            bar: gp,
            pill: gp,
            panel: gp,
            tile: gp,
            popup: gp,
            tooltip: gp,
            osd: gp,
            knob: gp,
        },
        icon: Icons {
            theme: "moinstech".to_owned(),
            size: 18.0,
        },
    }
}
