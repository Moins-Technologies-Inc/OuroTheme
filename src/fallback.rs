//! Emergency built-in MoinsTech fallback theme and scale multipliers.

use crate::color::Rgba;
use crate::error::{ThemeError, ThemeWarning, WarningKind};
use crate::glass::{BaseMaterial, GlassParams, GlassSet, Radius, ShadowParams};
use crate::migrate::SUPPORTED_FORMAT_VERSION;
use crate::theme_file::ResolveOptions;
use crate::tokens::{
    Ansi, Borders, Colors, FontWeight, Icons, Meta, Motion, MotionTiming, Opacities, Padding,
    PageKind, Palette, Radii, ReducedMotion, Shadows, Sizes, Spacing, Theme, ThemeMode,
    ThemeSource, Typography,
};
use ouro_runtime::error::Trace;

pub(crate) fn apply_scales(
    typography: &mut Typography,
    space: &mut Spacing,
    opts: &ResolveOptions,
    warnings: &mut Vec<ThemeWarning>,
) -> Result<(), ThemeError> {
    if !opts.font_scale.is_finite() {
        return Err(ThemeError::InvalidValue {
            token: String::from("theme.font_scale"),
            message: String::from("font_scale must be finite"),
            location: None,
            trace: Trace::capture(),
        });
    }
    if !opts.spacing_scale.is_finite() {
        return Err(ThemeError::InvalidValue {
            token: String::from("theme.spacing_scale"),
            message: String::from("spacing_scale must be finite"),
            location: None,
            trace: Trace::capture(),
        });
    }

    let fs = opts.font_scale.clamp(0.5, 3.0);
    if (fs - opts.font_scale).abs() > f32::EPSILON {
        tracing::warn!(
            field = "theme.font_scale",
            kind = ?WarningKind::ClampedValue,
            requested = opts.font_scale,
            clamped = fs,
            "font_scale out of range; clamped"
        );
        warnings.push(ThemeWarning {
            kind: WarningKind::ClampedValue,
            token: String::from("theme.font_scale"),
            message: format!("font_scale {} clamped to {fs}", opts.font_scale),
            location: None,
            warn_only: true,
        });
    }
    if (fs - 1.0).abs() > f32::EPSILON {
        typography.size_body *= fs;
        typography.size_title *= fs;
        typography.size_caption *= fs;
        typography.size_small *= fs;
        typography.size_icon *= fs;
        typography.size_icon_button *= fs;
    }

    let ss = opts.spacing_scale.clamp(0.5, 2.0);
    if (ss - opts.spacing_scale).abs() > f32::EPSILON {
        tracing::warn!(
            field = "theme.spacing_scale",
            kind = ?WarningKind::ClampedValue,
            requested = opts.spacing_scale,
            clamped = ss,
            "spacing_scale out of range; clamped"
        );
        warnings.push(ThemeWarning {
            kind: WarningKind::ClampedValue,
            token: String::from("theme.spacing_scale"),
            message: format!("spacing_scale {} clamped to {ss}", opts.spacing_scale),
            location: None,
            warn_only: true,
        });
    }
    if (ss - 1.0).abs() > f32::EPSILON {
        space.panel_padding *= ss;
        scale_padding(&mut space.control_padding, ss);
        scale_padding(&mut space.chip_padding, ss);
        scale_padding(&mut space.tile_padding, ss);
        scale_padding(&mut space.tile_expand_padding, ss);
        scale_padding(&mut space.card_padding, ss);
        scale_padding(&mut space.media_button_padding, ss);
        scale_padding(&mut space.row_padding, ss);
    }
    Ok(())
}

fn scale_padding(p: &mut Padding, factor: f32) {
    p.v *= factor;
    p.h *= factor;
}

pub(crate) fn fallback_moinstech_const() -> Theme {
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
