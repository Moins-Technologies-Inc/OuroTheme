//! Scale and glass-section TOML table parsers for format-v2 themes.

use crate::color::Rgba;
use crate::error::{ThemeError, ThemeWarning, WarningKind};
use crate::glass::{BaseMaterial, DepthRule, GlassSet, Radius, ShadowParams, Tone, ToneRef};
use crate::roles::GlassRole;
use crate::tokens::{
    Borders, FontWeight, Icons, Motion, MotionTiming, Opacities, Padding, PageKind, Palette, Radii,
    Shadows, Sizes, Spacing, Typography,
};
use ouro_runtime::error::Trace;
use toml_edit::{Item, Table, Value};

fn item_as_f32(item: &Item, token: &str) -> Result<f32, ThemeError> {
    let val = if let Some(f) = item.as_float() {
        f as f32
    } else if let Some(i) = item.as_integer() {
        i as f32
    } else {
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: "expected number".to_owned(),
            location: None,
            trace: Trace::capture(),
        });
    };
    if !val.is_finite() {
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: "value must be finite".to_owned(),
            location: None,
            trace: Trace::capture(),
        });
    }
    Ok(val)
}

fn val_as_f32(v: &Value, token: &str) -> Result<f32, ThemeError> {
    let f = if let Some(x) = v.as_float() {
        x as f32
    } else if let Some(i) = v.as_integer() {
        i as f32
    } else {
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: "expected number".to_owned(),
            location: None,
            trace: Trace::capture(),
        });
    };
    if !f.is_finite() {
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: "value must be finite".to_owned(),
            location: None,
            trace: Trace::capture(),
        });
    }
    Ok(f)
}

fn parse_radius_item(item: &Item, token: &str) -> Result<Radius, ThemeError> {
    if let Some(s) = item.as_str() {
        if s == "capsule" {
            return Ok(Radius::Capsule);
        }
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: format!("expected number or 'capsule', got '{s}'"),
            location: None,
            trace: Trace::capture(),
        });
    }
    let px = item_as_f32(item, token)?;
    if px < 0.0 {
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: "radius must be >= 0".to_owned(),
            location: None,
            trace: Trace::capture(),
        });
    }
    Ok(Radius::Px(px))
}

pub(crate) fn parse_radii(tbl: Option<&Table>, mut out: Radii) -> Result<Radii, ThemeError> {
    let Some(t) = tbl else { return Ok(out) };
    if let Some(i) = t.get("panel") {
        out.panel = parse_radius_item(i, "radius.panel")?;
    }
    if let Some(i) = t.get("control") {
        out.control = parse_radius_item(i, "radius.control")?;
    }
    if let Some(i) = t.get("pill") {
        out.pill = parse_radius_item(i, "radius.pill")?;
    }
    if let Some(i) = t.get("tile") {
        out.tile = parse_radius_item(i, "radius.tile")?;
    }
    if let Some(i) = t.get("card") {
        out.card = parse_radius_item(i, "radius.card")?;
    }
    if let Some(i) = t.get("row") {
        out.row = parse_radius_item(i, "radius.row")?;
    }
    if let Some(i) = t.get("entry") {
        out.entry = parse_radius_item(i, "radius.entry")?;
    }
    Ok(out)
}

fn parse_padding_item(item: &Item, token: &str) -> Result<Padding, ThemeError> {
    if let Some(it) = item.as_inline_table() {
        let v = it
            .get("v")
            .ok_or_else(|| ThemeError::InvalidValue {
                token: token.to_owned(),
                message: "missing 'v' in padding".to_owned(),
                location: None,
                trace: Trace::capture(),
            })
            .and_then(|val| val_as_f32(val, token))?;
        let h = it
            .get("h")
            .ok_or_else(|| ThemeError::InvalidValue {
                token: token.to_owned(),
                message: "missing 'h' in padding".to_owned(),
                location: None,
                trace: Trace::capture(),
            })
            .and_then(|val| val_as_f32(val, token))?;
        return Ok(Padding { v, h });
    }
    let px = item_as_f32(item, token)?;
    Ok(Padding { v: px, h: px })
}

pub(crate) fn parse_spacing(tbl: Option<&Table>, mut out: Spacing) -> Result<Spacing, ThemeError> {
    let Some(t) = tbl else { return Ok(out) };
    if let Some(i) = t.get("panel_padding") {
        out.panel_padding = item_as_f32(i, "space.panel_padding")?;
    }
    if let Some(i) = t.get("control_padding") {
        out.control_padding = parse_padding_item(i, "space.control_padding")?;
    }
    if let Some(i) = t.get("chip_padding") {
        out.chip_padding = parse_padding_item(i, "space.chip_padding")?;
    }
    if let Some(i) = t.get("tile_padding") {
        out.tile_padding = parse_padding_item(i, "space.tile_padding")?;
    }
    if let Some(i) = t.get("tile_expand_padding") {
        out.tile_expand_padding = parse_padding_item(i, "space.tile_expand_padding")?;
    }
    if let Some(i) = t.get("card_padding") {
        out.card_padding = parse_padding_item(i, "space.card_padding")?;
    }
    if let Some(i) = t.get("media_button_padding") {
        out.media_button_padding = parse_padding_item(i, "space.media_button_padding")?;
    }
    if let Some(i) = t.get("row_padding") {
        out.row_padding = parse_padding_item(i, "space.row_padding")?;
    }
    Ok(out)
}

pub(crate) fn parse_sizes(tbl: Option<&Table>, mut out: Sizes) -> Result<Sizes, ThemeError> {
    let Some(t) = tbl else { return Ok(out) };
    if let Some(i) = t.get("tile_min_height") {
        out.tile_min_height = item_as_f32(i, "size.tile_min_height")?;
    }
    if let Some(i) = t.get("tile_icon") {
        out.tile_icon = item_as_f32(i, "size.tile_icon")?;
    }
    if let Some(i) = t.get("slider_track") {
        out.slider_track = item_as_f32(i, "size.slider_track")?;
    }
    if let Some(i) = t.get("slider_knob") {
        out.slider_knob = item_as_f32(i, "size.slider_knob")?;
    }
    if let Some(i) = t.get("icon_button") {
        out.icon_button = item_as_f32(i, "size.icon_button")?;
    }
    if let Some(i) = t.get("separator") {
        out.separator = item_as_f32(i, "size.separator")?;
    }
    if let Some(i) = t.get("switch_knob") {
        out.switch_knob = item_as_f32(i, "size.switch_knob")?;
    }
    if let Some(i) = t.get("scrollbar") {
        out.scrollbar = item_as_f32(i, "size.scrollbar")?;
    }
    Ok(out)
}

fn parse_weight(s: &str, token: &str) -> Result<FontWeight, ThemeError> {
    match s {
        "normal" => Ok(FontWeight::Normal),
        "bold" => Ok(FontWeight::Bold),
        _ => Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: format!("unknown font weight '{s}'"),
            location: None,
            trace: Trace::capture(),
        }),
    }
}

pub(crate) fn parse_typography(
    tbl: Option<&Table>,
    fb: &Typography,
) -> Result<Typography, ThemeError> {
    let mut out = fb.clone();
    let Some(t) = tbl else { return Ok(out) };
    if let Some(s) = t.get("family").and_then(Item::as_str) {
        out.family = s.to_owned();
    }
    if let Some(arr) = t.get("fallback").and_then(Item::as_array) {
        out.fallback = arr
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
    }
    if let Some(i) = t.get("size_body") {
        out.size_body = item_as_f32(i, "type.size_body")?;
    }
    if let Some(i) = t.get("size_title") {
        out.size_title = item_as_f32(i, "type.size_title")?;
    }
    if let Some(s) = t.get("weight_title").and_then(Item::as_str) {
        out.weight_title = parse_weight(s, "type.weight_title")?;
    }
    if let Some(i) = t.get("size_caption") {
        out.size_caption = item_as_f32(i, "type.size_caption")?;
    }
    if let Some(i) = t.get("size_small") {
        out.size_small = item_as_f32(i, "type.size_small")?;
    }
    if let Some(s) = t.get("weight_strong").and_then(Item::as_str) {
        out.weight_strong = parse_weight(s, "type.weight_strong")?;
    }
    if let Some(i) = t.get("size_icon") {
        out.size_icon = item_as_f32(i, "type.size_icon")?;
    }
    if let Some(i) = t.get("size_icon_button") {
        out.size_icon_button = item_as_f32(i, "type.size_icon_button")?;
    }
    Ok(out)
}

pub(crate) fn parse_borders(tbl: Option<&Table>, mut out: Borders) -> Result<Borders, ThemeError> {
    let Some(t) = tbl else { return Ok(out) };
    if let Some(i) = t.get("panel") {
        out.panel = item_as_f32(i, "border.panel")?;
    }
    if let Some(i) = t.get("hover_ring") {
        out.hover_ring = item_as_f32(i, "border.hover_ring")?;
    }
    if let Some(i) = t.get("focus") {
        out.focus = item_as_f32(i, "border.focus")?;
    }
    if let Some(i) = t.get("slider_knob") {
        out.slider_knob = item_as_f32(i, "border.slider_knob")?;
    }
    if let Some(i) = t.get("entry") {
        out.entry = item_as_f32(i, "border.entry")?;
    }
    Ok(out)
}

pub(crate) fn parse_opacities(
    tbl: Option<&Table>,
    mut out: Opacities,
) -> Result<Opacities, ThemeError> {
    let Some(t) = tbl else { return Ok(out) };
    if let Some(i) = t.get("unavailable") {
        out.unavailable = item_as_f32(i, "opacity.unavailable")?.clamp(0.0, 1.0);
    }
    Ok(out)
}

fn parse_shadow_item(item: &Item, token: &str) -> Result<ShadowParams, ThemeError> {
    if let Some(s) = item.as_str() {
        if s == "none" {
            return Ok(ShadowParams::NONE);
        }
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: format!("expected 'none' or shadow table, got '{s}'"),
            location: None,
            trace: Trace::capture(),
        });
    }
    if let Some(it) = item.as_inline_table() {
        let offset_y = it
            .get("offset_y")
            .map(|v| val_as_f32(v, token))
            .transpose()?
            .unwrap_or(0.0);
        let blur = it
            .get("blur")
            .map(|v| val_as_f32(v, token))
            .transpose()?
            .unwrap_or(0.0);
        let opacity = it
            .get("opacity")
            .map(|v| val_as_f32(v, token))
            .transpose()?
            .unwrap_or(0.0);
        return Ok(ShadowParams {
            offset_y,
            blur,
            opacity,
        });
    }
    Err(ThemeError::InvalidValue {
        token: token.to_owned(),
        message: "invalid shadow value".to_owned(),
        location: None,
        trace: Trace::capture(),
    })
}

pub(crate) fn parse_shadows(tbl: Option<&Table>, mut out: Shadows) -> Result<Shadows, ThemeError> {
    let Some(t) = tbl else { return Ok(out) };
    if let Some(i) = t.get("panel") {
        out.panel = parse_shadow_item(i, "shadow.panel")?;
    }
    Ok(out)
}

fn parse_timing_val(v: &Value, token: &str) -> Result<MotionTiming, ThemeError> {
    let Some(it) = v.as_inline_table() else {
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: "expected inline timing table".to_owned(),
            location: None,
            trace: Trace::capture(),
        });
    };
    if let Some(ms_v) = it.get("ms").and_then(Value::as_integer)
        && let Ok(ms) = u32::try_from(ms_v)
    {
        return Ok(MotionTiming::Ms(ms));
    }
    if let Some(sp) = it.get("spring") {
        let duration = val_as_f32(sp, token)?;
        let bounce = it
            .get("bounce")
            .map(|b| val_as_f32(b, token))
            .transpose()?
            .unwrap_or(0.0);
        return Ok(MotionTiming::Spring { duration, bounce });
    }
    Err(ThemeError::InvalidValue {
        token: token.to_owned(),
        message: "timing must specify 'spring' or 'ms'".to_owned(),
        location: None,
        trace: Trace::capture(),
    })
}

pub(crate) fn parse_motion(tbl: Option<&Table>, mut out: Motion) -> Result<Motion, ThemeError> {
    let Some(t) = tbl else { return Ok(out) };
    if let Some(v) = t.get("state_change_ms").and_then(Item::as_integer)
        && let Ok(ms) = u32::try_from(v)
    {
        out.state_change_ms = ms;
    }
    if let Some(v) = t.get("page_ms").and_then(Item::as_integer)
        && let Ok(ms) = u32::try_from(v)
    {
        out.page_ms = ms;
    }
    if let Some(s) = t.get("page_kind").and_then(Item::as_str) {
        out.page_kind = match s {
            "slide" => PageKind::Slide,
            "none" => PageKind::None,
            _ => {
                return Err(ThemeError::InvalidValue {
                    token: String::from("motion.page_kind"),
                    message: format!("unknown page_kind '{s}'"),
                    location: None,
                    trace: Trace::capture(),
                });
            }
        };
    }
    if let Some(v) = t.get("open").and_then(Item::as_value) {
        out.open = parse_timing_val(v, "motion.open")?;
    }
    if let Some(v) = t.get("close").and_then(Item::as_value) {
        out.close = parse_timing_val(v, "motion.close")?;
    }
    if let Some(it) = t.get("reduced").and_then(Item::as_inline_table) {
        if let Some(s) = it.get("page_kind").and_then(Value::as_str) {
            out.reduced.page_kind = match s {
                "slide" => PageKind::Slide,
                _ => PageKind::None,
            };
        }
        if let Some(v) = it.get("open") {
            out.reduced.open = parse_timing_val(v, "motion.reduced.open")?;
        }
        if let Some(v) = it.get("close") {
            out.reduced.close = parse_timing_val(v, "motion.reduced.close")?;
        }
    }
    Ok(out)
}

pub(crate) fn parse_icons(tbl: Option<&Table>, fb: &Icons) -> Result<Icons, ThemeError> {
    let mut out = fb.clone();
    let Some(t) = tbl else { return Ok(out) };
    if let Some(s) = t.get("theme").and_then(Item::as_str) {
        out.theme = s.to_owned();
    }
    if let Some(i) = t.get("size") {
        out.size = item_as_f32(i, "icon.size")?;
    }
    Ok(out)
}

fn parse_tone_ref(item: &Item, token: &str) -> Result<ToneRef, ThemeError> {
    if let Some(s) = item.as_str() {
        return match s {
            "base.light" => Ok(ToneRef::BaseLight),
            "base.dark" => Ok(ToneRef::BaseDark),
            _ => Err(ThemeError::InvalidValue {
                token: token.to_owned(),
                message: format!("unknown tone ref '{s}'"),
                location: None,
                trace: Trace::capture(),
            }),
        };
    }
    if let Some(it) = item.as_inline_table() {
        let get = |k: &str| {
            it.get(k)
                .map(|v| val_as_f32(v, token))
                .transpose()
                .map(|o| o.unwrap_or(0.0))
        };
        return Ok(ToneRef::Explicit(Tone {
            lift: get("lift")?,
            luminance: get("luminance")?,
            luminance_mix: get("luminance_mix")?,
            lighten: get("lighten")?,
            darken_to: get("darken_to")?,
            darken: get("darken")?,
        }));
    }
    Err(ThemeError::InvalidValue {
        token: token.to_owned(),
        message: "invalid tone value".to_owned(),
        location: None,
        trace: Trace::capture(),
    })
}

fn parse_depth_rule(item: &Item, token: &str) -> Result<DepthRule, ThemeError> {
    if let Some(it) = item.as_inline_table() {
        let by = it
            .get("divide")
            .ok_or_else(|| ThemeError::InvalidValue {
                token: token.to_owned(),
                message: "depth table must specify 'divide'".to_owned(),
                location: None,
                trace: Trace::capture(),
            })
            .and_then(|v| val_as_f32(v, token))?;
        let min = it
            .get("min")
            .map(|v| val_as_f32(v, token))
            .transpose()?
            .unwrap_or(0.0);
        let max = it
            .get("max")
            .map(|v| val_as_f32(v, token))
            .transpose()?
            .unwrap_or(f32::MAX);
        if by <= 0.0 || min > max {
            return Err(ThemeError::InvalidValue {
                token: token.to_owned(),
                message: "depth divide must be > 0 and min <= max".to_owned(),
                location: None,
                trace: Trace::capture(),
            });
        }
        return Ok(DepthRule::Divide { by, min, max });
    }
    let fixed = item_as_f32(item, token)?;
    if fixed < 0.0 {
        return Err(ThemeError::InvalidValue {
            token: token.to_owned(),
            message: "fixed depth must be >= 0".to_owned(),
            location: None,
            trace: Trace::capture(),
        });
    }
    Ok(DepthRule::Fixed(fixed))
}

pub(crate) fn parse_glass_set(
    tbl: Option<&Table>,
    mut out: GlassSet,
    palette: &Palette,
    custom_palette: &[(Box<str>, Rgba)],
    warnings: &mut Vec<ThemeWarning>,
) -> Result<GlassSet, ThemeError> {
    let Some(glass_tbl) = tbl else {
        return Ok(out);
    };
    for &role in GlassRole::ALL {
        let role_name = role.name();
        let Some(role_tbl) = glass_tbl.get(role_name).and_then(Item::as_table) else {
            continue;
        };
        let prefix = format!("glass.{role_name}");
        let base = if let Some(b_str) = role_tbl.get("base").and_then(Item::as_str) {
            match BaseMaterial::from_name(b_str) {
                Some(b) => b,
                None => {
                    warnings.push(ThemeWarning {
                        kind: WarningKind::InvalidGlassField,
                        token: format!("{prefix}.base"),
                        message: format!("unknown base preset '{b_str}', inheriting regular"),
                        location: None,
                        warn_only: true,
                    });
                    BaseMaterial::Regular
                }
            }
        } else {
            out.get(role).base
        };

        let mut params = base.default_params();
        params.radius = out.get(role).radius;
        params.fallback = out.get(role).fallback;

        if let Some(i) = role_tbl.get("refraction") {
            params.refraction = item_as_f32(i, &format!("{prefix}.refraction"))?;
        }
        if let Some(i) = role_tbl.get("depth") {
            match parse_depth_rule(i, &format!("{prefix}.depth")) {
                Ok(rule) => params.depth = rule,
                Err(err) => warnings.push(ThemeWarning {
                    kind: WarningKind::InvalidGlassField,
                    token: format!("{prefix}.depth"),
                    message: err.to_string(),
                    location: None,
                    warn_only: true,
                }),
            }
        }
        if let Some(i) = role_tbl.get("dispersion") {
            params.dispersion = item_as_f32(i, &format!("{prefix}.dispersion"))?;
        }
        if let Some(i) = role_tbl.get("frost") {
            params.frost = item_as_f32(i, &format!("{prefix}.frost"))?;
        }
        if let Some(i) = role_tbl.get("splay") {
            params.splay = item_as_f32(i, &format!("{prefix}.splay"))?;
        }
        if let Some(i) = role_tbl.get("specular") {
            params.specular = item_as_f32(i, &format!("{prefix}.specular"))?;
        }
        if let Some(i) = role_tbl.get("rim") {
            params.rim = item_as_f32(i, &format!("{prefix}.rim"))?;
        }
        if let Some(i) = role_tbl.get("rim_shade") {
            params.rim_shade = item_as_f32(i, &format!("{prefix}.rim_shade"))?;
        }
        if let Some(i) = role_tbl.get("hairline") {
            params.hairline = item_as_f32(i, &format!("{prefix}.hairline"))?;
        }
        if let Some(i) = role_tbl.get("edge") {
            params.edge = item_as_f32(i, &format!("{prefix}.edge"))?;
        }
        if let Some(i) = role_tbl.get("shadow") {
            params.shadow = parse_shadow_item(i, &format!("{prefix}.shadow"))?;
        }
        if let Some(i) = role_tbl.get("light_tone") {
            match parse_tone_ref(i, &format!("{prefix}.light_tone")) {
                Ok(tr) => params.light_tone = tr.resolve(base),
                Err(err) => warnings.push(ThemeWarning {
                    kind: WarningKind::InvalidGlassField,
                    token: format!("{prefix}.light_tone"),
                    message: err.to_string(),
                    location: None,
                    warn_only: true,
                }),
            }
        }
        if let Some(i) = role_tbl.get("dark_tone") {
            match parse_tone_ref(i, &format!("{prefix}.dark_tone")) {
                Ok(tr) => params.dark_tone = tr.resolve(base),
                Err(err) => warnings.push(ThemeWarning {
                    kind: WarningKind::InvalidGlassField,
                    token: format!("{prefix}.dark_tone"),
                    message: err.to_string(),
                    location: None,
                    warn_only: true,
                }),
            }
        }
        if let Some(b) = role_tbl.get("adaptive").and_then(Item::as_bool) {
            params.adaptive = b;
        }
        if let Some(s) = role_tbl.get("tint").and_then(Item::as_str) {
            if s == "none" {
                params.tint = None;
            } else {
                let c = palette
                    .resolve_literal_or_ref(s, custom_palette)
                    .map_err(|source| ThemeError::InvalidColor {
                        token: format!("{prefix}.tint"),
                        location: None,
                        source,
                    })?;
                params.tint = Some(c);
            }
        }
        if let Some(i) = role_tbl.get("dim") {
            params.dim = item_as_f32(i, &format!("{prefix}.dim"))?;
        }
        if let Some(i) = role_tbl.get("radius") {
            params.radius = parse_radius_item(i, &format!("{prefix}.radius"))?;
        }
        if let Some(s) = role_tbl.get("fallback").and_then(Item::as_str) {
            params.fallback =
                palette
                    .resolve_literal_or_ref(s, custom_palette)
                    .map_err(|source| ThemeError::InvalidColor {
                        token: format!("{prefix}.fallback"),
                        location: None,
                        source,
                    })?;
        }
        *out.get_mut(role) = params;
    }
    Ok(out)
}
