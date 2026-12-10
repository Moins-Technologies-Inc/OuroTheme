//! System appearance value types supplied by `ouro_ipc::portal`.

/// System appearance reported by `org.freedesktop.portal.Settings`.
///
/// ```
/// use ouro_theme::{ColorScheme, Contrast, SystemAppearance};
///
/// let app = SystemAppearance {
///     color_scheme: ColorScheme::from_portal(1),
///     contrast: Contrast::from_portal(0),
/// };
/// assert_eq!(app.color_scheme, ColorScheme::Dark);
/// assert_eq!(app.contrast, Contrast::Normal);
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct SystemAppearance {
    /// Preferred colour scheme.
    pub color_scheme: ColorScheme,
    /// Preferred contrast level.
    pub contrast: Contrast,
}

/// Portal `org.freedesktop.appearance` `color-scheme` value.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ColorScheme {
    /// Portal value `0` (or any unrecognised value).
    #[default]
    NoPreference,
    /// Portal value `1`.
    Dark,
    /// Portal value `2`.
    Light,
}

impl ColorScheme {
    /// Decodes a portal `color-scheme` `u32` (`0` = `NoPreference`, `1` = `Dark`, `2` = `Light`).
    ///
    /// Unknown portal values map to [`Self::NoPreference`].
    ///
    /// ```
    /// use ouro_theme::ColorScheme;
    ///
    /// assert_eq!(ColorScheme::from_portal(2), ColorScheme::Light);
    /// assert_eq!(ColorScheme::from_portal(7), ColorScheme::NoPreference);
    /// ```
    #[must_use]
    pub const fn from_portal(value: u32) -> Self {
        match value {
            1 => Self::Dark,
            2 => Self::Light,
            _ => Self::NoPreference,
        }
    }
}

/// Portal `org.freedesktop.appearance` `contrast` value.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Contrast {
    /// Portal value `0` (or any unrecognised value).
    #[default]
    Normal,
    /// Portal value `1`.
    High,
}

impl Contrast {
    /// Decodes a portal `contrast` `u32` (`1` = `High`, anything else = `Normal`).
    ///
    /// ```
    /// use ouro_theme::Contrast;
    ///
    /// assert_eq!(Contrast::from_portal(1), Contrast::High);
    /// assert_eq!(Contrast::from_portal(0), Contrast::Normal);
    /// ```
    #[must_use]
    pub const fn from_portal(value: u32) -> Self {
        match value {
            1 => Self::High,
            _ => Self::Normal,
        }
    }
}
