#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Slice 3 integration tests: D5 safe atomic CSS file export via `ouro_config::fs`
//! (generated-header `.bak`, foreign-file refusal + user alert, forced `.bak-<unix>`,
//! symlink refusal, unchanged-fingerprint no-op, and event-driven failure recovery).

use ouro_config::{ConfigDirs, OpenOptions, Registry, Store};
use ouro_theme::{
    ContrastCheckMode, CssDialect, ExportError, ExportOutcome, MOINSTECH_TOML, SystemAppearance,
    ThemeConfig, ThemeReload, ThemeSource, ThemeStore, WarningKind, export_css_file,
    load_toml_with_override, moinstech, write_css,
};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    root: PathBuf,
}

impl TempDir {
    fn new(tag: &str) -> Self {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("ouro-theme-s3-{tag}-{}-{id}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(&root).expect("create temp dir");
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).expect("chmod 0700");
        Self { root }
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Restore write permission if a test made a subdir read-only.
        if let Ok(entries) = fs::read_dir(&self.root) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    drop(fs::set_permissions(&p, fs::Permissions::from_mode(0o700)));
                }
            }
        }
        drop(fs::set_permissions(
            &self.root,
            fs::Permissions::from_mode(0o700),
        ));
        drop(fs::remove_dir_all(&self.root));
    }
}

#[test]
fn auto_export_creates_new_file_and_skips_when_fingerprint_unchanged() {
    let tmp = TempDir::new("create-noop");
    let target = tmp.path().join("theme.css");
    let theme = moinstech();

    let first = export_css_file(&theme, CssDialect::Gtk4, &target, false)
        .expect("initial auto export succeeds");
    assert_eq!(
        first,
        ExportOutcome::Written {
            path: target.clone(),
            backup: None,
            fingerprint: theme.fingerprint(),
        }
    );

    let mut expected = String::new();
    write_css(&theme, CssDialect::Gtk4, &mut expected);
    assert_eq!(fs::read_to_string(&target).expect("read target"), expected);
    assert!(
        !tmp.path().join("theme.css.bak").exists(),
        "no .bak on initial creation"
    );

    // Second auto export with identical theme & dialect must be a no-op.
    let second = export_css_file(&theme, CssDialect::Gtk4, &target, false)
        .expect("repeat auto export succeeds");
    assert_eq!(second, ExportOutcome::UpToDate { path: target });
    assert!(
        !tmp.path().join("theme.css.bak").exists(),
        "no-op export must not create .bak"
    );
}

#[test]
fn auto_export_over_generated_header_replaces_and_keeps_bak() {
    let tmp = TempDir::new("generated-bak");
    let target = tmp.path().join("style.css");
    let theme_a = moinstech();
    let theme_b = load_toml_with_override(
        MOINSTECH_TOML,
        "[color]\ntext = \"accent\"\n",
        ThemeSource::Embedded,
        ContrastCheckMode::Off,
    )
    .expect("theme_b resolves")
    .theme;
    assert_ne!(theme_a.fingerprint(), theme_b.fingerprint());

    export_css_file(&theme_a, CssDialect::Gtk4, &target, false).expect("first export");
    let orig_bytes = fs::read(&target).expect("read original");

    let second = export_css_file(&theme_b, CssDialect::Gtk4, &target, false)
        .expect("second export over generated header");
    let expected_bak = tmp.path().join("style.css.bak");
    assert_eq!(
        second,
        ExportOutcome::Written {
            path: target.clone(),
            backup: Some(expected_bak.clone()),
            fingerprint: theme_b.fingerprint(),
        }
    );

    assert_eq!(
        fs::read(&expected_bak).expect("read .bak"),
        orig_bytes,
        ".bak must be byte-identical to prior generated file"
    );
    let mut expected_b = String::new();
    write_css(&theme_b, CssDialect::Gtk4, &mut expected_b);
    assert_eq!(
        fs::read_to_string(&target).expect("read new target"),
        expected_b
    );
}

#[test]
fn auto_export_over_foreign_file_writes_nothing_warns_and_raises_one_alert() {
    let tmp = TempDir::new("foreign-refuse");
    let target = tmp.path().join("user.css");
    let foreign_bytes = b"/* hand-written user stylesheet */\nwindow { background: #000; }\n";
    fs::write(&target, foreign_bytes).expect("write foreign file");

    let theme = moinstech();
    let outcome = export_css_file(&theme, CssDialect::Gtk4, &target, false)
        .expect("foreign refusal is an outcome, not an I/O error");
    match outcome {
        ExportOutcome::RefusedForeign {
            path,
            warning,
            alert,
        } => {
            assert_eq!(path, target);
            assert_eq!(warning.kind, WarningKind::ForeignExportTarget);
            assert!(
                warning.message.contains("was not written by ouro theme"),
                "unexpected warning message: {}",
                warning.message
            );
            assert_eq!(alert.path, target);
            assert_eq!(alert.kind, WarningKind::ForeignExportTarget);
        }
        other => panic!("expected RefusedForeign, got {other:?}"),
    }

    assert_eq!(
        fs::read(&target).expect("foreign file must remain untouched"),
        foreign_bytes
    );
    assert!(
        !tmp.path().join("user.css.bak").exists(),
        "foreign refusal must not create .bak"
    );
}

#[test]
fn forced_export_over_foreign_file_creates_timestamped_backup_byte_identical() {
    let tmp = TempDir::new("forced-bak-unix");
    let target = tmp.path().join("custom.css");
    let foreign_bytes = b"/* my custom css */\nbutton { color: #123456; }\n";
    fs::write(&target, foreign_bytes).expect("write foreign file");

    let theme = moinstech();
    let outcome =
        export_css_file(&theme, CssDialect::Gtk3, &target, true).expect("forced export succeeds");
    let bak_path = match outcome {
        ExportOutcome::Written {
            path,
            backup: Some(bak),
            fingerprint,
        } => {
            assert_eq!(path, target);
            assert_eq!(fingerprint, theme.fingerprint());
            bak
        }
        other => panic!("expected Written with backup, got {other:?}"),
    };

    let bak_name = bak_path
        .file_name()
        .and_then(|s| s.to_str())
        .expect("backup file name");
    let unix_suffix = bak_name
        .strip_prefix("custom.css.bak-")
        .expect("backup name must start with custom.css.bak-");
    assert!(
        !unix_suffix.is_empty() && unix_suffix.chars().all(|c| c.is_ascii_digit()),
        "expected numeric unix timestamp suffix, got {bak_name}"
    );

    assert_eq!(
        fs::read(&bak_path).expect("read .bak-<unix>"),
        foreign_bytes,
        "forced backup must be byte-identical to original foreign file"
    );
    let mut expected = String::new();
    write_css(&theme, CssDialect::Gtk3, &mut expected);
    assert_eq!(fs::read_to_string(&target).expect("read target"), expected);
}

#[test]
fn symlink_target_is_refused_for_both_auto_and_forced_export() {
    let tmp = TempDir::new("symlink-refuse");
    let real_file = tmp.path().join("real.css");
    let link_file = tmp.path().join("link.css");
    let sentinel = b"/* do not touch */\n";
    fs::write(&real_file, sentinel).expect("write sentinel");
    symlink(&real_file, &link_file).expect("create symlink");

    let theme = moinstech();
    let err_auto = export_css_file(&theme, CssDialect::Gtk4, &link_file, false)
        .expect_err("auto export must refuse symlink");
    assert!(
        matches!(err_auto, ExportError::SymlinkRefused { .. }),
        "expected SymlinkRefused, got {err_auto:?}"
    );

    let err_force = export_css_file(&theme, CssDialect::Gtk4, &link_file, true)
        .expect_err("forced export must also refuse symlink");
    assert!(
        matches!(err_force, ExportError::SymlinkRefused { .. }),
        "expected SymlinkRefused, got {err_force:?}"
    );

    assert_eq!(
        fs::read(&real_file).expect("sentinel intact"),
        sentinel,
        "symlink target file must never be modified"
    );
    assert!(!tmp.path().join("link.css.bak").exists());
}

#[test]
fn store_auto_export_foreign_alert_and_event_driven_failure_recovery() {
    let tmp = TempDir::new("store-auto");
    let cfg_dir = tmp.path().join("config/ouro");
    let themes_dir = cfg_dir.join("themes");
    let export_dir = tmp.path().join("export");
    fs::create_dir_all(&themes_dir).expect("mkdir themes");
    fs::create_dir_all(&export_dir).expect("mkdir export");
    fs::set_permissions(&export_dir, fs::Permissions::from_mode(0o700)).expect("chmod export");

    let foreign_path = export_dir.join("foreign.css");
    let foreign_bytes = b"/* user owned */\n";
    fs::write(&foreign_path, foreign_bytes).expect("write foreign");

    let cfg_toml = cfg_dir.join("config.toml");
    fs::write(
        &cfg_toml,
        format!(
            "[theme.export]\ncss = \"{}\"\ncss_dialect = \"gtk4\"\n",
            foreign_path.display()
        ),
    )
    .expect("write config");

    let registry = Registry::builder()
        .with::<ThemeConfig>()
        .build()
        .expect("registry");
    let opts = OpenOptions::user(
        ouro_config::app_name!("theme-s3-test"),
        ConfigDirs::under(tmp.path()),
    );
    let (mut cfg, _) = Store::open(&opts, &registry).expect("open store");
    let (mut store, open_warnings) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), vec![themes_dir.clone()])
            .expect("ThemeStore::open_with_dirs must keep running on foreign target");

    assert!(
        open_warnings
            .iter()
            .any(|w| w.kind == WarningKind::ForeignExportTarget),
        "expected ForeignExportTarget warning on open, got {open_warnings:?}"
    );
    let alerts = store.take_export_alerts();
    assert_eq!(alerts.len(), 1, "expected exactly one user alert");
    assert_eq!(alerts[0].kind, WarningKind::ForeignExportTarget);
    assert_eq!(
        fs::read(&foreign_path).expect("foreign intact"),
        foreign_bytes
    );

    // Now test write failure keeps running and retries only on next theme change.
    let ro_dir = tmp.path().join("ro-export");
    fs::create_dir_all(&ro_dir).expect("mkdir ro-export");
    fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o500)).expect("chmod 0500");
    let ro_target = ro_dir.join("theme.css");

    fs::write(
        &cfg_toml,
        format!(
            "[theme.export]\ncss = \"{}\"\ncss_dialect = \"gtk4\"\n",
            ro_target.display()
        ),
    )
    .expect("update config to ro_target");
    cfg.reload().expect("cfg reload");

    let r1 = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload must keep running when export write fails");
    assert_eq!(r1, ThemeReload::Unchanged);
    assert!(
        store
            .last_export_warnings()
            .iter()
            .any(|w| w.kind == WarningKind::ExportFailed),
        "expected ExportFailed warning"
    );
    assert!(!ro_target.exists());

    // Make dir writable again, reload with NO theme change -> must NOT retry yet.
    fs::set_permissions(&ro_dir, fs::Permissions::from_mode(0o700)).expect("chmod 0700");
    let r2 = store
        .reload(&cfg, SystemAppearance::default())
        .expect("unchanged reload");
    assert_eq!(r2, ThemeReload::Unchanged);
    assert!(
        !ro_target.exists(),
        "export must retry only on next theme change, not on unchanged reload"
    );

    // Trigger a theme change via override -> export retries and succeeds!
    fs::write(
        &cfg_toml,
        format!(
            "[theme.export]\ncss = \"{}\"\ncss_dialect = \"gtk4\"\n\n[theme.overrides.color]\nstatus = \"danger\"\n",
            ro_target.display()
        ),
    )
    .expect("update config with override");
    cfg.reload().expect("cfg reload");

    let r3 = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload after theme change");
    assert_eq!(r3, ThemeReload::Changed { glass_only: false });
    assert!(
        ro_target.exists(),
        "export must succeed on next theme change"
    );
    assert!(store.last_export_warnings().is_empty());
}
