//! Clap-free command dispatch for `ouro-cli` (`ouro theme ...`, `CORE-004` Slice 4).
//!
//! Exposes [`Command`], [`ExitCode`], [`TokenOrigin`], [`CliError`], [`run`], and
//! the hermetic [`run_with`] entry point so `ouro-cli` can host theme subcommands
//! without pulling `clap` into `ouro-theme`.

#[cfg(test)]
mod file_tests;
mod inspect;

use crate::appearance::{Contrast, SystemAppearance};
use crate::config::{CssDialect, ThemeConfig};
use crate::contrast::ContrastCheckMode;
use crate::error::ThemeError;
use crate::export::{ExportError, ExportOutcome, export_css_file, write_css};
use crate::file_read::read_theme_document;
use crate::store::{
    ThemeStore, default_search_dirs, find_theme_file, read_theme_config, warning_from_theme_error,
    warning_from_toml_file_error,
};
use crate::theme_file::{
    MOINSTECH_TOML, ResolveOptions, load_spanned_document, load_toml_with_options,
};
use crate::tokens::{ContrastTarget, ThemeMode, ThemeSource};
use ouro_config::{ConfigDirs, ConfigError, OpenOptions, Registry, Store};
use ouro_runtime::error::Trace;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use thiserror::Error;
use toml_edit::{DocumentMut, Item, Table};

pub use inspect::TokenOrigin;

/// Subcommand executed by [`run`] or [`run_with`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command<'a> {
    /// List available themes across user, system and embedded sources with an active indicator.
    List,
    /// Print resolved tokens with their origin (`theme`, `override`, or `fallback`).
    ///
    /// When `token` is `Some(name)` (for example `"color.text"`), prints only that token
    /// and returns [`CliError::UnknownToken`] if no token matches.
    Show {
        /// Optional dotted token name to filter to a single token.
        token: Option<&'a str>,
    },
    /// Parse, migrate (`v1 -> v2`), resolve, and run a full WCAG contrast report.
    Check {
        /// Optional theme name to validate; defaults to the configured `theme.name`.
        name: Option<&'a str>,
    },
    /// Export deterministic CSS to stdout (`out: None`) or atomically to a file (`out: Some`).
    ExportCss {
        /// Target CSS dialect (`gtk4` or `gtk3`).
        dialect: CssDialect,
        /// Optional absolute output path; `None` writes directly to `out`.
        out: Option<&'a Path>,
        /// Allow replacing a foreign file after confirmation and `<path>.bak-<unix>` backup (D5).
        force: bool,
    },
    /// Print the declarative `tokens!`-generated token catalogue.
    Tokens,
}

/// Process exit code returned by [`run`] and [`run_with`].
///
/// ```
/// use ouro_theme::cli::ExitCode;
///
/// assert!(ExitCode::SUCCESS.is_success());
/// assert_eq!(ExitCode::SUCCESS.code(), 0);
/// assert!(!ExitCode::FAILURE.is_success());
/// assert_eq!(ExitCode::FAILURE.code(), 1);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitCode(u8);

impl ExitCode {
    /// Command succeeded (exit status `0`).
    pub const SUCCESS: Self = Self(0);
    /// Command failed or refused a guarded operation (exit status `1`).
    pub const FAILURE: Self = Self(1);

    /// Constructs an [`ExitCode`] from a raw status byte.
    #[must_use]
    pub const fn new(code: u8) -> Self {
        Self(code)
    }

    /// Returns the numeric exit status byte.
    #[must_use]
    pub const fn code(self) -> u8 {
        self.0
    }

    /// Returns `true` iff this exit code represents success (`0`).
    #[must_use]
    pub const fn is_success(self) -> bool {
        self.0 == 0
    }
}

impl From<ExitCode> for std::process::ExitCode {
    fn from(value: ExitCode) -> Self {
        Self::from(value.0)
    }
}

/// Typed failure returned by [`run`] and [`run_with`].
#[derive(Debug, Error)]
pub enum CliError {
    /// Underlying `ouro-config` store failure.
    #[error("config error: {source}")]
    Config {
        /// Underlying configuration error.
        #[source]
        source: Box<ConfigError>,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Theme loading or resolution failure.
    #[error("theme error: {source}")]
    Theme {
        /// Underlying theme error.
        #[source]
        source: ThemeError,
    },
    /// CSS file export failure (for example symlink refusal or I/O error).
    #[error("export error: {source}")]
    Export {
        /// Underlying export error.
        #[source]
        source: ExportError,
    },
    /// Requested token name in [`Command::Show`] does not exist.
    #[error("unknown theme token '{name}'")]
    UnknownToken {
        /// Unrecognised dotted token name.
        name: String,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
    /// Writing command output to the provided [`Write`] sink failed.
    #[error("output write error: {source}")]
    Io {
        /// Underlying I/O error.
        #[source]
        source: io::Error,
        /// Creation-site trace (dev builds).
        trace: Trace,
    },
}

impl CliError {
    /// Returns the captured creation-site [`Trace`].
    #[must_use]
    pub fn trace(&self) -> &Trace {
        match self {
            Self::Config { trace, .. }
            | Self::UnknownToken { trace, .. }
            | Self::Io { trace, .. } => trace,
            Self::Theme { source } => source.trace(),
            Self::Export { source } => source.trace(),
        }
    }
}

/// Executes a theme CLI subcommand against the process environment's config store
/// and standard theme search paths, prompting on stdin for `--force` foreign-file
/// replacements (owner D5).
///
/// ```
/// use ouro_theme::cli::{Command, ExitCode, run};
///
/// let mut out = Vec::new();
/// let code = run(Command::Tokens, &mut out)?;
/// assert_eq!(code, ExitCode::SUCCESS);
/// assert!(String::from_utf8(out)?.contains("color.text"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn run(cmd: Command<'_>, out: &mut dyn Write) -> Result<ExitCode, CliError> {
    if matches!(cmd, Command::Tokens) {
        return run_tokens(out);
    }

    let registry = Registry::builder()
        .with::<ThemeConfig>()
        .build()
        .map_err(|source| CliError::Config {
            source: Box::new(source),
            trace: Trace::capture(),
        })?;
    let opts = OpenOptions::user(ouro_config::app_name!("ouro"), ConfigDirs::from_env());
    let (cfg, _warnings) = Store::open(&opts, &registry).map_err(|source| CliError::Config {
        source: Box::new(source),
        trace: Trace::capture(),
    })?;
    let dirs = default_search_dirs();
    run_with(
        cmd,
        &cfg,
        &dirs,
        SystemAppearance::default(),
        out,
        prompt_confirm_stdin,
    )
}

/// Hermetic entry point for executing a theme CLI subcommand with injected config
/// store, theme search directories, system appearance, output sink, and D5
/// foreign-file confirmation callback.
///
/// ```
/// use ouro_config::{ConfigDirs, OpenOptions, Registry, Store};
/// use ouro_theme::cli::{Command, ExitCode, run_with};
/// use ouro_theme::{SystemAppearance, ThemeConfig};
/// use std::path::Path;
///
/// let registry = Registry::builder().with::<ThemeConfig>().build()?;
/// let opts = OpenOptions::user(
///     ouro_config::app_name!("theme-cli-doc"),
///     ConfigDirs::under(Path::new("/nonexistent/ouro-theme-cli-doc")),
/// );
/// let (cfg, _) = Store::open(&opts, &registry)?;
/// let mut out = Vec::new();
/// let code = run_with(
///     Command::List,
///     &cfg,
///     &[],
///     SystemAppearance::default(),
///     &mut out,
///     |_| false,
/// )?;
/// assert_eq!(code, ExitCode::SUCCESS);
/// assert!(String::from_utf8(out)?.contains("* moinstech"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn run_with<F>(
    cmd: Command<'_>,
    cfg: &Store,
    search_dirs: &[PathBuf],
    system: SystemAppearance,
    out: &mut dyn Write,
    confirm: F,
) -> Result<ExitCode, CliError>
where
    F: FnOnce(&Path) -> bool,
{
    match cmd {
        Command::Tokens => run_tokens(out),
        Command::List => run_list(cfg, search_dirs, system, out),
        Command::Show { token } => run_show(cfg, search_dirs, system, token, out),
        Command::Check { name } => run_check(cfg, search_dirs, system, name, out),
        Command::ExportCss {
            dialect,
            out: target,
            force,
        } => run_export_css(
            cfg,
            search_dirs,
            system,
            dialect,
            target,
            force,
            out,
            confirm,
        ),
    }
}

fn run_tokens(out: &mut dyn Write) -> Result<ExitCode, CliError> {
    inspect::write_token_catalogue(out).map_err(io_err)?;
    Ok(ExitCode::SUCCESS)
}

fn run_list(
    cfg: &Store,
    search_dirs: &[PathBuf],
    system: SystemAppearance,
    out: &mut dyn Write,
) -> Result<ExitCode, CliError> {
    let (store, _warnings) = ThemeStore::open_with_dirs(cfg, system, search_dirs.to_vec())
        .map_err(|source| CliError::Theme { source })?;
    let active = store.current();
    let active_name = active.meta.name.as_str();

    for info in store.list() {
        let marker = if info.name == active_name { "*" } else { " " };
        let modes = info
            .modes
            .iter()
            .map(|m| match m {
                ThemeMode::Dark => "dark",
                ThemeMode::Light => "light",
            })
            .collect::<Vec<_>>()
            .join(",");
        let source = match &info.source {
            ThemeSource::Embedded => "embedded",
            ThemeSource::File(p) => p.as_str(),
        };
        writeln!(
            out,
            "{marker} {}\t{}\t{modes}\t{source}",
            info.name, info.display_name
        )
        .map_err(io_err)?;
    }

    Ok(ExitCode::SUCCESS)
}

fn run_show(
    cfg: &Store,
    search_dirs: &[PathBuf],
    system: SystemAppearance,
    filter: Option<&str>,
    out: &mut dyn Write,
) -> Result<ExitCode, CliError> {
    let theme_cfg = read_theme_config(cfg).map_err(|source| CliError::Theme { source })?;
    let (store, _warnings) = ThemeStore::open_with_dirs(cfg, system, search_dirs.to_vec())
        .map_err(|source| CliError::Theme { source })?;
    let theme = store.current();

    let raw_theme_table =
        load_raw_theme_table(&theme.meta.source, theme.meta.mode, &theme_cfg, system);
    let overrides_table =
        (!theme_cfg.overrides().is_empty()).then(|| theme_cfg.overrides().to_toml_table());
    let entries = inspect::collect_resolved_tokens(
        &theme,
        raw_theme_table.as_ref(),
        overrides_table.as_ref(),
    );

    if let Some(query) = filter {
        if let Some(entry) = entries.iter().find(|e| e.name == query) {
            writeln!(
                out,
                "{}\t{}\t{}",
                entry.name,
                entry.value,
                entry.origin.name()
            )
            .map_err(io_err)?;
            return Ok(ExitCode::SUCCESS);
        }
        return Err(CliError::UnknownToken {
            name: query.to_owned(),
            trace: Trace::capture(),
        });
    }

    for entry in &entries {
        writeln!(
            out,
            "{}\t{}\t{}",
            entry.name,
            entry.value,
            entry.origin.name()
        )
        .map_err(io_err)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn run_check(
    cfg: &Store,
    search_dirs: &[PathBuf],
    system: SystemAppearance,
    name: Option<&str>,
    out: &mut dyn Write,
) -> Result<ExitCode, CliError> {
    let theme_cfg = read_theme_config(cfg).map_err(|source| CliError::Theme { source })?;
    let target_name = name.unwrap_or_else(|| theme_cfg.name());
    let enforce = *theme_cfg.contrast_check() == ContrastCheckMode::Enforce;

    let apply_overrides = name.is_none() || name == Some(theme_cfg.name());
    let opts = ResolveOptions {
        mode: *theme_cfg.mode(),
        system,
        follow_high_contrast: *theme_cfg.follow_high_contrast(),
        font_scale: *theme_cfg.font_scale(),
        spacing_scale: *theme_cfg.spacing_scale(),
        // Always evaluate all contrast pairs so the full report is printed;
        // enforcement exit status is decided after printing every pair.
        contrast_check: ContrastCheckMode::Warn,
        overrides: (apply_overrides && !theme_cfg.overrides().is_empty())
            .then(|| theme_cfg.overrides().clone()),
    };

    let outcome = if let Some(path) = find_theme_file(search_dirs, target_name) {
        let doc = match read_theme_document(&path) {
            Ok(d) => d,
            Err(err) => {
                let w = warning_from_toml_file_error(&path, &err);
                writeln!(out, "error: {}", w.message).map_err(io_err)?;
                return Ok(ExitCode::FAILURE);
            }
        };
        match load_spanned_document(&doc, &path, &opts) {
            Ok(o) => o,
            Err(err) => {
                let w = warning_from_theme_error(Some(&path), &err);
                writeln!(out, "error: {}", w.message).map_err(io_err)?;
                return Ok(ExitCode::FAILURE);
            }
        }
    } else if target_name == "moinstech" {
        match load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &opts) {
            Ok(o) => o,
            Err(err) => {
                let w = warning_from_theme_error(None, &err);
                writeln!(out, "error: {}", w.message).map_err(io_err)?;
                return Ok(ExitCode::FAILURE);
            }
        }
    } else {
        writeln!(out, "error: theme '{target_name}' not found").map_err(io_err)?;
        return Ok(ExitCode::FAILURE);
    };

    let src_label = match &outcome.theme.meta.source {
        ThemeSource::Embedded => "embedded",
        ThemeSource::File(p) => p.as_str(),
    };
    let mode_label = match outcome.theme.meta.mode {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
    };
    writeln!(
        out,
        "theme: {} ({src_label}, mode={mode_label}, version={})",
        outcome.theme.meta.name, outcome.theme.meta.version
    )
    .map_err(io_err)?;

    for w in &outcome.warnings {
        writeln!(out, "warning [{:?}]: {}", w.kind, w.message).map_err(io_err)?;
    }

    let mut failed_enforced = false;
    for report in &outcome.contrast {
        let bg = match report.background {
            ContrastTarget::Color(c) => c.name().to_owned(),
            ContrastTarget::Glass(r) => format!("glass({})", r.name()),
        };
        let status = if report.passed {
            "PASS"
        } else if report.warn_only {
            "WARN (warn-only)"
        } else if enforce {
            failed_enforced = true;
            "FAIL"
        } else {
            "WARN"
        };
        writeln!(
            out,
            "contrast: {} on {bg} = {:.2}:1 (min {:.2}:1) [{status}]",
            report.foreground.name(),
            report.worst_ratio,
            report.required
        )
        .map_err(io_err)?;
    }

    if failed_enforced {
        writeln!(out, "status: failed (contrast enforcement)").map_err(io_err)?;
        Ok(ExitCode::FAILURE)
    } else {
        writeln!(out, "status: ok").map_err(io_err)?;
        Ok(ExitCode::SUCCESS)
    }
}

#[allow(clippy::too_many_arguments)]
fn run_export_css<F>(
    cfg: &Store,
    search_dirs: &[PathBuf],
    system: SystemAppearance,
    dialect: CssDialect,
    target: Option<&Path>,
    force: bool,
    out: &mut dyn Write,
    confirm: F,
) -> Result<ExitCode, CliError>
where
    F: FnOnce(&Path) -> bool,
{
    let (store, _warnings) = ThemeStore::open_with_dirs(cfg, system, search_dirs.to_vec())
        .map_err(|source| CliError::Theme { source })?;
    let theme = store.current();

    let Some(path) = target else {
        let mut rendered = String::new();
        write_css(&theme, dialect, &mut rendered);
        out.write_all(rendered.as_bytes()).map_err(io_err)?;
        return Ok(ExitCode::SUCCESS);
    };

    // Always run the D5 non-forced path first: handles absent files, generated-header
    // files, and symlink/non-regular refusals without invoking confirmation.
    match export_css_file(&theme, dialect, path, false)
        .map_err(|source| CliError::Export { source })?
    {
        ExportOutcome::UpToDate { path: p } => {
            writeln!(out, "up to date: {}", p.display()).map_err(io_err)?;
            Ok(ExitCode::SUCCESS)
        }
        ExportOutcome::Written {
            path: p, backup, ..
        } => {
            write_export_summary(out, &p, backup.as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        ExportOutcome::RefusedForeign {
            path: p, warning, ..
        } => {
            if !force {
                writeln!(out, "{}", warning.message).map_err(io_err)?;
                return Ok(ExitCode::FAILURE);
            }
            if !confirm(&p) {
                writeln!(out, "aborted: {} was not modified", p.display()).map_err(io_err)?;
                return Ok(ExitCode::FAILURE);
            }
            match export_css_file(&theme, dialect, &p, true)
                .map_err(|source| CliError::Export { source })?
            {
                ExportOutcome::Written {
                    path: written,
                    backup,
                    ..
                } => {
                    write_export_summary(out, &written, backup.as_deref())?;
                    Ok(ExitCode::SUCCESS)
                }
                ExportOutcome::UpToDate { path: written } => {
                    writeln!(out, "up to date: {}", written.display()).map_err(io_err)?;
                    Ok(ExitCode::SUCCESS)
                }
                ExportOutcome::RefusedForeign { warning: w, .. } => {
                    writeln!(out, "{}", w.message).map_err(io_err)?;
                    Ok(ExitCode::FAILURE)
                }
            }
        }
    }
}

fn write_export_summary(
    out: &mut dyn Write,
    path: &Path,
    backup: Option<&Path>,
) -> Result<(), CliError> {
    if let Some(bak) = backup {
        writeln!(out, "wrote {} (backup: {})", path.display(), bak.display()).map_err(io_err)
    } else {
        writeln!(out, "wrote {}", path.display()).map_err(io_err)
    }
}

fn load_raw_theme_table(
    source: &ThemeSource,
    resolved_mode: ThemeMode,
    cfg: &ThemeConfig,
    system: SystemAppearance,
) -> Option<Table> {
    let mut doc = match source {
        ThemeSource::Embedded => MOINSTECH_TOML.parse::<DocumentMut>().ok()?,
        ThemeSource::File(p) => {
            let spanned = read_theme_document(Path::new(p)).ok()?;
            spanned.into_mut()
        }
    };
    let variant_key = match resolved_mode {
        ThemeMode::Light => Some("light"),
        ThemeMode::Dark => Some("dark"),
    };
    if let Some(vkey) = variant_key
        && let Some(var_tbl) = doc
            .get("variants")
            .and_then(Item::as_table)
            .and_then(|v| v.get(vkey))
            .and_then(Item::as_table)
            .cloned()
    {
        crate::theme_file::merge_tables(doc.as_table_mut(), &var_tbl);
    }
    if *cfg.follow_high_contrast()
        && system.contrast == Contrast::High
        && let Some(hc_tbl) = doc
            .get("variants")
            .and_then(Item::as_table)
            .and_then(|v| v.get("high_contrast"))
            .and_then(Item::as_table)
            .cloned()
    {
        crate::theme_file::merge_tables(doc.as_table_mut(), &hc_tbl);
    }
    Some(doc.as_table().clone())
}

fn prompt_confirm_stdin(path: &Path) -> bool {
    let mut err = io::stderr();
    if writeln!(
        err,
        "{} was not written by ouro theme. Replace it (a .bak-<unix> backup will be kept)? [y/N] ",
        path.display()
    )
    .is_err()
    {
        return false;
    }
    if err.flush().is_err() {
        return false;
    }
    let mut line = String::new();
    match io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => false,
        Ok(_) => matches!(line.trim().to_ascii_lowercase().as_str(), "y" | "yes"),
    }
}

fn io_err(source: io::Error) -> CliError {
    CliError::Io {
        source,
        trace: Trace::capture(),
    }
}
