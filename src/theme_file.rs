//! Pure `toml_edit` theme parser, migrator, variant/override/scale resolver,
//! contrast checker and embedded MoinsTech preset.

use crate::appearance::{ColorScheme, Contrast, SystemAppearance};
use crate::color::Rgba;
use crate::config::{ThemeModeConfig, ThemeOverrides};
use crate::contrast::evaluate_contrast;
use crate::error::{SourceLocation, ThemeError, ThemeWarning, WarningKind};
use crate::fallback::{apply_scales, fallback_moinstech_const};
use crate::migrate::{SUPPORTED_FORMAT_VERSION, locate_key_in_doc, migrate_theme_table};
use crate::roles::GlassRole;
use crate::theme_parse::{
    parse_borders, parse_glass_set, parse_icons, parse_motion, parse_opacities, parse_radii,
    parse_shadows, parse_sizes, parse_spacing, parse_typography,
};
use crate::tokens::{ColorToken, Colors, Theme, ThemeMode, ThemeSource};
use ouro_runtime::error::Trace;
use std::path::Path;
use std::sync::OnceLock;
use toml_edit::{Document, DocumentMut, Item, Table};

pub use crate::contrast::{ContrastCheckMode, ContrastReport};

/// Embedded MoinsTech 2026 format-v2 TOML source.
pub const MOINSTECH_TOML: &str = include_str!("../themes/moinstech.toml");

/// Resolution options controlling mode/variant selection, overrides, scales and contrast checks.
///
/// ```
/// use ouro_theme::{ContrastCheckMode, ResolveOptions, ThemeModeConfig};
///
/// let opts = ResolveOptions::default();
/// assert_eq!(opts.mode, ThemeModeConfig::Dark);
/// assert_eq!(opts.font_scale, 1.0);
/// assert_eq!(opts.spacing_scale, 1.0);
/// assert_eq!(opts.contrast_check, ContrastCheckMode::Warn);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct ResolveOptions {
    /// Requested mode policy (`dark`, `light`, or `auto`).
    pub mode: ThemeModeConfig,
    /// Current system appearance (portal `color-scheme` and `contrast`).
    pub system: SystemAppearance,
    /// Whether portal `Contrast::High` selects `variants.high_contrast` when present.
    pub follow_high_contrast: bool,
    /// Global typography size multiplier (`0.5..=3.0`).
    pub font_scale: f32,
    /// Global spacing and padding multiplier (`0.5..=2.0`).
    pub spacing_scale: f32,
    /// Contrast check enforcement policy.
    pub contrast_check: ContrastCheckMode,
    /// Optional partial token overrides layered on top of the theme.
    pub overrides: Option<ThemeOverrides>,
}

impl Default for ResolveOptions {
    fn default() -> Self {
        Self {
            mode: ThemeModeConfig::Dark,
            system: SystemAppearance::default(),
            follow_high_contrast: false,
            font_scale: 1.0,
            spacing_scale: 1.0,
            contrast_check: ContrastCheckMode::Warn,
            overrides: None,
        }
    }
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
            let opts = ResolveOptions {
                contrast_check: ContrastCheckMode::Off,
                ..ResolveOptions::default()
            };
            match load_toml_str_inner(MOINSTECH_TOML, ThemeSource::Embedded, &opts, None, None) {
                Ok(outcome) => outcome.theme,
                Err(err) => {
                    tracing::error!(error = %err, "embedded MoinsTech theme failed to parse");
                    fallback_moinstech_const()
                }
            }
        })
        .clone()
}

/// Parses and resolves a theme TOML string using default [`ResolveOptions`].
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
    let opts = ResolveOptions {
        contrast_check: contrast_mode,
        ..ResolveOptions::default()
    };
    load_toml_with_options(toml_src, source, &opts)
}

/// Parses, migrates (in memory), applies variants/overrides/scales and resolves a theme TOML string.
///
/// ```
/// use ouro_theme::{MOINSTECH_TOML, ResolveOptions, ThemeSource, load_toml_with_options};
///
/// let opts = ResolveOptions { font_scale: 1.25, ..ResolveOptions::default() };
/// let outcome = load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &opts)
///     .expect("valid theme");
/// assert_eq!(outcome.theme.meta.name, "moinstech");
/// ```
pub fn load_toml_with_options(
    toml_src: &str,
    source: ThemeSource,
    opts: &ResolveOptions,
) -> Result<LoadOutcome, ThemeError> {
    let base = moinstech();
    load_toml_str_inner(toml_src, source, opts, Some(&base), None)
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
    let opts = ResolveOptions {
        contrast_check: contrast_mode,
        ..ResolveOptions::default()
    };
    load_toml_str_inner(&merged, source, &opts, Some(&fallback), None)
}

/// Renders a deterministic canonical TOML dump of a resolved [`Theme`].
#[must_use]
pub fn dump_resolved_toml(theme: &Theme) -> String {
    crate::theme_dump::dump_resolved_toml(theme)
}

/// Internal entry point accepting a spanned `ouro_config::toml::parse_file` document.
pub(crate) fn load_spanned_document(
    spanned_doc: &Document<String>,
    file_path: &Path,
    opts: &ResolveOptions,
) -> Result<LoadOutcome, ThemeError> {
    let fallback = moinstech();
    let source = ThemeSource::File(file_path.display().to_string());
    load_toml_str_inner(
        spanned_doc.raw(),
        source,
        opts,
        Some(&fallback),
        Some((spanned_doc, file_path)),
    )
}

fn parse_doc(src: &str) -> Result<DocumentMut, ThemeError> {
    src.parse::<DocumentMut>().map_err(|err| {
        let location = err.span().map(|s| {
            let (line, col) = ouro_config::toml::line_col(src, s.start);
            SourceLocation {
                line: line as usize,
                col: col as usize,
            }
        });
        ThemeError::Parse {
            message: err.message().to_owned(),
            location,
            trace: Trace::capture(),
        }
    })
}

pub(crate) fn merge_tables(dst: &mut Table, src: &Table) {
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

fn attach_location(err: ThemeError, spanned: Option<(&Document<String>, &Path)>) -> ThemeError {
    if err.location().is_some() {
        return err;
    }
    let Some((doc, _)) = spanned else {
        return err;
    };
    let Some(tok) = err.token() else {
        return err;
    };
    let segs: Vec<&str> = tok.split('.').collect();
    let loc = locate_key_in_doc(doc, &segs);
    match err {
        ThemeError::InvalidColor { token, source, .. } => ThemeError::InvalidColor {
            token,
            location: loc,
            source,
        },
        ThemeError::InvalidValue {
            token,
            message,
            trace,
            ..
        } => ThemeError::InvalidValue {
            token,
            message,
            location: loc,
            trace,
        },
        other => other,
    }
}

fn resolve_mode(
    doc: &Table,
    opts: &ResolveOptions,
) -> (ThemeMode, &'static str, Option<&'static str>) {
    let (requested, mode_source) = match opts.mode {
        ThemeModeConfig::Dark => (ThemeMode::Dark, "config"),
        ThemeModeConfig::Light => (ThemeMode::Light, "config"),
        ThemeModeConfig::Auto => {
            let m = match opts.system.color_scheme {
                ColorScheme::Light => ThemeMode::Light,
                ColorScheme::NoPreference | ColorScheme::Dark => ThemeMode::Dark,
            };
            (m, "system")
        }
    };

    let mut available: Vec<ThemeMode> = Vec::new();
    if let Some(modes) = doc
        .get("theme")
        .and_then(Item::as_table)
        .and_then(|t| t.get("modes"))
        .and_then(Item::as_array)
    {
        for v in modes.iter() {
            if let Some(s) = v.as_str() {
                let m = match s {
                    "light" => ThemeMode::Light,
                    _ => ThemeMode::Dark,
                };
                if !available.contains(&m) {
                    available.push(m);
                }
            }
        }
    }
    let variants_tbl = doc.get("variants").and_then(Item::as_table);
    let has_light_var = variants_tbl.and_then(|t| t.get("light")).is_some();
    let has_dark_var = variants_tbl.and_then(|t| t.get("dark")).is_some();
    if has_light_var && !available.contains(&ThemeMode::Light) {
        available.push(ThemeMode::Light);
    }
    if has_dark_var && !available.contains(&ThemeMode::Dark) {
        available.push(ThemeMode::Dark);
    }
    if available.is_empty() {
        available.push(ThemeMode::Dark);
    }

    let resolved = if available.contains(&requested) {
        requested
    } else {
        let first = available.first().copied().unwrap_or(ThemeMode::Dark);
        tracing::info!(
            requested = ?requested,
            selected = ?first,
            "requested mode variant missing; falling back to first available mode"
        );
        first
    };

    let variant_key = match resolved {
        ThemeMode::Light if has_light_var => Some("light"),
        ThemeMode::Dark if has_dark_var => Some("dark"),
        _ => None,
    };

    (resolved, mode_source, variant_key)
}

fn load_toml_str_inner(
    toml_src: &str,
    source: ThemeSource,
    opts: &ResolveOptions,
    fallback: Option<&Theme>,
    spanned: Option<(&Document<String>, &Path)>,
) -> Result<LoadOutcome, ThemeError> {
    let load_span = tracing::debug_span!("theme.load").entered();
    let mut doc = parse_doc(toml_src)?;
    let mut warnings = Vec::new();
    let fb = fallback.cloned().unwrap_or_else(fallback_moinstech_const);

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
        }
    }

    migrate_theme_table(
        doc.as_table_mut(),
        meta.version,
        &meta.name,
        spanned.map(|(d, p)| (d, Some(p))),
        &mut warnings,
    )?;
    if meta.version < SUPPORTED_FORMAT_VERSION {
        meta.version = SUPPORTED_FORMAT_VERSION;
    }
    drop(load_span);

    let resolve_span = tracing::debug_span!("theme.resolve", theme = %meta.name).entered();

    let (resolved_mode, mode_source, variant_key) = resolve_mode(doc.as_table(), opts);
    meta.mode = resolved_mode;
    tracing::debug!(
        variant = ?variant_key,
        mode = ?resolved_mode,
        mode_source,
        color_scheme = ?opts.system.color_scheme,
        contrast = ?opts.system.contrast,
        "selected theme variant"
    );

    if let Some(vkey) = variant_key
        && let Some(var_tbl) = doc
            .get("variants")
            .and_then(Item::as_table)
            .and_then(|v| v.get(vkey))
            .and_then(Item::as_table)
            .cloned()
    {
        merge_tables(doc.as_table_mut(), &var_tbl);
    }

    if opts.follow_high_contrast
        && opts.system.contrast == Contrast::High
        && let Some(hc_tbl) = doc
            .get("variants")
            .and_then(Item::as_table)
            .and_then(|v| v.get("high_contrast"))
            .and_then(Item::as_table)
            .cloned()
    {
        tracing::debug!(theme = %meta.name, "applying high_contrast variant");
        merge_tables(doc.as_table_mut(), &hc_tbl);
    }

    if let Some(ovr) = &opts.overrides
        && !ovr.is_empty()
    {
        let ovr_tbl = ovr.to_toml_table();
        merge_tables(doc.as_table_mut(), &ovr_tbl);
    }

    let mut palette = fb.palette;
    let mut custom_palette: Vec<(Box<str>, Rgba)> = Vec::new();
    if let Some(tbl) = doc.get("palette").and_then(Item::as_table) {
        for (k, item) in tbl.iter() {
            let tok = format!("palette.{k}");
            let s = item.as_str().ok_or_else(|| {
                attach_location(
                    ThemeError::InvalidValue {
                        token: tok.clone(),
                        message: "palette entry must be a hex colour string".to_owned(),
                        location: None,
                        trace: Trace::capture(),
                    },
                    spanned,
                )
            })?;
            let color = Rgba::parse(s).map_err(|source| {
                attach_location(
                    ThemeError::InvalidColor {
                        token: tok,
                        location: None,
                        source,
                    },
                    spanned,
                )
            })?;
            if !palette.set_builtin(k, color) {
                custom_palette.push((k.into(), color));
            }
        }
        custom_palette.sort_by(|a, b| a.0.cmp(&b.0));
    }

    let mut ansi = fb.ansi;
    if let Some(tbl) = doc.get("ansi").and_then(Item::as_table) {
        for (k, item) in tbl.iter() {
            let Some(idx) = k
                .strip_prefix("color")
                .and_then(|n| n.parse::<usize>().ok())
            else {
                let token = format!("ansi.{k}");
                tracing::warn!(
                    token = %token,
                    kind = ?WarningKind::UnknownToken,
                    "unknown ansi key"
                );
                warnings.push(ThemeWarning {
                    kind: WarningKind::UnknownToken,
                    token,
                    message: format!("unknown ansi key '{k}'"),
                    location: None,
                    warn_only: true,
                });
                continue;
            };
            if idx >= 16 {
                let token = format!("ansi.{k}");
                tracing::warn!(
                    token = %token,
                    kind = ?WarningKind::UnknownToken,
                    index = idx,
                    "ansi index out of range"
                );
                warnings.push(ThemeWarning {
                    kind: WarningKind::UnknownToken,
                    token,
                    message: format!("ansi index {idx} out of range 0..16"),
                    location: None,
                    warn_only: true,
                });
                continue;
            }
            let tok = format!("ansi.{k}");
            let s = item.as_str().ok_or_else(|| {
                attach_location(
                    ThemeError::InvalidValue {
                        token: tok.clone(),
                        message: "ansi entry must be a colour string".to_owned(),
                        location: None,
                        trace: Trace::capture(),
                    },
                    spanned,
                )
            })?;
            let color = palette
                .resolve_literal_or_ref(s, &custom_palette)
                .map_err(|source| {
                    attach_location(
                        ThemeError::InvalidColor {
                            token: tok,
                            location: None,
                            source,
                        },
                        spanned,
                    )
                })?;
            if let Some(slot) = ansi.colors.get_mut(idx) {
                *slot = color;
            }
        }
    }

    let mut color = fb.color;
    let color_tbl = doc.get("color").and_then(Item::as_table);
    for (idx, &tok) in ColorToken::ALL.iter().enumerate() {
        let key = tok.key_name();
        let spec_opt = color_tbl.and_then(|t| t.get(key)).and_then(Item::as_str);
        if let Some(spec) = spec_opt {
            match palette.resolve_ref(spec, &custom_palette) {
                Ok(resolved) => tok.set(&mut color, resolved),
                Err(err) => {
                    let loc = spanned.and_then(|(d, _)| locate_key_in_doc(d, &["color", key]));
                    tracing::warn!(
                        token = tok.name(),
                        kind = ?WarningKind::UnknownPaletteRef,
                        "colour token refers to unknown palette entry"
                    );
                    warnings.push(ThemeWarning {
                        kind: WarningKind::UnknownPaletteRef,
                        token: tok.name().to_owned(),
                        message: format!("{} refers to {}", tok.name(), err),
                        location: loc,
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
                let token = format!("color.{k}");
                tracing::warn!(
                    token = %token,
                    kind = ?WarningKind::UnknownToken,
                    "unknown colour token"
                );
                warnings.push(ThemeWarning {
                    kind: WarningKind::UnknownToken,
                    token,
                    message: format!("unknown colour token '{k}'"),
                    location: None,
                    warn_only: true,
                });
            }
        }
    }

    let radius = parse_radii(doc.get("radius").and_then(Item::as_table), fb.radius)
        .map_err(|e| attach_location(e, spanned))?;
    let mut space = parse_spacing(doc.get("space").and_then(Item::as_table), fb.space)
        .map_err(|e| attach_location(e, spanned))?;
    let size = parse_sizes(doc.get("size").and_then(Item::as_table), fb.size)
        .map_err(|e| attach_location(e, spanned))?;
    let mut typography = parse_typography(doc.get("type").and_then(Item::as_table), &fb.typography)
        .map_err(|e| attach_location(e, spanned))?;
    let border = parse_borders(doc.get("border").and_then(Item::as_table), fb.border)
        .map_err(|e| attach_location(e, spanned))?;
    let opacity = parse_opacities(doc.get("opacity").and_then(Item::as_table), fb.opacity)
        .map_err(|e| attach_location(e, spanned))?;
    let shadow = parse_shadows(doc.get("shadow").and_then(Item::as_table), fb.shadow)
        .map_err(|e| attach_location(e, spanned))?;
    let motion = parse_motion(doc.get("motion").and_then(Item::as_table), fb.motion)
        .map_err(|e| attach_location(e, spanned))?;
    let icon = parse_icons(doc.get("icon").and_then(Item::as_table), &fb.icon)
        .map_err(|e| attach_location(e, spanned))?;
    let glass = parse_glass_set(
        doc.get("glass").and_then(Item::as_table),
        fb.glass,
        &palette,
        &custom_palette,
        &mut warnings,
    )
    .map_err(|e| attach_location(e, spanned))?;

    if let Some(glass_tbl) = doc.get("glass").and_then(Item::as_table) {
        for (k, _) in glass_tbl.iter() {
            if GlassRole::from_name(k).is_none() {
                let token = format!("glass.{k}");
                tracing::warn!(
                    token = %token,
                    kind = ?WarningKind::UnknownToken,
                    "unknown glass role"
                );
                warnings.push(ThemeWarning {
                    kind: WarningKind::UnknownToken,
                    token,
                    message: format!("unknown glass role '{k}'"),
                    location: None,
                    warn_only: true,
                });
            }
        }
    }

    apply_scales(&mut typography, &mut space, opts, &mut warnings)?;
    drop(resolve_span);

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

    let contrast_span = tracing::debug_span!("theme.contrast", theme = %theme.meta.name).entered();
    let contrast = evaluate_contrast(&theme, opts.contrast_check, &mut warnings)?;
    drop(contrast_span);

    Ok(LoadOutcome {
        theme,
        warnings,
        contrast,
    })
}
