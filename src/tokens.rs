//! Declarative [`crate::tokens!`] macro, colour tokens, palette and ANSI table.

use crate::color::Rgba;
use crate::error::ColorError;
use crate::fingerprint::Fnv1a64;
use crate::roles::GlassRole;
use ouro_runtime::error::Trace;

pub use crate::scales::{
    Borders, FontWeight, Icons, Meta, Motion, MotionTiming, Opacities, Padding, PageKind, Radii,
    ReducedMotion, Shadows, Sizes, Spacing, Theme, ThemeMode, ThemeSource, Typography,
};

/// Target surface or colour against which a foreground token's contrast is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContrastTarget {
    /// Another semantic colour token.
    Color(ColorToken),
    /// A glass role's material tint (always warn-only).
    Glass(GlassRole),
}

/// Declarative WCAG contrast check specification emitted by [`crate::tokens!`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContrastSpec {
    /// Foreground colour token.
    pub foreground: ColorToken,
    /// Background colour or glass role.
    pub background: ContrastTarget,
    /// Minimum WCAG 2.x contrast ratio.
    pub min_ratio: f32,
    /// If `true`, failures are reported as warnings even under `Enforce`.
    pub warn_only: bool,
}

/// Static metadata for a semantic colour token emitted by [`crate::tokens!`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenMeta {
    /// Dotted token name (for example `"color.text"`).
    pub name: &'static str,
    /// CSS custom property name (for example `"--ouro-color-text"`).
    pub css_var: &'static str,
    /// Built-in MoinsTech default colour reference.
    pub default_ref: &'static str,
    /// Documentation string.
    pub doc: &'static str,
}

/// Declares a semantic colour token table, generating the resolved struct,
/// partial source struct, token enum, metadata table, contrast rules and
/// FNV-1a `fingerprint(&self) -> u64`.
///
/// ```
/// use ouro_theme::{Colors, ColorToken, moinstech};
///
/// let theme = moinstech();
/// assert_eq!(Colors::META.len(), ColorToken::ALL.len());
/// assert_ne!(theme.color.fingerprint(), 0);
/// ```
#[macro_export]
macro_rules! tokens {
    (
        colors $struct_name:ident (source = $source_name:ident, token = $token_enum:ident) {
            $(
                #[doc = $doc:literal]
                $field:ident ($variant:ident) = $default_ref:literal
                    $(, contrast_against($($contrast_spec:tt)+))?;
            )+
        }
    ) => {
        /// Resolved semantic colour tokens.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct $struct_name {
            $(
                #[doc = $doc]
                pub $field: $crate::color::Rgba,
            )+
        }

        /// Partial source semantic colour references (one-level palette refs or `"transparent"`).
        #[derive(Clone, Debug, Default, PartialEq, Eq)]
        pub struct $source_name {
            $(
                #[doc = $doc]
                pub $field: Option<String>,
            )+
        }

        /// Enumeration of every semantic colour token.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $token_enum {
            $(
                #[doc = $doc]
                $variant,
            )+
        }

        impl $token_enum {
            /// Every semantic colour token in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            /// Bare key name inside `[color]`.
            #[must_use]
            pub const fn key_name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($field),)+
                }
            }

            /// Dotted token path (`color.<key>`).
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!("color.", stringify!($field)),)+
                }
            }

            /// Looks up a token by bare key name (`text`) or dotted path (`color.text`).
            #[must_use]
            pub fn from_name(s: &str) -> Option<Self> {
                let key = s.strip_prefix("color.").unwrap_or(s);
                match key {
                    $(stringify!($field) => Some(Self::$variant),)+
                    _ => None,
                }
            }

            /// Reads this token's resolved [`Rgba`] from `colors`.
            #[must_use]
            pub const fn get(self, colors: &$struct_name) -> $crate::color::Rgba {
                match self {
                    $(Self::$variant => colors.$field,)+
                }
            }

            /// Sets this token's resolved [`Rgba`] inside `colors`.
            pub const fn set(self, colors: &mut $struct_name, value: $crate::color::Rgba) {
                match self {
                    $(Self::$variant => colors.$field = value,)+
                }
            }
        }

        impl $struct_name {
            /// Static metadata for every declared colour token.
            pub const META: &'static [$crate::tokens::TokenMeta] = &[
                $(
                    $crate::tokens::TokenMeta {
                        name: concat!("color.", stringify!($field)),
                        css_var: concat!("--ouro-color-", stringify!($field)),
                        default_ref: $default_ref,
                        doc: $doc,
                    },
                )+
            ];

            /// Declared contrast pairs for this token table.
            pub const CONTRAST_RULES: &'static [$crate::tokens::ContrastSpec] = &[
                $(
                    $(
                        $crate::tokens!(@contrast_rule $token_enum::$variant, $($contrast_spec)+),
                    )?
                )+
            ];

            /// Deterministic FNV-1a 64-bit fingerprint over every resolved colour channel.
            #[must_use]
            pub fn fingerprint(&self) -> u64 {
                let mut h = $crate::__private::fnv1a_init();
                $(
                    h = $crate::__private::fnv1a_bytes(
                        h,
                        &[self.$field.r, self.$field.g, self.$field.b, self.$field.a],
                    );
                )+
                h
            }

            /// Zeroed placeholder used during theme construction.
            #[must_use]
            pub const fn zeroed() -> Self {
                Self {
                    $($field: $crate::color::Rgba::TRANSPARENT,)+
                }
            }
        }
    };
    (@contrast_rule $fg:path, glass($role:ident), $ratio:literal, warn_only) => {
        $crate::tokens::ContrastSpec {
            foreground: $fg,
            background: $crate::tokens::ContrastTarget::Glass($crate::tokens!(@glass_role $role)),
            min_ratio: $ratio,
            warn_only: true,
        }
    };
    (@contrast_rule $fg:path, $bg_variant:ident, $ratio:literal) => {
        $crate::tokens::ContrastSpec {
            foreground: $fg,
            background: $crate::tokens::ContrastTarget::Color(ColorToken::$bg_variant),
            min_ratio: $ratio,
            warn_only: false,
        }
    };
    (@glass_role bar) => { $crate::roles::GlassRole::Bar };
    (@glass_role pill) => { $crate::roles::GlassRole::Pill };
    (@glass_role panel) => { $crate::roles::GlassRole::Panel };
    (@glass_role tile) => { $crate::roles::GlassRole::Tile };
    (@glass_role popup) => { $crate::roles::GlassRole::Popup };
    (@glass_role tooltip) => { $crate::roles::GlassRole::Tooltip };
    (@glass_role osd) => { $crate::roles::GlassRole::Osd };
    (@glass_role knob) => { $crate::roles::GlassRole::Knob };
}

tokens! {
    colors Colors (source = ColorsSource, token = ColorToken) {
        /// Primary text colour.
        text (Text) = "canvas", contrast_against(Panel, 4.5);
        /// Secondary / muted text colour.
        text_muted (TextMuted) = "canvas / 0.62", contrast_against(Panel, 4.5);
        /// Text drawn over accent surfaces.
        text_on_accent (TextOnAccent) = "ink", contrast_against(TileActive, 4.5);
        /// Primary text drawn over the glass status bar (warn-only).
        bar_text (BarText) = "canvas", contrast_against(glass(bar), 4.5, warn_only);
        /// Secondary text drawn over the glass status bar (warn-only).
        bar_text_muted (BarTextMuted) = "canvas / 0.62", contrast_against(glass(bar), 4.5, warn_only);
        /// Status label highlight colour.
        status (Status) = "accent";
        /// List badge highlight colour.
        badge (Badge) = "accent";
        /// Solid/tinted panel background (`ink / 0.90` per E38).
        panel (Panel) = "ink / 0.90";
        /// Panel outer border colour.
        panel_border (PanelBorder) = "divider / 0.18";
        /// Standard button/row hover fill.
        hover (Hover) = "canvas / 0.14";
        /// Standard hover inset ring colour.
        hover_ring (HoverRing) = "divider / 0.22";
        /// Button active/pressed fill.
        pressed (Pressed) = "canvas / 0.22";
        /// Pin chip background.
        chip (Chip) = "raised";
        /// Active/pinned chip background.
        chip_active (ChipActive) = "accent";
        /// Inactive tile background.
        tile (Tile) = "raised";
        /// Tile icon circle background.
        tile_icon (TileIcon) = "surface";
        /// Active tile background.
        tile_active (TileActive) = "accent";
        /// Tile icon circle background when the tile is active.
        tile_icon_on_accent (TileIconOnAccent) = "ink / 0.12";
        /// Hover fill on an active accent tile.
        hover_on_accent (HoverOnAccent) = "ink / 0.10";
        /// Hover inset ring on an active accent tile.
        hover_ring_on_accent (HoverRingOnAccent) = "ink / 0.22";
        /// Card surface background.
        card (Card) = "surface";
        /// Keyboard focus inset ring colour.
        focus_ring (FocusRing) = "accent";
        /// Slider trough background.
        slider_track (SliderTrack) = "raised";
        /// Slider active fill.
        slider_fill (SliderFill) = "canvas";
        /// Slider active fill when muted.
        slider_fill_muted (SliderFillMuted) = "canvas / 0.3";
        /// Slider knob fill.
        slider_knob (SliderKnob) = "canvas";
        /// Slider knob border.
        slider_knob_border (SliderKnobBorder) = "ink";
        /// Slider knob hover fill.
        slider_knob_hover (SliderKnobHover) = "accent";
        /// Active icon toggle background.
        toggle_on (ToggleOn) = "accent";
        /// Selected/current list row background.
        row_current (RowCurrent) = "accent / 0.16";
        /// Selected/current list row inset ring.
        row_current_ring (RowCurrentRing) = "accent / 0.5";
        /// List separator line colour.
        separator (Separator) = "divider / 0.15";
        /// Text entry background.
        entry (Entry) = "raised";
        /// Text entry border.
        entry_border (EntryBorder) = "divider";
        /// Text entry focused border.
        entry_border_focus (EntryBorderFocus) = "accent";
        /// Primary accent button background.
        button_accent (ButtonAccent) = "accent";
        /// Primary accent button hover background.
        button_accent_hover (ButtonAccentHover) = "accent_hover";
        /// Switch track off background.
        switch_track (SwitchTrack) = "raised";
        /// Switch track on background.
        switch_track_on (SwitchTrackOn) = "accent";
        /// Switch knob off fill.
        switch_knob (SwitchKnob) = "canvas";
        /// Switch knob on fill.
        switch_knob_on (SwitchKnobOn) = "ink";
        /// Scrollbar thumb fill.
        scrollbar (Scrollbar) = "canvas / 0.25";
    }
}

/// Built-in 11-entry theme palette (literal colours only).
///
/// ```
/// use ouro_theme::{Rgba, moinstech};
///
/// let theme = moinstech();
/// assert_eq!(theme.palette.lookup("ink"), Some(Rgba::hex(0x171918)));
/// assert_eq!(
///     theme.palette.resolve_ref("ink / 0.90", &[]).ok(),
///     Some(Rgba::new(23, 25, 24, 230))
/// );
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Base dark ink.
    pub ink: Rgba,
    /// Base light canvas.
    pub canvas: Rgba,
    /// Secondary muted grey-green.
    pub secondary: Rgba,
    /// Divider neutral.
    pub divider: Rgba,
    /// Primary brand accent.
    pub accent: Rgba,
    /// Hover shade of brand accent.
    pub accent_hover: Rgba,
    /// Warning amber.
    pub warning: Rgba,
    /// Danger coral.
    pub danger: Rgba,
    /// Recessed card surface.
    pub surface: Rgba,
    /// Raised interactive surface.
    pub raised: Rgba,
    /// Drop-shadow black.
    pub shadow: Rgba,
}

impl Palette {
    /// Built-in MoinsTech default palette.
    pub const MOINSTECH: Self = Self {
        ink: Rgba::hex(0x171918),
        canvas: Rgba::hex(0xFAF9F6),
        secondary: Rgba::hex(0x505450),
        divider: Rgba::hex(0xD9DAD4),
        accent: Rgba::hex(0xFFDD00),
        accent_hover: Rgba::hex(0xFFE84D),
        warning: Rgba::hex(0xFFC24D),
        danger: Rgba::hex(0xFF9E9E),
        surface: Rgba::hex(0x211F1B),
        raised: Rgba::hex(0x33312D),
        shadow: Rgba::hex(0x000000),
    };

    /// Looks up a built-in palette entry by name.
    #[must_use]
    pub fn lookup(&self, name: &str) -> Option<Rgba> {
        match name {
            "ink" => Some(self.ink),
            "canvas" => Some(self.canvas),
            "secondary" => Some(self.secondary),
            "divider" => Some(self.divider),
            "accent" => Some(self.accent),
            "accent_hover" => Some(self.accent_hover),
            "warning" => Some(self.warning),
            "danger" => Some(self.danger),
            "surface" => Some(self.surface),
            "raised" => Some(self.raised),
            "shadow" => Some(self.shadow),
            _ => None,
        }
    }

    pub(crate) fn set_builtin(&mut self, name: &str, value: Rgba) -> bool {
        match name {
            "ink" => self.ink = value,
            "canvas" => self.canvas = value,
            "secondary" => self.secondary = value,
            "divider" => self.divider = value,
            "accent" => self.accent = value,
            "accent_hover" => self.accent_hover = value,
            "warning" => self.warning = value,
            "danger" => self.danger = value,
            "surface" => self.surface = value,
            "raised" => self.raised = value,
            "shadow" => self.shadow = value,
            _ => return false,
        }
        true
    }

    /// Resolves a semantic colour reference (`"transparent"`, `"<entry>"`, or `"<entry> / <alpha>"`).
    ///
    /// One-level lookup only: cycles cannot exist by construction.
    pub fn resolve_ref(&self, spec: &str, custom: &[(Box<str>, Rgba)]) -> Result<Rgba, ColorError> {
        let trimmed = spec.trim();
        if trimmed == "transparent" {
            return Ok(Rgba::TRANSPARENT);
        }
        if let Some((base_raw, alpha_raw)) = trimmed.split_once('/') {
            let base_name = base_raw.trim();
            let base = self.lookup_with_custom(base_name, custom)?;
            let alpha_str = alpha_raw.trim();
            let alpha_offset = spec.find('/').map_or(0, |slash| {
                slash + 1 + (alpha_raw.len() - alpha_raw.trim_start().len())
            });
            let alpha = match alpha_str.parse::<f32>() {
                Ok(a) if a.is_finite() => a,
                _ => {
                    return Err(ColorError::InvalidAlpha {
                        input: spec.to_owned(),
                        offset: alpha_offset,
                        trace: Trace::capture(),
                    });
                }
            };
            Ok(base.with_alpha(alpha))
        } else {
            self.lookup_with_custom(trimmed, custom)
        }
    }

    /// Resolves either a literal hex colour (`#...`) or a palette reference (used by ANSI and glass).
    pub(crate) fn resolve_literal_or_ref(
        &self,
        spec: &str,
        custom: &[(Box<str>, Rgba)],
    ) -> Result<Rgba, ColorError> {
        let trimmed = spec.trim();
        if trimmed.starts_with('#') {
            Rgba::parse(trimmed)
        } else {
            self.resolve_ref(trimmed, custom)
        }
    }

    fn lookup_with_custom(
        &self,
        name: &str,
        custom: &[(Box<str>, Rgba)],
    ) -> Result<Rgba, ColorError> {
        if let Some(c) = self.lookup(name) {
            return Ok(c);
        }
        if let Ok(idx) = custom.binary_search_by(|(k, _)| k.as_ref().cmp(name))
            && let Some((_, c)) = custom.get(idx)
        {
            return Ok(*c);
        }
        Err(ColorError::UnknownPaletteRef {
            name: name.to_owned(),
            trace: Trace::capture(),
        })
    }

    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        for c in [
            self.ink,
            self.canvas,
            self.secondary,
            self.divider,
            self.accent,
            self.accent_hover,
            self.warning,
            self.danger,
            self.surface,
            self.raised,
            self.shadow,
        ] {
            h.write_rgba(c);
        }
    }
}

/// 16-colour ANSI terminal palette (`color0..color15`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ansi {
    /// ANSI colours 0 through 15.
    pub colors: [Rgba; 16],
}

impl Ansi {
    /// Returns the ANSI colour at `index` (`0..16`).
    #[must_use]
    pub fn get(&self, index: usize) -> Option<Rgba> {
        self.colors.get(index).copied()
    }

    /// Returns the 16-colour array reference.
    #[must_use]
    pub const fn as_array(&self) -> &[Rgba; 16] {
        &self.colors
    }

    pub(crate) fn hash_into(&self, h: &mut Fnv1a64) {
        for c in self.colors {
            h.write_rgba(c);
        }
    }
}
