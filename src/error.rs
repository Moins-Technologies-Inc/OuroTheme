//! Typed error and warning types for `ouro-theme`.

use core::fmt;
use ouro_runtime::error::Trace;
use thiserror::Error;

/// One-indexed line and column inside a theme TOML document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceLocation {
    /// 1-indexed line number.
    pub line: usize,
    /// 1-indexed column number.
    pub col: usize,
}

impl fmt::Display for SourceLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// Failure parsing a colour literal or colour reference.
#[derive(Debug, Error)]
pub enum ColorError {
    /// Hex colour literal did not begin with `#`.
    #[error("colour literal '{input}' must start with '#'")]
    MissingHash {
        /// Original input string.
        input: String,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Hex colour literal had an unsupported digit count.
    #[error("colour literal '{input}' has invalid length {len} (expected 3, 4, 6 or 8 hex digits)")]
    InvalidLength {
        /// Original input string.
        input: String,
        /// Number of bytes after `#`.
        len: usize,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Non-hex byte at a known byte offset.
    #[error("colour literal '{input}' has invalid hex byte 0x{byte:02x} at byte offset {offset}")]
    InvalidHexDigit {
        /// Original input string.
        input: String,
        /// 0-indexed byte offset within `input`.
        offset: usize,
        /// Offending byte value.
        byte: u8,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Alpha suffix after `/` could not be parsed as a finite number.
    #[error("colour reference '{input}' has invalid alpha at byte offset {offset}")]
    InvalidAlpha {
        /// Original input string.
        input: String,
        /// 0-indexed byte offset within `input`.
        offset: usize,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Semantic token referenced an unknown palette entry.
    #[error("unknown palette entry '{name}'")]
    UnknownPaletteRef {
        /// Referenced palette name.
        name: String,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
}

impl ColorError {
    /// Returns the captured creation-site [`Trace`].
    #[must_use]
    pub fn trace(&self) -> &Trace {
        match self {
            Self::MissingHash { trace, .. }
            | Self::InvalidLength { trace, .. }
            | Self::InvalidHexDigit { trace, .. }
            | Self::InvalidAlpha { trace, .. }
            | Self::UnknownPaletteRef { trace, .. } => trace,
        }
    }
}

/// Failure loading, resolving or validating a theme.
#[derive(Debug, Error)]
pub enum ThemeError {
    /// Syntactic TOML parse failure.
    #[error("theme parse error: {message}")]
    Parse {
        /// Description of the parse failure.
        message: String,
        /// Location if known.
        location: Option<SourceLocation>,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Colour parsing or reference failure on a specific token.
    #[error("invalid colour for token '{token}': {source}")]
    InvalidColor {
        /// Dotted token name (for example `color.text`).
        token: String,
        /// Location if known.
        location: Option<SourceLocation>,
        /// Underlying colour error.
        #[source]
        source: ColorError,
    },
    /// Invalid scalar, rule or structural value on a token.
    #[error("invalid value for token '{token}': {message}")]
    InvalidValue {
        /// Dotted token name.
        token: String,
        /// Reason the value was rejected.
        message: String,
        /// Location if known.
        location: Option<SourceLocation>,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Non-glass contrast check failed under [`crate::ContrastCheckMode::Enforce`].
    #[error(
        "contrast violation for '{foreground}' on '{background}': {ratio:.2}:1 (< {required:.2}:1)"
    )]
    ContrastViolation {
        /// Foreground colour token name.
        foreground: String,
        /// Background colour token name.
        background: String,
        /// Measured worst-case WCAG contrast ratio.
        ratio: f32,
        /// Minimum required WCAG contrast ratio.
        required: f32,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// In-memory theme format migration failed.
    #[error("cannot migrate theme '{name}' v{from}->v{to}: {message}")]
    Migration {
        /// Theme name.
        name: String,
        /// Source format version.
        from: u32,
        /// Target format version.
        to: u32,
        /// Failure detail.
        message: String,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Underlying `ouro-config` store error.
    #[error("config store error: {source}")]
    Config {
        /// Underlying config error.
        #[source]
        source: Box<ouro_config::ConfigError>,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Theme file I/O failure.
    #[error("cannot read '{path}': {message}")]
    Io {
        /// Theme file path.
        path: String,
        /// Failure detail.
        message: String,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Embedded fallback theme could not be parsed (build-time bug).
    #[error("embedded MoinsTech theme failed to parse: {message}")]
    EmbeddedThemeInvalid {
        /// Description of the failure.
        message: String,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
}

impl ThemeError {
    /// Returns the captured creation-site [`Trace`].
    #[must_use]
    pub fn trace(&self) -> &Trace {
        match self {
            Self::Parse { trace, .. }
            | Self::InvalidValue { trace, .. }
            | Self::ContrastViolation { trace, .. }
            | Self::Migration { trace, .. }
            | Self::Config { trace, .. }
            | Self::Io { trace, .. }
            | Self::EmbeddedThemeInvalid { trace, .. } => trace,
            Self::InvalidColor { source, .. } => source.trace(),
        }
    }

    /// Returns the source location attached to this error, if any.
    #[must_use]
    pub const fn location(&self) -> Option<SourceLocation> {
        match self {
            Self::Parse { location, .. }
            | Self::InvalidColor { location, .. }
            | Self::InvalidValue { location, .. } => *location,
            Self::ContrastViolation { .. }
            | Self::Migration { .. }
            | Self::Config { .. }
            | Self::Io { .. }
            | Self::EmbeddedThemeInvalid { .. } => None,
        }
    }

    /// Returns the dotted token name associated with this error, if any.
    #[must_use]
    pub fn token(&self) -> Option<&str> {
        match self {
            Self::InvalidColor { token, .. } | Self::InvalidValue { token, .. } => Some(token),
            Self::ContrastViolation { foreground, .. } => Some(foreground),
            Self::Migration { .. } => Some("theme.version"),
            Self::Parse { .. }
            | Self::Config { .. }
            | Self::Io { .. }
            | Self::EmbeddedThemeInvalid { .. } => None,
        }
    }
}

/// Classification of a non-fatal theme loading or validation warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarningKind {
    /// Semantic token referenced an unknown palette entry and fell back.
    UnknownPaletteRef,
    /// Alpha or scale was clamped into its valid range.
    ClampedValue,
    /// Glass field was invalid and inherited from `base`.
    InvalidGlassField,
    /// Unknown token key encountered in a theme table or override.
    UnknownToken,
    /// Declared contrast pair fell below its target ratio.
    ContrastBelowThreshold,
    /// Theme format version is newer than this binary supports.
    NewerFormatVersion,
    /// Token was converted by an in-memory format migration (`1 -> 2`).
    MigratedToken,
    /// In-memory theme format migration failed (theme rejected).
    MigrationFailed,
    /// Requested theme name was not found in the search path.
    ThemeNotFound,
    /// Theme file could not be read from disk.
    ThemeUnreadable,
    /// Theme file failed to parse or validate (theme rejected).
    ParseFailed,
    /// CSS export target exists without the generated header and was not overwritten (owner D5).
    ForeignExportTarget,
    /// CSS export failed to write to disk (theme keeps running; retried on next change).
    ExportFailed,
}

/// Non-fatal diagnostic emitted during theme resolution or validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeWarning {
    /// Warning category.
    pub kind: WarningKind,
    /// Affected token path.
    pub token: String,
    /// Human-readable message (includes `<path>:<line>:<col>` when from a file).
    pub message: String,
    /// Optional 1-indexed line/column location.
    pub location: Option<SourceLocation>,
    /// Whether this diagnostic is permanently warn-only (for example glass contrast pairs).
    pub warn_only: bool,
}

/// Failure parsing a role name via [`core::str::FromStr`].
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("unknown {enum_name} '{input}'")]
pub struct UnknownRole {
    /// Name of the role enum.
    pub enum_name: &'static str,
    /// Unrecognised input string.
    pub input: String,
}
