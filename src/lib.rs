#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

//! Design tokens, roles, glass materials, colour maths, config-backed hot reload
//! and embedded MoinsTech theme data for OuroCore (`CORE-004`).

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("ouro-theme targets x86_64-unknown-linux-gnu only");

pub mod appearance;
pub mod cli;
pub mod color;
pub mod config;
mod contrast;
pub mod error;
pub mod export;
mod fallback;
mod file_read;
pub(crate) mod fingerprint;
pub mod glass;
mod migrate;
pub mod roles;
mod scales;
pub mod store;
mod theme_dump;
pub mod theme_file;
mod theme_parse;
pub mod tokens;

#[doc(hidden)]
pub mod __private {
    #[cfg(feature = "schema")]
    pub use ouro_config::__private::schemars;
    pub use ouro_config::{KeyEnum, NonSecret};
    pub use serde;

    #[must_use]
    pub fn fnv1a_init() -> u64 {
        0xcbf2_9ce4_8422_2325
    }

    #[must_use]
    pub fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash
    }
}

pub use appearance::{ColorScheme, Contrast, SystemAppearance};
pub use color::Rgba;
pub use config::{CssDialect, ThemeConfig, ThemeExportConfig, ThemeModeConfig, ThemeOverrides};
pub use contrast::{ContrastCheckMode, ContrastReport};
pub use error::{ColorError, SourceLocation, ThemeError, ThemeWarning, UnknownRole, WarningKind};
pub use export::{
    ExportAlert, ExportError, ExportOutcome, GENERATED_HEADER_PREFIX, GENERATED_HEADER_SUFFIX,
    GeneratedHeader, ansi, export_css_file, format_generated_header, parse_generated_header,
    terminal_rgb, write_css,
};
pub use glass::{
    BaseMaterial, DepthRule, GlassParams, GlassSet, Radius, ShadowParams, Tone, ToneRef,
};
pub use roles::{GlassRole, SurfaceRole};
pub use store::{ThemeInfo, ThemeReload, ThemeStore, ThemeStoreStats};
pub use theme_file::{
    LoadOutcome, MOINSTECH_TOML, ResolveOptions, dump_resolved_toml, load_toml_str,
    load_toml_with_options, load_toml_with_override, moinstech,
};
pub use tokens::{
    Ansi, Borders, ColorToken, Colors, ColorsSource, ContrastSpec, ContrastTarget, FontWeight,
    Icons, Meta, Motion, MotionTiming, Opacities, Padding, PageKind, Palette, Radii, ReducedMotion,
    Shadows, Sizes, Spacing, Theme, ThemeMode, ThemeSource, TokenMeta, Typography,
};
