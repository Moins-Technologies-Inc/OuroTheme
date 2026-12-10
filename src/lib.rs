#![forbid(unsafe_code)]
#![doc(test(attr(forbid(unsafe_code))))]

//! Design tokens, roles, glass materials, colour maths and embedded MoinsTech
//! theme data for OuroCore (`CORE-004`).

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("ouro-theme targets x86_64-unknown-linux-gnu only");

pub mod appearance;
pub mod color;
pub mod error;
pub(crate) mod fingerprint;
pub mod glass;
pub mod roles;
mod scales;
mod theme_dump;
pub mod theme_file;
mod theme_parse;
pub mod tokens;

#[doc(hidden)]
pub mod __private {
    pub use ouro_config::KeyEnum;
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
pub use error::{ColorError, SourceLocation, ThemeError, ThemeWarning, UnknownRole, WarningKind};
pub use glass::{
    BaseMaterial, DepthRule, GlassParams, GlassSet, Radius, ShadowParams, Tone, ToneRef,
};
pub use roles::{GlassRole, SurfaceRole};
pub use theme_file::{
    ContrastCheckMode, ContrastReport, LoadOutcome, MOINSTECH_TOML, dump_resolved_toml,
    load_toml_str, load_toml_with_override, moinstech,
};
pub use tokens::{
    Ansi, Borders, ColorToken, Colors, ColorsSource, ContrastSpec, ContrastTarget, FontWeight,
    Icons, Meta, Motion, MotionTiming, Opacities, Padding, PageKind, Palette, Radii, ReducedMotion,
    Shadows, Sizes, Spacing, Theme, ThemeMode, ThemeSource, TokenMeta, Typography,
};
