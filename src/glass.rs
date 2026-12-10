//! Glass material parameters, depth rules, tone references and per-role set.

use crate::color::Rgba;
use crate::fingerprint::Fnv1a64;
use crate::roles::GlassRole;

/// Base preset constructor corresponding to `liquid_rust::Material` 0.2.6.
///
/// ```
/// use ouro_theme::BaseMaterial;
///
/// assert_eq!(BaseMaterial::from_name("regular"), Some(BaseMaterial::Regular));
/// assert_eq!(BaseMaterial::Regular.default_params().frost, 10.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseMaterial {
    /// `Material::regular()`.
    Regular,
    /// `Material::clear()`.
    Clear,
    /// `Material::clear_bar()`.
    ClearBar,
    /// `Material::identity()`.
    Identity,
}

impl BaseMaterial {
    const REGULAR_LIGHT_TONE: Tone = Tone {
        lift: 0.0,
        luminance: 0.92,
        luminance_mix: 0.3,
        lighten: 0.2,
        darken_to: 0.75,
        darken: 0.1,
    };

    const REGULAR_DARK_TONE: Tone = Tone {
        lift: 0.03,
        luminance: 0.25,
        luminance_mix: 0.2,
        lighten: 0.0,
        darken_to: 0.0,
        darken: 0.25,
    };

    const CLEAR_TONE: Tone = Tone {
        lift: 0.063,
        luminance: 1.0,
        luminance_mix: 0.04,
        lighten: 0.0,
        darken_to: 1.0,
        darken: 0.0,
    };

    const CLEAR_BAR_TONE: Tone = Tone {
        lift: 0.0,
        luminance: 0.6,
        luminance_mix: 0.33,
        lighten: 0.0,
        darken_to: 1.0,
        darken: 0.0,
    };

    /// Stable TOML name of this base preset.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Clear => "clear",
            Self::ClearBar => "clear_bar",
            Self::Identity => "identity",
        }
    }

    /// Parses a base preset name (`regular`, `clear`, `clear_bar`, `identity`).
    #[must_use]
    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "regular" => Some(Self::Regular),
            "clear" => Some(Self::Clear),
            "clear_bar" => Some(Self::ClearBar),
            "identity" => Some(Self::Identity),
            _ => None,
        }
    }

    /// Returns the preset's default light backdrop tone.
    #[must_use]
    pub const fn light_tone(self) -> Tone {
        match self {
            Self::Regular => Self::REGULAR_LIGHT_TONE,
            Self::Clear => Self::CLEAR_TONE,
            Self::ClearBar => Self::CLEAR_BAR_TONE,
            Self::Identity => Tone::NONE,
        }
    }

    /// Returns the preset's default dark backdrop tone.
    #[must_use]
    pub const fn dark_tone(self) -> Tone {
        match self {
            Self::Regular => Self::REGULAR_DARK_TONE,
            Self::Clear => Self::CLEAR_TONE,
            Self::ClearBar => Self::CLEAR_BAR_TONE,
            Self::Identity => Tone::NONE,
        }
    }

    /// Returns the default [`GlassParams`] values for this base preset, matching
    /// `liquid_rust::Material` 0.2.6 field-for-field.
    #[must_use]
    pub const fn default_params(self) -> GlassParams {
        match self {
            Self::Regular => GlassParams {
                base: Self::Regular,
                refraction: 0.7,
                depth: DepthRule::Fixed(30.0),
                dispersion: 0.2,
                frost: 10.0,
                splay: 0.2,
                specular: 0.3,
                rim: 0.157,
                rim_shade: 0.05,
                hairline: 0.0,
                edge: 0.2,
                shadow: ShadowParams {
                    offset_y: 8.0,
                    blur: 15.0,
                    opacity: 0.06,
                },
                light_tone: Self::REGULAR_LIGHT_TONE,
                dark_tone: Self::REGULAR_DARK_TONE,
                adaptive: true,
                tint: None,
                dim: 0.0,
                radius: Radius::Px(0.0),
                fallback: Rgba::TRANSPARENT,
            },
            Self::Clear => GlassParams {
                base: Self::Clear,
                refraction: 0.7,
                depth: DepthRule::Fixed(30.0),
                dispersion: 0.2,
                frost: 6.0,
                splay: 0.2,
                specular: 0.4,
                rim: 0.157,
                rim_shade: 0.098,
                hairline: 0.0,
                edge: 0.2,
                shadow: ShadowParams {
                    offset_y: 8.0,
                    blur: 15.0,
                    opacity: 0.02,
                },
                light_tone: Self::CLEAR_TONE,
                dark_tone: Self::CLEAR_TONE,
                adaptive: false,
                tint: None,
                dim: 0.0,
                radius: Radius::Px(0.0),
                fallback: Rgba::TRANSPARENT,
            },
            Self::ClearBar => GlassParams {
                base: Self::ClearBar,
                refraction: 0.7,
                depth: DepthRule::Fixed(30.0),
                dispersion: 0.2,
                frost: 3.0,
                splay: 0.2,
                specular: 0.2,
                rim: 0.157,
                rim_shade: 0.0,
                hairline: 0.157,
                edge: 0.2,
                shadow: ShadowParams {
                    offset_y: 8.0,
                    blur: 15.0,
                    opacity: 0.02,
                },
                light_tone: Self::CLEAR_BAR_TONE,
                dark_tone: Self::CLEAR_BAR_TONE,
                adaptive: false,
                tint: None,
                dim: 0.0,
                radius: Radius::Px(0.0),
                fallback: Rgba::TRANSPARENT,
            },
            Self::Identity => GlassParams {
                base: Self::Identity,
                refraction: 0.0,
                depth: DepthRule::Fixed(1.0),
                dispersion: 0.0,
                frost: 0.0,
                splay: 0.0,
                specular: 0.0,
                rim: 0.0,
                rim_shade: 0.0,
                hairline: 0.0,
                edge: 0.0,
                shadow: ShadowParams::NONE,
                light_tone: Tone::NONE,
                dark_tone: Tone::NONE,
                adaptive: false,
                tint: None,
                dim: 0.0,
                radius: Radius::Px(0.0),
                fallback: Rgba::TRANSPARENT,
            },
        }
    }
}

/// Rule for computing bevel depth in points from a shape's height.
///
/// ```
/// use ouro_theme::DepthRule;
///
/// let rule = DepthRule::Divide { by: 3.0, min: 4.0, max: 14.0 };
/// assert_eq!(rule.eval(36.0), 12.0);
/// assert_eq!(rule.eval(9.0), 4.0);
/// assert_eq!(rule.eval(60.0), 14.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DepthRule {
    /// Fixed bevel depth in points.
    Fixed(f32),
    /// Proportional depth `(height / by).clamp(min, max)` in `f32`.
    Divide {
        /// Positive divisor.
        by: f32,
        /// Minimum bevel depth in points.
        min: f32,
        /// Maximum bevel depth in points.
        max: f32,
    },
}

impl DepthRule {
    /// Evaluates the bevel depth for a shape of `height` points using the exact
    /// `f32` operation order `(height / by).clamp(min, max)`.
    #[must_use]
    pub fn eval(self, height: f32) -> f32 {
        match self {
            Self::Fixed(d) => d,
            Self::Divide { by, min, max } => (height / by).clamp(min, max),
        }
    }

    pub(crate) fn hash_into(self, h: &mut Fnv1a64) {
        match self {
            Self::Fixed(d) => {
                h.write_u8(0);
                h.write_f32(d);
            }
            Self::Divide { by, min, max } => {
                h.write_u8(1);
                h.write_f32(by);
                h.write_f32(min);
                h.write_f32(max);
            }
        }
    }
}

/// Backdrop tone-mapping parameters matching `liquid_rust::Tone`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    /// `LINEAR_DODGE` lift grey.
    pub lift: f32,
    /// Target luminance of the `LUMINOSITY` fill.
    pub luminance: f32,
    /// Opacity of the `LUMINOSITY` fill.
    pub luminance_mix: f32,
    /// Opacity of the white `LIGHTEN` fill.
    pub lighten: f32,
    /// Grey target of the `DARKEN` fill.
    pub darken_to: f32,
    /// Opacity of the `DARKEN` fill.
    pub darken: f32,
}

impl Tone {
    /// Identity tone leaving the backdrop untouched.
    pub const NONE: Self = Self {
        lift: 0.0,
        luminance: 0.0,
        luminance_mix: 0.0,
        lighten: 0.0,
        darken_to: 1.0,
        darken: 0.0,
    };

    pub(crate) fn hash_into(self, h: &mut Fnv1a64) {
        h.write_f32(self.lift);
        h.write_f32(self.luminance);
        h.write_f32(self.luminance_mix);
        h.write_f32(self.lighten);
        h.write_f32(self.darken_to);
        h.write_f32(self.darken);
    }
}

/// Unresolved tone reference in a theme file.
///
/// ```
/// use ouro_theme::{BaseMaterial, ToneRef};
///
/// let tone = ToneRef::BaseDark.resolve(BaseMaterial::Regular);
/// assert_eq!(tone, BaseMaterial::Regular.dark_tone());
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToneRef {
    /// Inherit `base.light_tone`.
    BaseLight,
    /// Inherit `base.dark_tone`.
    BaseDark,
    /// Explicit tone parameters.
    Explicit(Tone),
}

impl ToneRef {
    /// Resolves this reference against a [`BaseMaterial`].
    #[must_use]
    pub const fn resolve(self, base: BaseMaterial) -> Tone {
        match self {
            Self::BaseLight => base.light_tone(),
            Self::BaseDark => base.dark_tone(),
            Self::Explicit(t) => t,
        }
    }
}

/// Drop shadow parameters matching `liquid_rust::Shadow`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowParams {
    /// Vertical offset in points.
    pub offset_y: f32,
    /// Blur radius in points.
    pub blur: f32,
    /// Shadow opacity in `0.0..=1.0`.
    pub opacity: f32,
}

impl ShadowParams {
    /// No drop shadow (`0.0, 0.0, 0.0`).
    pub const NONE: Self = Self {
        offset_y: 0.0,
        blur: 0.0,
        opacity: 0.0,
    };

    pub(crate) fn hash_into(self, h: &mut Fnv1a64) {
        h.write_f32(self.offset_y);
        h.write_f32(self.blur);
        h.write_f32(self.opacity);
    }
}

/// Corner radius token: fixed points or full pill capsule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Radius {
    /// Rounded rectangle corner radius in points.
    Px(f32),
    /// Full capsule (half the shorter side).
    Capsule,
}

impl Radius {
    pub(crate) fn hash_into(self, h: &mut Fnv1a64) {
        match self {
            Self::Px(px) => {
                h.write_u8(0);
                h.write_f32(px);
            }
            Self::Capsule => h.write_u8(1),
        }
    }
}

/// Fully resolved glass material and fallback parameters for one [`GlassRole`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassParams {
    /// Base preset from which unset fields inherit.
    pub base: BaseMaterial,
    /// Bevel displacement strength (`0..=1`).
    pub refraction: f32,
    /// Bevel depth rule in points.
    pub depth: DepthRule,
    /// Chromatic split inside the bevel (`0..=1`).
    pub dispersion: f32,
    /// Backdrop blur radius in points (`>= 0`).
    pub frost: f32,
    /// Specular light spread around the rim (`0..=1`).
    pub splay: f32,
    /// Specular rim strength (`0..=1`).
    pub specular: f32,
    /// Bright inner rim intensity.
    pub rim: f32,
    /// Broad soft shade under the lit edge.
    pub rim_shade: f32,
    /// Crisp inner hairline (`0..=1`).
    pub hairline: f32,
    /// Darkened outer edge burn (`0..=1`).
    pub edge: f32,
    /// Drop shadow under the glass.
    pub shadow: ShadowParams,
    /// Backdrop tone when glass is light.
    pub light_tone: Tone,
    /// Backdrop tone when glass is dark.
    pub dark_tone: Tone,
    /// Whether the glass adapts to size and backdrop luminance.
    pub adaptive: bool,
    /// Optional stained-glass tint (`None` = untinted).
    pub tint: Option<Rgba>,
    /// Localised backdrop dimming (`0..=1`).
    pub dim: f32,
    /// Shape corner radius.
    pub radius: Radius,
    /// Solid-look fallback colour for this role.
    pub fallback: Rgba,
}

impl GlassParams {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_str(self.base.name());
        h.write_f32(self.refraction);
        self.depth.hash_into(h);
        h.write_f32(self.dispersion);
        h.write_f32(self.frost);
        h.write_f32(self.splay);
        h.write_f32(self.specular);
        h.write_f32(self.rim);
        h.write_f32(self.rim_shade);
        h.write_f32(self.hairline);
        h.write_f32(self.edge);
        self.shadow.hash_into(h);
        self.light_tone.hash_into(h);
        self.dark_tone.hash_into(h);
        h.write_bool(self.adaptive);
        match self.tint {
            Some(c) => {
                h.write_u8(1);
                h.write_rgba(c);
            }
            None => h.write_u8(0),
        }
        h.write_f32(self.dim);
        self.radius.hash_into(h);
        h.write_rgba(self.fallback);
    }
}

/// Complete per-role glass material table indexed by [`GlassRole`].
///
/// ```
/// use ouro_theme::{GlassRole, Rgba, moinstech};
///
/// let theme = moinstech();
/// assert_eq!(theme.glass.get(GlassRole::Panel).fallback, Rgba::new(23, 25, 24, 230));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassSet {
    /// Material for [`GlassRole::Bar`].
    pub bar: GlassParams,
    /// Material for [`GlassRole::Pill`].
    pub pill: GlassParams,
    /// Material for [`GlassRole::Panel`].
    pub panel: GlassParams,
    /// Material for [`GlassRole::Tile`].
    pub tile: GlassParams,
    /// Material for [`GlassRole::Popup`].
    pub popup: GlassParams,
    /// Material for [`GlassRole::Tooltip`].
    pub tooltip: GlassParams,
    /// Material for [`GlassRole::Osd`].
    pub osd: GlassParams,
    /// Material for [`GlassRole::Knob`].
    pub knob: GlassParams,
}

impl GlassSet {
    /// Returns the resolved [`GlassParams`] for `role`.
    #[must_use]
    pub const fn get(&self, role: GlassRole) -> &GlassParams {
        match role {
            GlassRole::Bar => &self.bar,
            GlassRole::Pill => &self.pill,
            GlassRole::Panel => &self.panel,
            GlassRole::Tile => &self.tile,
            GlassRole::Popup => &self.popup,
            GlassRole::Tooltip => &self.tooltip,
            GlassRole::Osd => &self.osd,
            GlassRole::Knob => &self.knob,
        }
    }

    /// Returns a mutable reference to the [`GlassParams`] for `role`.
    #[must_use]
    pub const fn get_mut(&mut self, role: GlassRole) -> &mut GlassParams {
        match role {
            GlassRole::Bar => &mut self.bar,
            GlassRole::Pill => &mut self.pill,
            GlassRole::Panel => &mut self.panel,
            GlassRole::Tile => &mut self.tile,
            GlassRole::Popup => &mut self.popup,
            GlassRole::Tooltip => &mut self.tooltip,
            GlassRole::Osd => &mut self.osd,
            GlassRole::Knob => &mut self.knob,
        }
    }

    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        for &role in GlassRole::ALL {
            self.get(role).hash_into(h);
        }
    }
}
