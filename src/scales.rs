//! Scale token structs and the immutable resolved [`Theme`] struct.

use crate::fingerprint::Fnv1a64;
use crate::glass::{GlassSet, Radius, ShadowParams};
use crate::tokens::{Ansi, Colors, Palette};

/// Corner radius scale tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    /// Panel corner radius.
    pub panel: Radius,
    /// Control/button corner radius.
    pub control: Radius,
    /// Pill/capsule corner radius.
    pub pill: Radius,
    /// Tile corner radius.
    pub tile: Radius,
    /// Card corner radius.
    pub card: Radius,
    /// List row corner radius.
    pub row: Radius,
    /// Text entry corner radius.
    pub entry: Radius,
}

impl Radii {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        self.panel.hash_into(h);
        self.control.hash_into(h);
        self.pill.hash_into(h);
        self.tile.hash_into(h);
        self.card.hash_into(h);
        self.row.hash_into(h);
        self.entry.hash_into(h);
    }
}

/// Symmetric vertical/horizontal padding pair in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Padding {
    /// Vertical padding in points.
    pub v: f32,
    /// Horizontal padding in points.
    pub h: f32,
}

impl Padding {
    pub(crate) fn hash_into(self, h: &mut Fnv1a64) {
        h.write_f32(self.v);
        h.write_f32(self.h);
    }
}

/// Spacing and padding scale tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spacing {
    /// Outer panel padding.
    pub panel_padding: f32,
    /// Button and entry padding.
    pub control_padding: Padding,
    /// Pin chip padding.
    pub chip_padding: Padding,
    /// Tile button padding.
    pub tile_padding: Padding,
    /// Tile expand chevron padding.
    pub tile_expand_padding: Padding,
    /// Card padding.
    pub card_padding: Padding,
    /// Media control button padding.
    pub media_button_padding: Padding,
    /// Detail list row padding.
    pub row_padding: Padding,
}

impl Spacing {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_f32(self.panel_padding);
        self.control_padding.hash_into(h);
        self.chip_padding.hash_into(h);
        self.tile_padding.hash_into(h);
        self.tile_expand_padding.hash_into(h);
        self.card_padding.hash_into(h);
        self.media_button_padding.hash_into(h);
        self.row_padding.hash_into(h);
    }
}

/// Minimum-size scale tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// Minimum tile height.
    pub tile_min_height: f32,
    /// Tile icon circle diameter.
    pub tile_icon: f32,
    /// Slider track thickness.
    pub slider_track: f32,
    /// Slider knob diameter.
    pub slider_knob: f32,
    /// Minimum icon button width.
    pub icon_button: f32,
    /// Separator thickness.
    pub separator: f32,
    /// Switch knob diameter.
    pub switch_knob: f32,
    /// Scrollbar thumb width.
    pub scrollbar: f32,
}

impl Sizes {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_f32(self.tile_min_height);
        h.write_f32(self.tile_icon);
        h.write_f32(self.slider_track);
        h.write_f32(self.slider_knob);
        h.write_f32(self.icon_button);
        h.write_f32(self.separator);
        h.write_f32(self.switch_knob);
        h.write_f32(self.scrollbar);
    }
}

/// Font weight token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontWeight {
    /// Regular weight.
    Normal,
    /// Bold weight.
    Bold,
}

impl FontWeight {
    pub(crate) const fn as_u8(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Bold => 1,
        }
    }
}

/// Typography tokens.
#[derive(Clone, Debug, PartialEq)]
pub struct Typography {
    /// Primary font family name.
    pub family: String,
    /// Ordered fallback font families.
    pub fallback: Vec<String>,
    /// Body text size in px.
    pub size_body: f32,
    /// Header title size in px.
    pub size_title: f32,
    /// Header title weight.
    pub weight_title: FontWeight,
    /// Caption / status size in px.
    pub size_caption: f32,
    /// Small subtitle / badge size in px.
    pub size_small: f32,
    /// Strong/emphasis weight.
    pub weight_strong: FontWeight,
    /// Primary icon size in px.
    pub size_icon: f32,
    /// Icon button size in px.
    pub size_icon_button: f32,
}

impl Typography {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_str(&self.family);
        h.write_u32(self.fallback.len() as u32);
        for fb in &self.fallback {
            h.write_str(fb);
        }
        h.write_f32(self.size_body);
        h.write_f32(self.size_title);
        h.write_u8(self.weight_title.as_u8());
        h.write_f32(self.size_caption);
        h.write_f32(self.size_small);
        h.write_u8(self.weight_strong.as_u8());
        h.write_f32(self.size_icon);
        h.write_f32(self.size_icon_button);
    }
}

/// Border width tokens in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Borders {
    /// Panel border width.
    pub panel: f32,
    /// Hover ring width.
    pub hover_ring: f32,
    /// Focus ring width.
    pub focus: f32,
    /// Slider knob border width.
    pub slider_knob: f32,
    /// Entry border width.
    pub entry: f32,
}

impl Borders {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_f32(self.panel);
        h.write_f32(self.hover_ring);
        h.write_f32(self.focus);
        h.write_f32(self.slider_knob);
        h.write_f32(self.entry);
    }
}

/// Opacity scale tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opacities {
    /// Opacity applied to unavailable tiles.
    pub unavailable: f32,
}

/// Shadow scale tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    /// Panel drop shadow.
    pub panel: ShadowParams,
}

/// Page transition kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    /// Horizontal slide transition.
    Slide,
    /// Instantaneous swap with no animation.
    None,
}

impl PageKind {
    pub(crate) const fn as_u8(self) -> u8 {
        match self {
            Self::Slide => 1,
            Self::None => 0,
        }
    }
}

/// Animation timing specification.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionTiming {
    /// Analytic spring parameters.
    Spring {
        /// Spring duration in seconds.
        duration: f32,
        /// Spring bounce factor.
        bounce: f32,
    },
    /// Fixed duration in milliseconds.
    Ms(u32),
}

impl MotionTiming {
    pub(crate) fn hash_into(self, h: &mut Fnv1a64) {
        match self {
            Self::Spring { duration, bounce } => {
                h.write_u8(1);
                h.write_f32(duration);
                h.write_f32(bounce);
            }
            Self::Ms(ms) => {
                h.write_u8(0);
                h.write_u32(ms);
            }
        }
    }
}

/// Motion overrides when reduced motion is active.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReducedMotion {
    /// Page transition kind under reduced motion.
    pub page_kind: PageKind,
    /// Surface open timing under reduced motion.
    pub open: MotionTiming,
    /// Surface close timing under reduced motion.
    pub close: MotionTiming,
}

impl ReducedMotion {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u8(self.page_kind.as_u8());
        self.open.hash_into(h);
        self.close.hash_into(h);
    }
}

/// Motion tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// State-change transition duration in milliseconds (`0` = instant).
    pub state_change_ms: u32,
    /// Page transition duration in milliseconds.
    pub page_ms: u32,
    /// Page transition style.
    pub page_kind: PageKind,
    /// Surface open animation.
    pub open: MotionTiming,
    /// Surface close animation.
    pub close: MotionTiming,
    /// Reduced-motion fallback timings.
    pub reduced: ReducedMotion,
}

impl Motion {
    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        h.write_u32(self.state_change_ms);
        h.write_u32(self.page_ms);
        h.write_u8(self.page_kind.as_u8());
        self.open.hash_into(h);
        self.close.hash_into(h);
        self.reduced.hash_into(h);
    }
}

/// Icon theme tokens.
#[derive(Clone, Debug, PartialEq)]
pub struct Icons {
    /// Icon theme name.
    pub theme: String,
    /// Default icon size in px.
    pub size: f32,
}

/// Origin of a loaded theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeSource {
    /// Built-in embedded MoinsTech preset.
    Embedded,
    /// Loaded from a filesystem path.
    File(String),
}

/// Resolved theme mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    /// Dark appearance mode.
    Dark,
    /// Light appearance mode.
    Light,
}

/// Theme metadata header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    /// Stable theme identifier (for example `"moinstech"`).
    pub name: String,
    /// Human-readable display name.
    pub display_name: String,
    /// Theme format version (`2` for current schema).
    pub version: u32,
    /// Resolved mode.
    pub mode: ThemeMode,
    /// Source origin.
    pub source: ThemeSource,
}

/// Complete, immutable, resolved OuroCore theme.
///
/// ```
/// use ouro_theme::{GlassRole, Rgba, moinstech};
///
/// let theme = moinstech();
/// assert_eq!(theme.meta.name, "moinstech");
/// assert_eq!(theme.color.panel, Rgba::new(23, 25, 24, 230));
/// assert_eq!(theme.glass.get(GlassRole::Panel).fallback, theme.color.panel);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// Theme header metadata.
    pub meta: Meta,
    /// Built-in palette entries.
    pub palette: Palette,
    /// 16-colour ANSI terminal table.
    pub ansi: Ansi,
    /// Resolved semantic colours.
    pub color: Colors,
    /// Corner radii.
    pub radius: Radii,
    /// Spacing and paddings.
    pub space: Spacing,
    /// Minimum widget sizes.
    pub size: Sizes,
    /// Typography settings.
    pub typography: Typography,
    /// Border widths.
    pub border: Borders,
    /// Opacity values.
    pub opacity: Opacities,
    /// Drop shadows.
    pub shadow: Shadows,
    /// Motion timings.
    pub motion: Motion,
    /// Per-role glass materials and fallbacks.
    pub glass: GlassSet,
    /// Icon tokens.
    pub icon: Icons,
}

impl Theme {
    /// Deterministic FNV-1a 64-bit fingerprint over all resolved theme tokens.
    #[must_use]
    pub fn fingerprint(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_bytes(&self.non_glass_fingerprint().to_le_bytes());
        h.write_bytes(&self.glass_fingerprint().to_le_bytes());
        h.finish()
    }

    /// Deterministic FNV-1a 64-bit fingerprint over only `glass.*` tokens.
    #[must_use]
    pub fn glass_fingerprint(&self) -> u64 {
        let mut h = Fnv1a64::new();
        self.glass.hash_into(&mut h);
        h.finish()
    }

    /// Deterministic FNV-1a 64-bit fingerprint over all non-glass tokens.
    #[must_use]
    pub fn non_glass_fingerprint(&self) -> u64 {
        let mut h = Fnv1a64::new();
        h.write_str(&self.meta.name);
        h.write_str(&self.meta.display_name);
        h.write_u32(self.meta.version);
        h.write_u8(match self.meta.mode {
            ThemeMode::Dark => 0,
            ThemeMode::Light => 1,
        });
        self.palette.hash_into(&mut h);
        self.ansi.hash_into(&mut h);
        h.write_bytes(&self.color.fingerprint().to_le_bytes());
        self.radius.hash_into(&mut h);
        self.space.hash_into(&mut h);
        self.size.hash_into(&mut h);
        self.typography.hash_into(&mut h);
        self.border.hash_into(&mut h);
        h.write_f32(self.opacity.unavailable);
        self.shadow.panel.hash_into(&mut h);
        self.motion.hash_into(&mut h);
        h.write_str(&self.icon.theme);
        h.write_f32(self.icon.size);
        h.finish()
    }
}
