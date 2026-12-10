//! Deterministic CSS (`gtk4`/`gtk3`), terminal RGB and 16-colour ANSI exports,
//! plus D5 safe atomic file export via `ouro_config::fs` (`CORE-004` Slice 3).

pub mod css;
pub mod safe_write;

use crate::color::Rgba;
use crate::tokens::{ColorToken, Theme};

pub use css::{
    GENERATED_HEADER_PREFIX, GENERATED_HEADER_SUFFIX, GeneratedHeader, format_generated_header,
    parse_generated_header, write_css,
};
pub use safe_write::{ExportAlert, ExportError, ExportOutcome, export_css_file};

/// Returns the 24-bit sRGB tuple `(r, g, b)` for a semantic colour token
/// (for example `ratatui::style::Color::Rgb` in OuroManagement TUI).
///
/// ```
/// use ouro_theme::{ColorToken, moinstech, terminal_rgb};
///
/// let theme = moinstech();
/// assert_eq!(terminal_rgb(&theme, ColorToken::Text), (0xFA, 0xF9, 0xF6));
/// assert_eq!(terminal_rgb(&theme, ColorToken::Status), (0xFF, 0xDD, 0x00));
/// ```
#[must_use]
pub const fn terminal_rgb(theme: &Theme, token: ColorToken) -> (u8, u8, u8) {
    let c = token.get(&theme.color);
    (c.r, c.g, c.b)
}

/// Returns the 16-colour ANSI terminal palette (`color0..color15`).
///
/// ```
/// use ouro_theme::{Rgba, ansi, moinstech};
///
/// let theme = moinstech();
/// let table = ansi(&theme);
/// assert_eq!(table[0], Rgba::hex(0x171918));
/// assert_eq!(table[15], Rgba::hex(0xFAF9F6));
/// ```
#[must_use]
pub const fn ansi(theme: &Theme) -> &[Rgba; 16] {
    theme.ansi.as_array()
}
