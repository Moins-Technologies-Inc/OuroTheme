//! Config-backed [`ThemeStore`] with XDG/system search paths, hot-reload via
//! `ouro_config::Store::watch_extra`, `glass_only` change classification, and
//! last-known-good `Arc<Theme>` retention.

use crate::appearance::SystemAppearance;
use crate::config::{CssDialect, ThemeConfig, ThemeModeConfig};
use crate::error::{SourceLocation, ThemeError, ThemeWarning, WarningKind};
use crate::export::{ExportAlert, ExportOutcome, export_css_file};
use crate::theme_file::{
    MOINSTECH_TOML, ResolveOptions, load_spanned_document, load_toml_with_options, moinstech,
};
use crate::tokens::{Theme, ThemeMode, ThemeSource};
use ouro_config::{ConfigError, Store, TomlFileError, WatchTag};
use ouro_runtime::error::Trace;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use toml_edit::Item;

/// Maximum theme file size accepted by `ouro_config::toml::parse_file` (1 MiB).
const MAX_THEME_FILE_BYTES: u64 = 1024 * 1024;

/// Result of calling [`ThemeStore::reload`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeReload {
    /// Resolved theme fingerprint did not change; previous `Arc<Theme>` was kept.
    Unchanged,
    /// A new `Arc<Theme>` was installed.
    ///
    /// When `glass_only` is `true`, only `glass.*` tokens changed so consumers
    /// can update shader uniforms without rebuilding layouts or pipelines.
    Changed {
        /// `true` iff only `glass.*` tokens changed since the previous theme.
        glass_only: bool,
    },
    /// Candidate theme or override failed validation; previous `Arc<Theme>` was retained.
    Rejected(Vec<ThemeWarning>),
}

/// Summary entry returned by [`ThemeStore::list`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeInfo {
    /// Stable theme identifier (file stem / `[theme].name`).
    pub name: String,
    /// Human-readable display name.
    pub display_name: String,
    /// File path or embedded preset origin.
    pub source: ThemeSource,
    /// Modes declared by the theme.
    pub modes: Vec<ThemeMode>,
}

/// Diagnostic counters tracked by [`ThemeStore`] (`CORE-004` section 7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThemeStoreStats {
    /// Number of successful [`ThemeStore::reload`] calls that produced a change (`theme.reloads`).
    pub reloads: u64,
    /// Number of rejected [`ThemeStore::reload`] attempts (`theme.rejected`).
    pub rejected: u64,
    /// Number of [`ThemeStore::reload`] calls where [`SystemAppearance`] changed (`theme.system_changes`).
    pub system_changes: u64,
}

/// Live theme store holding the active immutable `Arc<Theme>`, search paths and fingerprints.
///
/// ```
/// use ouro_config::{ConfigDirs, OpenOptions, Registry, Store};
/// use ouro_theme::{SystemAppearance, ThemeConfig, ThemeStore};
///
/// let registry = Registry::builder().with::<ThemeConfig>().build()?;
/// let opts = OpenOptions::user(
///     ouro_config::app_name!("theme-doc"),
///     ConfigDirs::under(std::path::Path::new("/nonexistent/ouro-theme-doc")),
/// );
/// let (cfg, _) = Store::open(&opts, &registry)?;
/// let (store, _warnings) = ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), Vec::new())?;
/// assert_eq!(store.current().meta.name, "moinstech");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug)]
pub struct ThemeStore {
    current: Arc<Theme>,
    search_dirs: Vec<PathBuf>,
    last_fingerprint: u64,
    last_glass_fingerprint: u64,
    last_non_glass_fingerprint: u64,
    last_system: SystemAppearance,
    last_export_path: String,
    last_export_dialect: CssDialect,
    last_export_outcome: Option<ExportOutcome>,
    last_export_warnings: Vec<ThemeWarning>,
    export_alerts: Vec<ExportAlert>,
    stats: ThemeStoreStats,
}

impl ThemeStore {
    /// Default [`WatchTag`] used when registering theme files with `ouro_config::Store::watch_extra`.
    pub const WATCH_TAG: &'static str = "theme";

    /// Opens a [`ThemeStore`] using the standard XDG and system search paths:
    /// `$XDG_CONFIG_HOME/ouro/themes` (or `$HOME/.config/ouro/themes`) before `/usr/share/ouro/themes`,
    /// with the embedded MoinsTech preset as final fallback.
    pub fn open(
        cfg: &Store,
        system: SystemAppearance,
    ) -> Result<(Self, Vec<ThemeWarning>), ThemeError> {
        Self::open_with_dirs(cfg, system, default_search_dirs())
    }

    /// Opens a [`ThemeStore`] using explicit `search_dirs` (highest precedence first).
    ///
    /// If the configured theme is missing or invalid on startup, this falls back to the
    /// embedded MoinsTech theme and reports diagnostics in the returned warning list.
    pub fn open_with_dirs(
        cfg: &Store,
        system: SystemAppearance,
        search_dirs: Vec<PathBuf>,
    ) -> Result<(Self, Vec<ThemeWarning>), ThemeError> {
        let theme_cfg = read_theme_config(cfg)?;
        let started = Instant::now();
        let (theme, mut warnings) = match load_candidate(&search_dirs, &theme_cfg, system) {
            Ok((t, w)) => (t, w),
            Err(mut rej_warnings) => {
                let fallback_opts = ResolveOptions {
                    mode: *theme_cfg.mode(),
                    system,
                    follow_high_contrast: *theme_cfg.follow_high_contrast(),
                    font_scale: *theme_cfg.font_scale(),
                    spacing_scale: *theme_cfg.spacing_scale(),
                    contrast_check: *theme_cfg.contrast_check(),
                    overrides: None,
                };
                let fb_theme =
                    load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &fallback_opts)
                        .map_or_else(|_| moinstech(), |o| o.theme);
                if rej_warnings.is_empty() {
                    rej_warnings.push(ThemeWarning {
                        kind: WarningKind::ThemeNotFound,
                        token: String::from("theme.name"),
                        message: format!("theme '{}' not found; using moinstech", theme_cfg.name()),
                        location: None,
                        warn_only: true,
                    });
                }
                (fb_theme, rej_warnings)
            }
        };

        let fp = theme.fingerprint();
        let glass_fp = theme.glass_fingerprint();
        let non_glass_fp = theme.non_glass_fingerprint();
        let duration_us = started.elapsed().as_micros();
        log_theme_loaded(&theme, &theme_cfg, fp, duration_us);

        let export_path = theme_cfg.export().css().to_owned();
        let export_dialect = *theme_cfg.export().css_dialect();
        let mut store = Self {
            current: Arc::new(theme),
            search_dirs,
            last_fingerprint: fp,
            last_glass_fingerprint: glass_fp,
            last_non_glass_fingerprint: non_glass_fp,
            last_system: system,
            last_export_path: export_path.clone(),
            last_export_dialect: export_dialect,
            last_export_outcome: None,
            last_export_warnings: Vec::new(),
            export_alerts: Vec::new(),
            stats: ThemeStoreStats::default(),
        };
        if !export_path.is_empty() {
            store.run_auto_export(Path::new(&export_path), export_dialect);
            warnings.extend(store.last_export_warnings.iter().cloned());
        }
        Ok((store, warnings))
    }

    /// Registers all configured theme search directories with [`Store::watch_extra`]
    /// using [`Self::WATCH_TAG`].
    pub fn register_watches(&self, cfg: &mut Store) -> Result<(), ConfigError> {
        let tag = WatchTag::new(Self::WATCH_TAG);
        for dir in &self.search_dirs {
            cfg.watch_extra(dir, tag.clone())?;
        }
        Ok(())
    }

    /// Returns a cheap shared handle to the current immutable [`Theme`].
    #[must_use]
    pub fn current(&self) -> Arc<Theme> {
        Arc::clone(&self.current)
    }

    /// Returns diagnostic reload/rejection/system-change counters.
    #[must_use]
    pub const fn stats(&self) -> ThemeStoreStats {
        self.stats
    }

    /// Drains any pending user alerts raised by automatic CSS export (for example
    /// when a foreign target file is refused under owner D5).
    #[must_use]
    pub fn take_export_alerts(&mut self) -> Vec<ExportAlert> {
        core::mem::take(&mut self.export_alerts)
    }

    /// Returns diagnostics from the most recent automatic CSS export attempt.
    #[must_use]
    pub fn last_export_warnings(&self) -> &[ThemeWarning] {
        &self.last_export_warnings
    }

    /// Returns the outcome of the most recent automatic CSS export attempt, if any.
    #[must_use]
    pub fn last_export_outcome(&self) -> Option<&ExportOutcome> {
        self.last_export_outcome.as_ref()
    }

    fn run_auto_export(&mut self, path: &Path, dialect: CssDialect) {
        self.last_export_warnings.clear();
        match export_css_file(&self.current, dialect, path, false) {
            Ok(outcome @ (ExportOutcome::Written { .. } | ExportOutcome::UpToDate { .. })) => {
                self.last_export_outcome = Some(outcome);
            }
            Ok(ExportOutcome::RefusedForeign {
                path: p,
                warning,
                alert,
            }) => {
                self.last_export_warnings.push(warning.clone());
                self.export_alerts.push(alert.clone());
                self.last_export_outcome = Some(ExportOutcome::RefusedForeign {
                    path: p,
                    warning,
                    alert,
                });
            }
            Err(err) => {
                tracing::warn!(
                    theme = %self.current.meta.name,
                    path = %path.display(),
                    dialect = dialect.name(),
                    error = %err,
                    "automatic theme CSS export failed; keeping theme active until next change"
                );
                self.last_export_warnings.push(ThemeWarning {
                    kind: WarningKind::ExportFailed,
                    token: String::from("theme.export.css"),
                    message: format!("cannot write theme CSS to {}: {err}", path.display()),
                    location: None,
                    warn_only: true,
                });
                self.last_export_outcome = None;
            }
        }
    }

    /// Reloads the active theme after a `ChangeSet` touching `theme.*`, a watched theme file,
    /// or a [`SystemAppearance`] change.
    ///
    /// Invalid themes or overrides return [`ThemeReload::Rejected`] while retaining the
    /// previous `Arc<Theme>`. Theme files on disk are never rewritten.
    pub fn reload(
        &mut self,
        cfg: &Store,
        system: SystemAppearance,
    ) -> Result<ThemeReload, ThemeError> {
        if system != self.last_system {
            self.stats.system_changes += 1;
            self.last_system = system;
            tracing::debug!(
                color_scheme = ?system.color_scheme,
                contrast = ?system.contrast,
                "system appearance changed"
            );
        }

        let theme_cfg = read_theme_config(cfg)?;
        let started = Instant::now();
        let (candidate, _warnings) = match load_candidate(&self.search_dirs, &theme_cfg, system) {
            Ok(ok) => ok,
            Err(rej_warnings) => {
                self.stats.rejected += 1;
                return Ok(ThemeReload::Rejected(rej_warnings));
            }
        };

        let export_path = theme_cfg.export().css();
        let export_dialect = *theme_cfg.export().css_dialect();
        let export_cfg_changed = export_path.as_str() != self.last_export_path.as_str()
            || export_dialect != self.last_export_dialect;

        let fp = candidate.fingerprint();
        if fp == self.last_fingerprint {
            if export_cfg_changed {
                self.last_export_path = export_path.to_owned();
                self.last_export_dialect = export_dialect;
                if export_path.is_empty() {
                    self.last_export_warnings.clear();
                    self.last_export_outcome = None;
                } else {
                    self.run_auto_export(Path::new(export_path), export_dialect);
                }
            }
            return Ok(ThemeReload::Unchanged);
        }

        let glass_fp = candidate.glass_fingerprint();
        let non_glass_fp = candidate.non_glass_fingerprint();
        let glass_only = non_glass_fp == self.last_non_glass_fingerprint
            && glass_fp != self.last_glass_fingerprint;

        tracing::debug!(
            theme = %candidate.meta.name,
            glass_only,
            "classified theme reload change"
        );

        let duration_us = started.elapsed().as_micros();
        log_theme_loaded(&candidate, &theme_cfg, fp, duration_us);

        self.current = Arc::new(candidate);
        self.last_fingerprint = fp;
        self.last_glass_fingerprint = glass_fp;
        self.last_non_glass_fingerprint = non_glass_fp;
        self.last_export_path = export_path.to_owned();
        self.last_export_dialect = export_dialect;
        self.stats.reloads += 1;

        if export_path.is_empty() {
            self.last_export_warnings.clear();
            self.last_export_outcome = None;
        } else {
            self.run_auto_export(Path::new(export_path), export_dialect);
        }

        Ok(ThemeReload::Changed { glass_only })
    }

    /// Lists all discoverable themes across the search paths plus the embedded MoinsTech fallback.
    #[must_use]
    pub fn list(&self) -> Vec<ThemeInfo> {
        let mut by_name: BTreeMap<String, ThemeInfo> = BTreeMap::new();
        let mut buf = Vec::new();

        for dir in &self.search_dirs {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            let mut paths: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|ext| ext == "toml"))
                .collect();
            paths.sort();

            for path in paths {
                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if by_name.contains_key(stem) {
                    continue;
                }
                match ouro_config::toml::parse_file(&path, MAX_THEME_FILE_BYTES, &mut buf) {
                    Ok(doc) => {
                        let theme_tbl = doc.get("theme").and_then(Item::as_table);
                        let name = theme_tbl
                            .and_then(|t| t.get("name"))
                            .and_then(Item::as_str)
                            .unwrap_or(stem)
                            .to_owned();
                        if by_name.contains_key(&name) {
                            continue;
                        }
                        let display_name = theme_tbl
                            .and_then(|t| t.get("display_name"))
                            .and_then(Item::as_str)
                            .unwrap_or(&name)
                            .to_owned();
                        let modes = parse_modes_header(theme_tbl);
                        by_name.insert(
                            name.clone(),
                            ThemeInfo {
                                name,
                                display_name,
                                source: ThemeSource::File(path.display().to_string()),
                                modes,
                            },
                        );
                    }
                    Err(err) => {
                        tracing::warn!(
                            path = %path.display(),
                            error = %err,
                            "skipping unreadable or invalid theme file in list"
                        );
                    }
                }
            }
        }

        by_name
            .entry(String::from("moinstech"))
            .or_insert_with(|| ThemeInfo {
                name: String::from("moinstech"),
                display_name: String::from("MoinsTech 2026"),
                source: ThemeSource::Embedded,
                modes: vec![ThemeMode::Dark],
            });

        by_name.into_values().collect()
    }
}

fn read_theme_config(cfg: &Store) -> Result<Arc<ThemeConfig>, ThemeError> {
    cfg.get::<ThemeConfig>()
        .map_err(|source| ThemeError::Config {
            source: Box::new(source),
            trace: Trace::capture(),
        })
}

fn load_candidate(
    search_dirs: &[PathBuf],
    theme_cfg: &ThemeConfig,
    system: SystemAppearance,
) -> Result<(Theme, Vec<ThemeWarning>), Vec<ThemeWarning>> {
    let name = theme_cfg.name();
    let opts = ResolveOptions {
        mode: *theme_cfg.mode(),
        system,
        follow_high_contrast: *theme_cfg.follow_high_contrast(),
        font_scale: *theme_cfg.font_scale(),
        spacing_scale: *theme_cfg.spacing_scale(),
        contrast_check: *theme_cfg.contrast_check(),
        overrides: (!theme_cfg.overrides().is_empty()).then(|| theme_cfg.overrides().clone()),
    };

    if let Some(path) = find_theme_file(search_dirs, name) {
        let mut buf = Vec::new();
        let doc = match ouro_config::toml::parse_file(&path, MAX_THEME_FILE_BYTES, &mut buf) {
            Ok(d) => d,
            Err(err) => {
                let warning = warning_from_toml_file_error(&path, &err);
                tracing::warn!(
                    theme = name,
                    path = %path.display(),
                    line = warning.location.map(|l| l.line),
                    col = warning.location.map(|l| l.col),
                    error = %warning.message,
                    "failed to read or parse theme file"
                );
                return Err(vec![warning]);
            }
        };

        return match load_spanned_document(&doc, &path, &opts) {
            Ok(outcome) => Ok((outcome.theme, outcome.warnings)),
            Err(err) => {
                let warning = warning_from_theme_error(Some(&path), &err);
                tracing::warn!(
                    theme = name,
                    path = %path.display(),
                    line = warning.location.map(|l| l.line),
                    col = warning.location.map(|l| l.col),
                    token = %warning.token,
                    error = %warning.message,
                    "theme rejected"
                );
                Err(vec![warning])
            }
        };
    }

    if name == "moinstech" {
        return match load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &opts) {
            Ok(outcome) => Ok((outcome.theme, outcome.warnings)),
            Err(err) => {
                let warning = warning_from_theme_error(None, &err);
                tracing::warn!(
                    theme = name,
                    token = %warning.token,
                    error = %warning.message,
                    "embedded theme rejected (likely invalid override or contrast violation)"
                );
                Err(vec![warning])
            }
        };
    }

    tracing::warn!(theme = name, "theme not found in search paths");
    Err(vec![ThemeWarning {
        kind: WarningKind::ThemeNotFound,
        token: String::from("theme.name"),
        message: format!("theme '{name}' not found; using moinstech"),
        location: None,
        warn_only: false,
    }])
}

fn find_theme_file(search_dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return None;
    }
    let file_name = format!("{name}.toml");
    for dir in search_dirs {
        let candidate = dir.join(&file_name);
        let exists = candidate
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_file());
        tracing::debug!(path = %candidate.display(), exists, "probing theme search path");
        if exists {
            return Some(candidate);
        }
    }
    None
}

fn warning_from_toml_file_error(path: &Path, err: &TomlFileError) -> ThemeWarning {
    match err {
        TomlFileError::Parse {
            line, col, kind, ..
        } => {
            let location = line.zip(*col).map(|(l, c)| SourceLocation {
                line: l as usize,
                col: c as usize,
            });
            let loc_str = location.map(|l| format!(":{l}")).unwrap_or_default();
            ThemeWarning {
                kind: WarningKind::ParseFailed,
                token: String::from("theme"),
                message: format!("{}{loc_str} {kind}", path.display()),
                location,
                warn_only: false,
            }
        }
        TomlFileError::Io { .. }
        | TomlFileError::NotRegularFile { .. }
        | TomlFileError::TooLarge { .. } => ThemeWarning {
            kind: WarningKind::ThemeUnreadable,
            token: String::from("theme"),
            message: format!("cannot read {}: {err}", path.display()),
            location: None,
            warn_only: false,
        },
    }
}

fn warning_from_theme_error(path: Option<&Path>, err: &ThemeError) -> ThemeWarning {
    let location = err.location();
    let token = err.token().unwrap_or("theme").to_owned();
    let kind = match err {
        ThemeError::Migration { .. } => WarningKind::MigrationFailed,
        ThemeError::ContrastViolation { .. } => WarningKind::ContrastBelowThreshold,
        ThemeError::Io { .. } => WarningKind::ThemeUnreadable,
        _ => WarningKind::ParseFailed,
    };
    let prefix = match (path, location) {
        (Some(p), Some(l)) => format!("{}:{l} ", p.display()),
        (Some(p), None) => format!("{}: ", p.display()),
        (None, Some(l)) => format!("{l} "),
        (None, None) => String::new(),
    };
    ThemeWarning {
        kind,
        token: token.clone(),
        message: format!("{prefix}{err} ({token})"),
        location,
        warn_only: false,
    }
}

fn parse_modes_header(theme_tbl: Option<&toml_edit::Table>) -> Vec<ThemeMode> {
    let mut modes = Vec::new();
    if let Some(arr) = theme_tbl
        .and_then(|t| t.get("modes"))
        .and_then(Item::as_array)
    {
        for v in arr.iter() {
            if let Some(s) = v.as_str() {
                let m = match s {
                    "light" => ThemeMode::Light,
                    _ => ThemeMode::Dark,
                };
                if !modes.contains(&m) {
                    modes.push(m);
                }
            }
        }
    }
    if modes.is_empty() {
        modes.push(ThemeMode::Dark);
    }
    modes
}

fn default_search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let get = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    let absolute = |v: OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());

    let user_ouro_dir = get("OURO_CONFIG_DIR").and_then(absolute).or_else(|| {
        get("XDG_CONFIG_HOME")
            .and_then(absolute)
            .or_else(|| get("HOME").and_then(absolute).map(|h| h.join(".config")))
            .map(|c| c.join("ouro"))
    });
    if let Some(user_dir) = user_ouro_dir {
        dirs.push(user_dir.join("themes"));
    }
    dirs.push(PathBuf::from("/usr/share/ouro/themes"));
    dirs
}

fn log_theme_loaded(theme: &Theme, cfg: &ThemeConfig, fingerprint: u64, duration_us: u128) {
    let mode_source = match *cfg.mode() {
        ThemeModeConfig::Auto => "system",
        ThemeModeConfig::Dark | ThemeModeConfig::Light => "config",
    };
    let source = match &theme.meta.source {
        ThemeSource::Embedded => "embedded",
        ThemeSource::File(_) => "file",
    };
    tracing::info!(
        theme = %theme.meta.name,
        mode = ?theme.meta.mode,
        mode_source,
        source,
        overrides = cfg.overrides().override_count(),
        fingerprint,
        duration_us = duration_us as u64,
        "theme loaded"
    );
}
