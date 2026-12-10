#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Acceptance 1c: MoinsTech `glass.bar` and `glass.pill`, converted to
//! `liquid_rust::Material` (0.2.6 dev-dependency) via the normative mapping,
//! compare with `PartialEq` against Ironbar's `surface_material` and `pill_material`
//! (`bc2a4e4`, `crates/gtk-liquid-glass/src/render.rs` L437-494).

use liquid_rust::{Color, Material, Shadow, Tone};
use ouro_theme::{GlassParams, GlassRole, Rgba, moinstech};

/// Normative `GlassParams` -> `liquid_rust::Material` mapping (CORE-004 §1).
fn to_liquid_material(params: &GlassParams, height: f32) -> Material {
    let map_tone = |t: ouro_theme::Tone| Tone {
        lift: t.lift,
        luminance: t.luminance,
        luminance_mix: t.luminance_mix,
        lighten: t.lighten,
        darken_to: t.darken_to,
        darken: t.darken,
    };
    Material {
        refraction: params.refraction,
        depth: params.depth.eval(height),
        dispersion: params.dispersion,
        frost: params.frost,
        splay: params.splay,
        specular: params.specular,
        rim: params.rim,
        rim_shade: params.rim_shade,
        hairline: params.hairline,
        edge: params.edge,
        shadow: Shadow {
            offset_y: params.shadow.offset_y,
            blur: params.shadow.blur,
            opacity: params.shadow.opacity,
        },
        light_tone: map_tone(params.light_tone),
        dark_tone: map_tone(params.dark_tone),
        adaptive: params.adaptive,
        tint: params.tint.map(|c| {
            let [r, g, b, a] = c.to_srgb_f32();
            Color { r, g, b, a }
        }),
        dim: params.dim,
    }
}

/// Verbatim copy of Ironbar `bc2a4e4` `crates/gtk-liquid-glass/src/render.rs` L437-463.
fn ironbar_surface_material_regular(tint: Option<Color>, height: f32) -> Material {
    let base = Material::regular();
    Material {
        refraction: 0.35,
        depth: (height / 3.0).clamp(4.0, 14.0),
        dispersion: 0.04,
        specular: 0.18,
        rim: 0.08,
        rim_shade: 0.0,
        edge: 0.08,
        shadow: Shadow {
            offset_y: 0.0,
            blur: 0.0,
            opacity: 0.0,
        },
        tint,
        adaptive: false,
        light_tone: base.dark_tone,
        ..base
    }
}

/// Verbatim copy of Ironbar `bc2a4e4` `crates/gtk-liquid-glass/src/render.rs` L467-494.
fn ironbar_pill_material(height: f32) -> Material {
    Material {
        refraction: 0.2,
        depth: (height / 4.0).clamp(3.0, 8.0),
        dispersion: 0.0,
        frost: 8.0,
        specular: 0.12,
        rim: 0.06,
        rim_shade: 0.0,
        edge: 0.05,
        shadow: Shadow {
            offset_y: 0.0,
            blur: 0.0,
            opacity: 0.0,
        },
        tint: Some(Color {
            r: 0.24,
            g: 0.25,
            b: 0.245,
            a: 0.55,
        }),
        adaptive: false,
        light_tone: Material::regular().dark_tone,
        ..Material::regular()
    }
}

#[test]
fn glass_bar_and_pill_match_ironbar_materials_at_every_height() {
    let theme = moinstech();
    let bar = theme.glass.get(GlassRole::Bar);
    let pill = theme.glass.get(GlassRole::Pill);

    // E17/E38: panel & bar fallback = ink / 0.90 (#171918E6)
    assert_eq!(bar.fallback, Rgba::new(0x17, 0x19, 0x18, 0xE6));
    assert_eq!(
        theme.glass.get(GlassRole::Panel).fallback,
        Rgba::new(0x17, 0x19, 0x18, 0xE6)
    );
    assert_eq!(theme.color.panel, Rgba::new(0x17, 0x19, 0x18, 0xE6));

    let bar_tint = {
        let [r, g, b, a] = Rgba::new(0x17, 0x19, 0x18, 0x8C).to_srgb_f32();
        Some(Color { r, g, b, a })
    };

    let heights: Vec<f32> = (1..=128)
        .map(|h| h as f32)
        .chain([24.5_f32, 37.75_f32])
        .collect();

    for h in heights {
        // Bar: exact full Material equality (including bit-exact depth).
        let got_bar = to_liquid_material(bar, h);
        let ref_bar = ironbar_surface_material_regular(bar_tint, h);
        assert_eq!(got_bar, ref_bar, "bar Material mismatch at height {h}");

        // Pill: full Material equality with tint taken from reference, plus separate
        // tint tolerance <= 0.5/255 per channel.
        let got_pill = to_liquid_material(pill, h);
        let ref_pill = ironbar_pill_material(h);
        let got_tint = got_pill.tint.expect("pill has tint");
        let ref_tint = ref_pill.tint.expect("ref pill has tint");
        let tol = 0.5 / 255.0;
        assert!((got_tint.r - ref_tint.r).abs() <= tol, "pill tint.r at {h}");
        assert!((got_tint.g - ref_tint.g).abs() <= tol, "pill tint.g at {h}");
        assert!((got_tint.b - ref_tint.b).abs() <= tol, "pill tint.b at {h}");
        assert!((got_tint.a - ref_tint.a).abs() <= tol, "pill tint.a at {h}");

        let got_pill_norm = Material {
            tint: ref_pill.tint,
            ..got_pill
        };
        assert_eq!(
            got_pill_norm, ref_pill,
            "pill Material mismatch at height {h}"
        );
    }
}
