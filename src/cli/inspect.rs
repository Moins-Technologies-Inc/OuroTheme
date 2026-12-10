//! Resolved-token inspection (`show`) and declarative token catalogue (`tokens`)
//! for [`crate::cli`].

use crate::glass::{DepthRule, Radius, ShadowParams, Tone};
use crate::roles::GlassRole;
use crate::tokens::{ColorToken, Colors, FontWeight, MotionTiming, Padding, PageKind, Theme};
use std::io::{self, Write};
use toml_edit::{Item, Table};

/// Provenance of a resolved token value reported by `ouro theme show`.
///
/// ```
/// use ouro_theme::cli::TokenOrigin;
///
/// assert_eq!(TokenOrigin::Theme.name(), "theme");
/// assert_eq!(TokenOrigin::Override.name(), "override");
/// assert_eq!(TokenOrigin::Fallback.name(), "fallback");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenOrigin {
    /// Defined directly by the active theme file (or its active variant).
    Theme,
    /// Overridden via `theme.overrides.*` in configuration.
    Override,
    /// Inherited from the built-in MoinsTech fallback defaults.
    Fallback,
}

impl TokenOrigin {
    /// Stable lowercase label (`"theme"`, `"override"`, or `"fallback"`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Override => "override",
            Self::Fallback => "fallback",
        }
    }
}

/// One resolved token row rendered by `ouro theme show`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedToken {
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) origin: TokenOrigin,
}

/// Collects every resolved token in `theme` in deterministic declaration order
/// together with its [`TokenOrigin`].
#[must_use]
pub(crate) fn collect_resolved_tokens(
    theme: &Theme,
    raw_theme: Option<&Table>,
    overrides: Option<&Table>,
) -> Vec<ResolvedToken> {
    let mut rows = Vec::with_capacity(240);

    for (key, c) in [
        ("ink", theme.palette.ink),
        ("canvas", theme.palette.canvas),
        ("secondary", theme.palette.secondary),
        ("divider", theme.palette.divider),
        ("accent", theme.palette.accent),
        ("accent_hover", theme.palette.accent_hover),
        ("warning", theme.palette.warning),
        ("danger", theme.palette.danger),
        ("surface", theme.palette.surface),
        ("raised", theme.palette.raised),
        ("shadow", theme.palette.shadow),
    ] {
        rows.push(ResolvedToken {
            name: format!("palette.{key}"),
            value: c.format_hex(),
            origin: origin_2(overrides, raw_theme, "palette", key),
        });
    }

    for (idx, c) in theme.ansi.colors.iter().enumerate() {
        let key = format!("color{idx}");
        rows.push(ResolvedToken {
            name: format!("ansi.{key}"),
            value: c.format_hex(),
            origin: origin_2(overrides, raw_theme, "ansi", &key),
        });
    }

    for &tok in ColorToken::ALL {
        rows.push(ResolvedToken {
            name: tok.name().to_owned(),
            value: tok.get(&theme.color).format_hex(),
            origin: origin_2(overrides, raw_theme, "color", tok.key_name()),
        });
    }

    for (key, r) in [
        ("panel", theme.radius.panel),
        ("control", theme.radius.control),
        ("pill", theme.radius.pill),
        ("tile", theme.radius.tile),
        ("card", theme.radius.card),
        ("row", theme.radius.row),
        ("entry", theme.radius.entry),
    ] {
        rows.push(ResolvedToken {
            name: format!("radius.{key}"),
            value: fmt_radius(r),
            origin: origin_2(overrides, raw_theme, "radius", key),
        });
    }

    rows.push(ResolvedToken {
        name: String::from("space.panel_padding"),
        value: format!("{}", theme.space.panel_padding),
        origin: origin_2(overrides, raw_theme, "space", "panel_padding"),
    });
    for (key, p) in [
        ("control_padding", theme.space.control_padding),
        ("chip_padding", theme.space.chip_padding),
        ("tile_padding", theme.space.tile_padding),
        ("tile_expand_padding", theme.space.tile_expand_padding),
        ("card_padding", theme.space.card_padding),
        ("media_button_padding", theme.space.media_button_padding),
        ("row_padding", theme.space.row_padding),
    ] {
        rows.push(ResolvedToken {
            name: format!("space.{key}"),
            value: fmt_padding(p),
            origin: origin_2(overrides, raw_theme, "space", key),
        });
    }

    for (key, v) in [
        ("tile_min_height", theme.size.tile_min_height),
        ("tile_icon", theme.size.tile_icon),
        ("slider_track", theme.size.slider_track),
        ("slider_knob", theme.size.slider_knob),
        ("icon_button", theme.size.icon_button),
        ("separator", theme.size.separator),
        ("switch_knob", theme.size.switch_knob),
        ("scrollbar", theme.size.scrollbar),
    ] {
        rows.push(ResolvedToken {
            name: format!("size.{key}"),
            value: format!("{v}"),
            origin: origin_2(overrides, raw_theme, "size", key),
        });
    }

    rows.push(ResolvedToken {
        name: String::from("type.family"),
        value: theme.typography.family.clone(),
        origin: origin_2(overrides, raw_theme, "type", "family"),
    });
    rows.push(ResolvedToken {
        name: String::from("type.fallback"),
        value: theme.typography.fallback.join(", "),
        origin: origin_2(overrides, raw_theme, "type", "fallback"),
    });
    for (key, v) in [
        ("size_body", theme.typography.size_body),
        ("size_title", theme.typography.size_title),
        ("size_caption", theme.typography.size_caption),
        ("size_small", theme.typography.size_small),
        ("size_icon", theme.typography.size_icon),
        ("size_icon_button", theme.typography.size_icon_button),
    ] {
        rows.push(ResolvedToken {
            name: format!("type.{key}"),
            value: format!("{v}"),
            origin: origin_2(overrides, raw_theme, "type", key),
        });
    }
    rows.push(ResolvedToken {
        name: String::from("type.weight_title"),
        value: fmt_weight(theme.typography.weight_title).to_owned(),
        origin: origin_2(overrides, raw_theme, "type", "weight_title"),
    });
    rows.push(ResolvedToken {
        name: String::from("type.weight_strong"),
        value: fmt_weight(theme.typography.weight_strong).to_owned(),
        origin: origin_2(overrides, raw_theme, "type", "weight_strong"),
    });

    for (key, v) in [
        ("panel", theme.border.panel),
        ("hover_ring", theme.border.hover_ring),
        ("focus", theme.border.focus),
        ("slider_knob", theme.border.slider_knob),
        ("entry", theme.border.entry),
    ] {
        rows.push(ResolvedToken {
            name: format!("border.{key}"),
            value: format!("{v}"),
            origin: origin_2(overrides, raw_theme, "border", key),
        });
    }

    rows.push(ResolvedToken {
        name: String::from("opacity.unavailable"),
        value: format!("{}", theme.opacity.unavailable),
        origin: origin_2(overrides, raw_theme, "opacity", "unavailable"),
    });

    rows.push(ResolvedToken {
        name: String::from("shadow.panel"),
        value: fmt_shadow(theme.shadow.panel),
        origin: origin_2(overrides, raw_theme, "shadow", "panel"),
    });

    rows.push(ResolvedToken {
        name: String::from("motion.state_change_ms"),
        value: format!("{}", theme.motion.state_change_ms),
        origin: origin_2(overrides, raw_theme, "motion", "state_change_ms"),
    });
    rows.push(ResolvedToken {
        name: String::from("motion.page_ms"),
        value: format!("{}", theme.motion.page_ms),
        origin: origin_2(overrides, raw_theme, "motion", "page_ms"),
    });
    rows.push(ResolvedToken {
        name: String::from("motion.page_kind"),
        value: fmt_page_kind(theme.motion.page_kind).to_owned(),
        origin: origin_2(overrides, raw_theme, "motion", "page_kind"),
    });
    rows.push(ResolvedToken {
        name: String::from("motion.open"),
        value: fmt_timing(theme.motion.open),
        origin: origin_2(overrides, raw_theme, "motion", "open"),
    });
    rows.push(ResolvedToken {
        name: String::from("motion.close"),
        value: fmt_timing(theme.motion.close),
        origin: origin_2(overrides, raw_theme, "motion", "close"),
    });
    rows.push(ResolvedToken {
        name: String::from("motion.reduced"),
        value: format!(
            "page_kind={}, open={}, close={}",
            fmt_page_kind(theme.motion.reduced.page_kind),
            fmt_timing(theme.motion.reduced.open),
            fmt_timing(theme.motion.reduced.close),
        ),
        origin: origin_2(overrides, raw_theme, "motion", "reduced"),
    });

    rows.push(ResolvedToken {
        name: String::from("icon.theme"),
        value: theme.icon.theme.clone(),
        origin: origin_2(overrides, raw_theme, "icon", "theme"),
    });
    rows.push(ResolvedToken {
        name: String::from("icon.size"),
        value: format!("{}", theme.icon.size),
        origin: origin_2(overrides, raw_theme, "icon", "size"),
    });

    for &role in GlassRole::ALL {
        let r = role.name();
        let g = theme.glass.get(role);
        let glass_rows: [(&str, String); 19] = [
            ("base", g.base.name().to_owned()),
            ("refraction", format!("{}", g.refraction)),
            ("depth", fmt_depth(g.depth)),
            ("dispersion", format!("{}", g.dispersion)),
            ("frost", format!("{}", g.frost)),
            ("splay", format!("{}", g.splay)),
            ("specular", format!("{}", g.specular)),
            ("rim", format!("{}", g.rim)),
            ("rim_shade", format!("{}", g.rim_shade)),
            ("hairline", format!("{}", g.hairline)),
            ("edge", format!("{}", g.edge)),
            ("shadow", fmt_shadow(g.shadow)),
            ("light_tone", fmt_tone(g.light_tone)),
            ("dark_tone", fmt_tone(g.dark_tone)),
            ("adaptive", format!("{}", g.adaptive)),
            (
                "tint",
                g.tint
                    .map_or_else(|| String::from("none"), |c| c.format_hex()),
            ),
            ("dim", format!("{}", g.dim)),
            ("radius", fmt_radius(g.radius)),
            ("fallback", g.fallback.format_hex()),
        ];
        for (field, value) in glass_rows {
            rows.push(ResolvedToken {
                name: format!("glass.{r}.{field}"),
                value,
                origin: origin_3(overrides, raw_theme, "glass", r, field),
            });
        }
    }

    rows
}

/// Prints the declarative `tokens!`-generated semantic colour catalogue plus scale
/// token metadata.
pub(crate) fn write_token_catalogue(out: &mut dyn Write) -> io::Result<()> {
    for meta in Colors::META {
        writeln!(
            out,
            "{}\t{}\t{}\t{}",
            meta.name,
            meta.css_var,
            meta.default_ref,
            meta.doc.trim()
        )?;
    }

    const SCALE_CATALOGUE: &[(&str, &str, &str)] = &[
        (
            "palette.ink",
            "--ouro-palette-ink",
            "Base dark ink literal colour",
        ),
        (
            "palette.canvas",
            "--ouro-palette-canvas",
            "Base light canvas literal colour",
        ),
        (
            "palette.secondary",
            "--ouro-palette-secondary",
            "Secondary muted neutral literal colour",
        ),
        (
            "palette.divider",
            "--ouro-palette-divider",
            "Divider neutral literal colour",
        ),
        (
            "palette.accent",
            "--ouro-palette-accent",
            "Primary brand accent literal colour",
        ),
        (
            "palette.accent_hover",
            "--ouro-palette-accent-hover",
            "Hover shade of brand accent",
        ),
        (
            "palette.warning",
            "--ouro-palette-warning",
            "Warning amber literal colour",
        ),
        (
            "palette.danger",
            "--ouro-palette-danger",
            "Danger coral literal colour",
        ),
        (
            "palette.surface",
            "--ouro-palette-surface",
            "Recessed card surface literal colour",
        ),
        (
            "palette.raised",
            "--ouro-palette-raised",
            "Raised interactive surface literal colour",
        ),
        (
            "palette.shadow",
            "--ouro-palette-shadow",
            "Drop-shadow black literal colour",
        ),
        (
            "ansi.color0..color15",
            "--ouro-ansi-color0..15",
            "16-colour ANSI terminal palette",
        ),
        ("radius.panel", "--ouro-radius-panel", "Panel corner radius"),
        (
            "radius.control",
            "--ouro-radius-control",
            "Control/button corner radius",
        ),
        (
            "radius.pill",
            "--ouro-radius-pill",
            "Pill/capsule corner radius",
        ),
        ("radius.tile", "--ouro-radius-tile", "Tile corner radius"),
        ("radius.card", "--ouro-radius-card", "Card corner radius"),
        ("radius.row", "--ouro-radius-row", "List row corner radius"),
        (
            "radius.entry",
            "--ouro-radius-entry",
            "Text entry corner radius",
        ),
        (
            "space.panel_padding",
            "--ouro-space-panel-padding",
            "Outer panel padding",
        ),
        (
            "space.control_padding",
            "--ouro-space-control-padding",
            "Button and entry padding",
        ),
        (
            "space.chip_padding",
            "--ouro-space-chip-padding",
            "Pin chip padding",
        ),
        (
            "space.tile_padding",
            "--ouro-space-tile-padding",
            "Tile button padding",
        ),
        (
            "space.tile_expand_padding",
            "--ouro-space-tile-expand-padding",
            "Tile expand chevron padding",
        ),
        (
            "space.card_padding",
            "--ouro-space-card-padding",
            "Card padding",
        ),
        (
            "space.media_button_padding",
            "--ouro-space-media-button-padding",
            "Media control button padding",
        ),
        (
            "space.row_padding",
            "--ouro-space-row-padding",
            "Detail list row padding",
        ),
        (
            "size.tile_min_height",
            "--ouro-size-tile-min-height",
            "Minimum tile height",
        ),
        (
            "size.tile_icon",
            "--ouro-size-tile-icon",
            "Tile icon circle diameter",
        ),
        (
            "size.slider_track",
            "--ouro-size-slider-track",
            "Slider track thickness",
        ),
        (
            "size.slider_knob",
            "--ouro-size-slider-knob",
            "Slider knob diameter",
        ),
        (
            "size.icon_button",
            "--ouro-size-icon-button",
            "Minimum icon button width",
        ),
        (
            "size.separator",
            "--ouro-size-separator",
            "List separator line thickness",
        ),
        (
            "size.switch_knob",
            "--ouro-size-switch-knob",
            "Switch knob diameter",
        ),
        (
            "size.scrollbar",
            "--ouro-size-scrollbar",
            "Scrollbar thumb width",
        ),
        ("type.family", "--ouro-type-family", "Primary font family"),
        (
            "type.fallback",
            "--ouro-type-fallback",
            "Ordered fallback font families",
        ),
        (
            "type.size_body",
            "--ouro-type-size-body",
            "Body text size in px",
        ),
        (
            "type.size_title",
            "--ouro-type-size-title",
            "Header title size in px",
        ),
        (
            "type.size_caption",
            "--ouro-type-size-caption",
            "Caption / status size in px",
        ),
        (
            "type.size_small",
            "--ouro-type-size-small",
            "Small subtitle / badge size in px",
        ),
        (
            "type.size_icon",
            "--ouro-type-size-icon",
            "Primary icon size in px",
        ),
        (
            "type.size_icon_button",
            "--ouro-type-size-icon-button",
            "Icon button glyph size in px",
        ),
        (
            "type.weight_title",
            "--ouro-type-weight-title",
            "Header title weight",
        ),
        (
            "type.weight_strong",
            "--ouro-type-weight-strong",
            "Strong emphasis weight",
        ),
        ("border.panel", "--ouro-border-panel", "Panel border width"),
        (
            "border.hover_ring",
            "--ouro-border-hover-ring",
            "Hover inset ring width",
        ),
        (
            "border.focus",
            "--ouro-border-focus",
            "Focus inset ring width",
        ),
        (
            "border.slider_knob",
            "--ouro-border-slider-knob",
            "Slider knob border width",
        ),
        (
            "border.entry",
            "--ouro-border-entry",
            "Text entry border width",
        ),
        (
            "opacity.unavailable",
            "--ouro-opacity-unavailable",
            "Opacity for unavailable tiles",
        ),
        ("shadow.panel", "-", "Panel drop shadow parameters"),
        (
            "motion.state_change_ms",
            "-",
            "State-change transition duration in ms",
        ),
        ("motion.page_ms", "-", "Page transition duration in ms"),
        (
            "motion.page_kind",
            "-",
            "Page transition style (slide or none)",
        ),
        ("motion.open", "-", "Surface open animation timing"),
        ("motion.close", "-", "Surface close animation timing"),
        ("motion.reduced", "-", "Reduced-motion timing overrides"),
        ("icon.theme", "-", "Icon theme name"),
        ("icon.size", "-", "Default icon size in px"),
        ("glass.<role>.base", "-", "Base liquid-rust material preset"),
        (
            "glass.<role>.refraction",
            "-",
            "Glass refraction strength (0..=1)",
        ),
        (
            "glass.<role>.depth",
            "-",
            "Glass depth rule (fixed or divide/min/max)",
        ),
        (
            "glass.<role>.dispersion",
            "-",
            "Chromatic dispersion strength (0..=1)",
        ),
        (
            "glass.<role>.frost",
            "-",
            "Backdrop frost blur radius in points",
        ),
        ("glass.<role>.splay", "-", "Edge splay factor (0..=1)"),
        (
            "glass.<role>.specular",
            "-",
            "Specular highlight intensity (0..=1)",
        ),
        ("glass.<role>.rim", "-", "Rim light strength"),
        ("glass.<role>.rim_shade", "-", "Rim shade strength"),
        (
            "glass.<role>.hairline",
            "-",
            "Hairline stroke intensity (0..=1)",
        ),
        ("glass.<role>.edge", "-", "Edge highlight intensity (0..=1)"),
        ("glass.<role>.shadow", "-", "Glass drop shadow parameters"),
        (
            "glass.<role>.light_tone",
            "-",
            "Light-backdrop tone adjustment",
        ),
        (
            "glass.<role>.dark_tone",
            "-",
            "Dark-backdrop tone adjustment",
        ),
        (
            "glass.<role>.adaptive",
            "-",
            "Enable adaptive backdrop tone",
        ),
        (
            "glass.<role>.tint",
            "-",
            "Optional glass material tint colour",
        ),
        ("glass.<role>.dim", "-", "Backdrop dim amount (0..=1)"),
        (
            "glass.<role>.radius",
            "-",
            "Glass shape corner radius or capsule",
        ),
        (
            "glass.<role>.fallback",
            "-",
            "Solid-look fallback colour for this role",
        ),
    ];

    for (name, css_var, doc) in SCALE_CATALOGUE {
        writeln!(out, "{name}\t{css_var}\t-\t{doc}")?;
    }

    Ok(())
}

fn has_key_2(tbl: Option<&Table>, section: &str, key: &str) -> bool {
    tbl.and_then(|root| root.get(section))
        .and_then(Item::as_table_like)
        .and_then(|sub| sub.get(key))
        .is_some()
}

fn has_key_3(tbl: Option<&Table>, section: &str, sub: &str, key: &str) -> bool {
    tbl.and_then(|root| root.get(section))
        .and_then(Item::as_table_like)
        .and_then(|s| s.get(sub))
        .and_then(Item::as_table_like)
        .and_then(|k| k.get(key))
        .is_some()
}

fn origin_2(
    overrides: Option<&Table>,
    raw_theme: Option<&Table>,
    section: &str,
    key: &str,
) -> TokenOrigin {
    if has_key_2(overrides, section, key) {
        TokenOrigin::Override
    } else if has_key_2(raw_theme, section, key) {
        TokenOrigin::Theme
    } else {
        TokenOrigin::Fallback
    }
}

fn origin_3(
    overrides: Option<&Table>,
    raw_theme: Option<&Table>,
    section: &str,
    sub: &str,
    key: &str,
) -> TokenOrigin {
    if has_key_3(overrides, section, sub, key) {
        TokenOrigin::Override
    } else if has_key_3(raw_theme, section, sub, key) {
        TokenOrigin::Theme
    } else {
        TokenOrigin::Fallback
    }
}

fn fmt_radius(r: Radius) -> String {
    match r {
        Radius::Px(px) => format!("{px}"),
        Radius::Capsule => String::from("capsule"),
    }
}

fn fmt_padding(p: Padding) -> String {
    format!("{{ v = {}, h = {} }}", p.v, p.h)
}

const fn fmt_weight(w: FontWeight) -> &'static str {
    match w {
        FontWeight::Normal => "normal",
        FontWeight::Bold => "bold",
    }
}

const fn fmt_page_kind(k: PageKind) -> &'static str {
    match k {
        PageKind::Slide => "slide",
        PageKind::None => "none",
    }
}

fn fmt_timing(t: MotionTiming) -> String {
    match t {
        MotionTiming::Spring { duration, bounce } => {
            format!("{{ spring = {duration}, bounce = {bounce} }}")
        }
        MotionTiming::Ms(ms) => format!("{{ ms = {ms} }}"),
    }
}

fn fmt_depth(d: DepthRule) -> String {
    match d {
        DepthRule::Fixed(v) => format!("{v}"),
        DepthRule::Divide { by, min, max } => {
            format!("{{ divide = {by}, min = {min}, max = {max} }}")
        }
    }
}

fn fmt_shadow(s: ShadowParams) -> String {
    if s == ShadowParams::NONE {
        String::from("none")
    } else {
        format!(
            "{{ offset_y = {}, blur = {}, opacity = {} }}",
            s.offset_y, s.blur, s.opacity
        )
    }
}

fn fmt_tone(t: Tone) -> String {
    format!(
        "{{ lift = {}, luminance = {}, luminance_mix = {}, lighten = {}, darken_to = {}, darken = {} }}",
        t.lift, t.luminance, t.luminance_mix, t.lighten, t.darken_to, t.darken
    )
}
