//! Deterministic canonical TOML dump for a resolved [`Theme`].

use crate::glass::{DepthRule, Radius};
use crate::roles::GlassRole;
use crate::tokens::{ColorToken, FontWeight, Theme, ThemeMode};
use core::fmt::{self, Write as _};

pub(crate) fn dump_resolved_toml(theme: &Theme) -> String {
    let mut out = String::with_capacity(4096);
    if write_resolved_toml(theme, &mut out).is_err() {
        // Writing into a `String` is infallible.
    }
    out
}

fn write_resolved_toml(theme: &Theme, out: &mut String) -> fmt::Result {
    writeln!(out, "[theme]")?;
    writeln!(out, "name = {:?}", theme.meta.name)?;
    writeln!(out, "display_name = {:?}", theme.meta.display_name)?;
    writeln!(out, "version = {}", theme.meta.version)?;
    let mode_s = match theme.meta.mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    };
    writeln!(out, "mode = \"{mode_s}\"")?;
    writeln!(out, "fingerprint = \"0x{:016x}\"", theme.fingerprint())?;

    writeln!(out, "\n[palette]")?;
    for (k, c) in [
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
        writeln!(out, "{k} = \"{}\"", c.format_hex())?;
    }

    writeln!(out, "\n[ansi]")?;
    for (idx, c) in theme.ansi.colors.iter().enumerate() {
        writeln!(out, "color{idx} = \"{}\"", c.format_hex())?;
    }

    writeln!(out, "\n[color]")?;
    for &tok in ColorToken::ALL {
        writeln!(
            out,
            "{} = \"{}\"",
            tok.key_name(),
            tok.get(&theme.color).format_hex()
        )?;
    }

    writeln!(out, "\n[radius]")?;
    for (k, r) in [
        ("panel", theme.radius.panel),
        ("control", theme.radius.control),
        ("pill", theme.radius.pill),
        ("tile", theme.radius.tile),
        ("card", theme.radius.card),
        ("row", theme.radius.row),
        ("entry", theme.radius.entry),
    ] {
        match r {
            Radius::Px(px) => writeln!(out, "{k} = {px}")?,
            Radius::Capsule => writeln!(out, "{k} = \"capsule\"")?,
        }
    }

    writeln!(out, "\n[type]")?;
    writeln!(out, "family = {:?}", theme.typography.family)?;
    writeln!(out, "size_body = {}", theme.typography.size_body)?;
    writeln!(out, "size_title = {}", theme.typography.size_title)?;
    let wt = match theme.typography.weight_title {
        FontWeight::Normal => "normal",
        FontWeight::Bold => "bold",
    };
    writeln!(out, "weight_title = \"{wt}\"")?;

    for &role in GlassRole::ALL {
        let g = theme.glass.get(role);
        writeln!(out, "\n[glass.{}]", role.name())?;
        writeln!(out, "base = \"{}\"", g.base.name())?;
        writeln!(out, "refraction = {}", g.refraction)?;
        match g.depth {
            DepthRule::Fixed(d) => writeln!(out, "depth = {d}")?,
            DepthRule::Divide { by, min, max } => {
                writeln!(out, "depth = {{ divide = {by}, min = {min}, max = {max} }}")?;
            }
        }
        writeln!(out, "dispersion = {}", g.dispersion)?;
        writeln!(out, "frost = {}", g.frost)?;
        writeln!(out, "specular = {}", g.specular)?;
        writeln!(out, "rim = {}", g.rim)?;
        writeln!(out, "rim_shade = {}", g.rim_shade)?;
        writeln!(out, "edge = {}", g.edge)?;
        writeln!(out, "adaptive = {}", g.adaptive)?;
        match g.tint {
            Some(c) => writeln!(out, "tint = \"{}\"", c.format_hex())?,
            None => writeln!(out, "tint = \"none\"")?,
        }
        match g.radius {
            Radius::Px(px) => writeln!(out, "radius = {px}")?,
            Radius::Capsule => writeln!(out, "radius = \"capsule\"")?,
        }
        writeln!(out, "fallback = \"{}\"", g.fallback.format_hex())?;
    }

    Ok(())
}
