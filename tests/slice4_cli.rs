#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Slice 4 integration & golden tests: clap-free `ouro_theme::cli` (`CORE-004`, issue #5).
//!
//! Covers `List`, `Show` (all tokens with origins, single token, unknown token error),
//! `Check` (passing, v1->v2 migration warning, invalid/missing theme, contrast failure
//! under `enforce` vs `warn`, glass warn-only), `Tokens` catalogue, and `ExportCss`
//! (stdout, new file, generated-header update, D5 foreign-file refusal, `--force`
//! declined vs confirmed with byte-identical `<path>.bak-<unix>`, and symlink refusal).

use ouro_config::{ConfigDirs, OpenOptions, Registry, Store};
use ouro_theme::cli::{CliError, Command, ExitCode, run, run_with};
use ouro_theme::{
    Colors, CssDialect, ExportError, SystemAppearance, ThemeConfig, moinstech, write_css,
};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempEnv {
    root: PathBuf,
}

impl TempEnv {
    fn new(tag: &str) -> Self {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("ouro-theme-s4-{tag}-{}-{id}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("config/ouro/themes")).expect("mkdir user themes");
        fs::create_dir_all(root.join("share/ouro/themes")).expect("mkdir share themes");
        fs::create_dir_all(root.join("export")).expect("mkdir export");
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).expect("chmod root");
        fs::set_permissions(root.join("export"), fs::Permissions::from_mode(0o700))
            .expect("chmod export");
        Self { root }
    }

    fn config_toml(&self) -> PathBuf {
        self.root.join("config/ouro/config.toml")
    }

    fn user_themes(&self) -> PathBuf {
        self.root.join("config/ouro/themes")
    }

    fn share_themes(&self) -> PathBuf {
        self.root.join("share/ouro/themes")
    }

    fn export_dir(&self) -> PathBuf {
        self.root.join("export")
    }

    fn search_dirs(&self) -> Vec<PathBuf> {
        vec![self.user_themes(), self.share_themes()]
    }

    fn write_config(&self, body: &str) {
        fs::write(self.config_toml(), body).expect("write config.toml");
    }

    fn open_store(&self) -> Store {
        let registry = Registry::builder()
            .with::<ThemeConfig>()
            .build()
            .expect("registry");
        let opts = OpenOptions::user(
            ouro_config::app_name!("theme-cli-test"),
            ConfigDirs::under(&self.root),
        );
        let (store, _) = Store::open(&opts, &registry).expect("open config store");
        store
    }
}

impl Drop for TempEnv {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.root));
    }
}

const MEADOW_TOML: &str = r##"
[theme]
name = "meadow"
display_name = "Meadow"
version = 2
modes = ["dark", "light"]

[palette]
ink = "#121A14"
canvas = "#F4F7F2"
accent = "#44CC77"

[color]
text = "canvas"
panel = "ink / 0.90"
"##;

const SLATE_TOML: &str = r##"
[theme]
name = "slate"
display_name = "Slate System"
version = 2
modes = ["dark"]

[palette]
ink = "#14181E"
canvas = "#F2F5FA"
accent = "#55AAFF"
"##;

const LEGACY_V1_TOML: &str = r##"
[theme]
name = "legacy"
display_name = "Legacy V1"
version = 1
modes = ["dark"]

[glass.bar]
depth = { ratio = 0.25, min = 3.0, max = 8.0 }
"##;

const LOW_CONTRAST_TOML: &str = r##"
[theme]
name = "lowcontrast"
display_name = "Low Contrast"
version = 2
modes = ["dark"]

[palette]
ink = "#171918"
canvas = "#1E201F"
accent = "#FFDD00"

[color]
text = "canvas"
panel = "ink"
"##;

const BROKEN_TOML: &str = r##"
[theme]
name = "broken"
version = 2

[palette]
ink = "#12345"
"##;

fn list_backups(dir: &Path, file_name: &str) -> Vec<PathBuf> {
    let prefix = format!("{file_name}.bak");
    let mut found: Vec<PathBuf> = fs::read_dir(dir)
        .expect("read dir")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|s| s.starts_with(&prefix))
        })
        .collect();
    found.sort();
    found
}

#[test]
fn cli_list_shows_user_system_embedded_with_active_indicator() {
    let env = TempEnv::new("list");
    fs::write(env.user_themes().join("meadow.toml"), MEADOW_TOML).expect("write meadow");
    fs::write(env.share_themes().join("slate.toml"), SLATE_TOML).expect("write slate");

    let store = env.open_store();
    let mut out = Vec::new();
    let code = run_with(
        Command::List,
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .expect("list succeeds");
    assert_eq!(code, ExitCode::SUCCESS);

    let text = String::from_utf8(out).expect("utf8");
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("* moinstech") && l.contains("embedded")),
        "expected active embedded moinstech in:\n{text}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("  meadow") && l.contains("meadow.toml")),
        "expected inactive user meadow in:\n{text}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("  slate") && l.contains("slate.toml")),
        "expected inactive system slate in:\n{text}"
    );

    env.write_config("[theme]\nname = \"meadow\"\n");
    let store2 = env.open_store();
    let mut out2 = Vec::new();
    let code2 = run_with(
        Command::List,
        &store2,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out2,
        |_| false,
    )
    .expect("list succeeds after switch");
    assert_eq!(code2, ExitCode::SUCCESS);
    let text2 = String::from_utf8(out2).expect("utf8");
    assert!(
        text2.lines().any(|l| l.starts_with("* meadow")),
        "expected meadow active in:\n{text2}"
    );
    assert!(
        text2.lines().any(|l| l.starts_with("  moinstech")),
        "expected moinstech inactive in:\n{text2}"
    );
}

#[test]
fn cli_show_all_tokens_reports_theme_override_and_fallback_origins() {
    let env = TempEnv::new("show-all");
    fs::write(env.user_themes().join("meadow.toml"), MEADOW_TOML).expect("write meadow");
    env.write_config(
        "[theme]\nname = \"meadow\"\n\n[theme.overrides.palette]\naccent = \"#FF00AA\"\n\n[theme.overrides.color]\nstatus = \"warning\"\n",
    );

    let store = env.open_store();
    let mut out = Vec::new();
    let code = run_with(
        Command::Show { token: None },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .expect("show all succeeds");
    assert_eq!(code, ExitCode::SUCCESS);

    let text = String::from_utf8(out).expect("utf8");
    assert!(
        text.lines()
            .any(|l| l.starts_with("color.text\t") && l.ends_with("\ttheme")),
        "expected color.text with origin theme in:\n{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("color.status\t") && l.ends_with("\toverride")),
        "expected color.status with origin override in:\n{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("palette.accent\t") && l.ends_with("\toverride")),
        "expected overridden theme-defined palette.accent with origin override in:\n{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.starts_with("color.scrollbar\t") && l.ends_with("\tfallback")),
        "expected color.scrollbar with origin fallback in:\n{text}"
    );

    let mut out2 = Vec::new();
    run_with(
        Command::Show { token: None },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out2,
        |_| false,
    )
    .expect("second show succeeds");
    assert_eq!(
        text.as_bytes(),
        out2.as_slice(),
        "show output must be deterministic"
    );
}

#[test]
fn cli_show_single_token_and_unknown_token_error() {
    let env = TempEnv::new("show-one");
    let store = env.open_store();

    let mut out = Vec::new();
    let target_name = "color.text";
    let code = run_with(
        Command::Show {
            token: Some(target_name),
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .expect("show color.text succeeds");
    assert_eq!(code, ExitCode::SUCCESS);

    let text = String::from_utf8(out).expect("utf8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        1,
        "single-token show must emit exactly one line"
    );
    assert!(lines[0].starts_with("color.text\t"));
    assert!(lines[0].contains("#FAF9F6") || lines[0].contains("#faf9f6"));
    assert!(lines[0].ends_with("\ttheme"));

    let missing_name = "color.does_not_exist";
    let mut err_out = Vec::new();
    let err = run_with(
        Command::Show {
            token: Some(missing_name),
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut err_out,
        |_| false,
    )
    .expect_err("unknown token must error");
    assert!(matches!(err, CliError::UnknownToken { .. }));
    assert!(err.to_string().contains(missing_name));
    assert!(!format!("{:?}", err.trace()).is_empty());
}

#[test]
fn cli_check_passing_theme_and_v1_migration_warning() {
    let env = TempEnv::new("check-pass");
    fs::write(env.user_themes().join("legacy.toml"), LEGACY_V1_TOML).expect("write legacy");
    let store = env.open_store();

    let mut out = Vec::new();
    let code = run_with(
        Command::Check { name: None },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .expect("check moinstech");
    assert_eq!(code, ExitCode::SUCCESS);
    let text = String::from_utf8(out).expect("utf8");
    assert!(text.contains("moinstech"));
    assert!(text.contains("color.text"));
    assert!(text.contains("PASS"));
    assert!(text.contains("warn-only"));

    let mut out_v1 = Vec::new();
    let code_v1 = run_with(
        Command::Check {
            name: Some("legacy"),
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_v1,
        |_| false,
    )
    .expect("check legacy v1");
    assert_eq!(code_v1, ExitCode::SUCCESS);
    let text_v1 = String::from_utf8(out_v1).expect("utf8");
    assert!(
        text_v1.contains("ratio") || text_v1.contains("divide"),
        "expected v1->v2 migration warning in:\n{text_v1}"
    );
}

#[test]
fn cli_check_invalid_and_missing_theme_return_failure() {
    let env = TempEnv::new("check-invalid");
    fs::write(env.user_themes().join("broken.toml"), BROKEN_TOML).expect("write broken");
    let store = env.open_store();

    let mut out = Vec::new();
    let code = run_with(
        Command::Check {
            name: Some("broken"),
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .expect("check broken returns ExitCode::FAILURE");
    assert_eq!(code, ExitCode::FAILURE);
    let text = String::from_utf8(out).expect("utf8");
    assert!(
        text.contains("broken.toml") && text.contains("palette.ink"),
        "expected file path and offending key in:\n{text}"
    );

    let mut out_missing = Vec::new();
    let code_missing = run_with(
        Command::Check {
            name: Some("does_not_exist"),
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_missing,
        |_| false,
    )
    .expect("check missing returns ExitCode::FAILURE");
    assert_eq!(code_missing, ExitCode::FAILURE);
    let text_missing = String::from_utf8(out_missing).expect("utf8");
    assert!(text_missing.contains("does_not_exist"));
}

#[test]
fn cli_check_contrast_failure_under_enforce_vs_warn() {
    let env = TempEnv::new("check-contrast");
    fs::write(
        env.user_themes().join("lowcontrast.toml"),
        LOW_CONTRAST_TOML,
    )
    .expect("write lowcontrast");

    // Under default warn mode: reports warning, exits 0.
    let store_warn = env.open_store();
    let mut out_warn = Vec::new();
    let code_warn = run_with(
        Command::Check {
            name: Some("lowcontrast"),
        },
        &store_warn,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_warn,
        |_| false,
    )
    .expect("check lowcontrast warn");
    assert_eq!(code_warn, ExitCode::SUCCESS);
    let text_warn = String::from_utf8(out_warn).expect("utf8");
    assert!(text_warn.contains("color.text"));
    assert!(text_warn.contains("WARN"));

    // Under enforce mode: non-glass contrast failure -> ExitCode::FAILURE.
    env.write_config("[theme]\ncontrast_check = \"enforce\"\n");
    let store_enforce = env.open_store();
    let mut out_enforce = Vec::new();
    let code_enforce = run_with(
        Command::Check {
            name: Some("lowcontrast"),
        },
        &store_enforce,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_enforce,
        |_| false,
    )
    .expect("check lowcontrast enforce");
    assert_eq!(code_enforce, ExitCode::FAILURE);
    let text_enforce = String::from_utf8(out_enforce).expect("utf8");
    assert!(text_enforce.contains("color.text"));
    assert!(text_enforce.contains("FAIL"));

    // MoinsTech under enforce still passes because glass pairs are warn-only.
    let mut out_mt = Vec::new();
    let code_mt = run_with(
        Command::Check {
            name: Some("moinstech"),
        },
        &store_enforce,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_mt,
        |_| false,
    )
    .expect("check moinstech under enforce");
    assert_eq!(code_mt, ExitCode::SUCCESS);
}

#[test]
fn cli_tokens_prints_generated_catalogue() {
    let env = TempEnv::new("tokens");
    let store = env.open_store();

    let mut out = Vec::new();
    let code = run_with(
        Command::Tokens,
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .expect("tokens succeeds");
    assert_eq!(code, ExitCode::SUCCESS);

    let text = String::from_utf8(out).expect("utf8");
    for meta in Colors::META {
        assert!(
            text.contains(meta.name) && text.contains(meta.css_var),
            "missing colour token {} ({}) in catalogue",
            meta.name,
            meta.css_var
        );
    }
    assert!(text.contains("palette.ink"));
    assert!(text.contains("radius.panel"));
    assert!(text.contains("space.panel_padding"));
    assert!(text.contains("glass.<role>.refraction"));

    // Also exercise top-level `cli::run` for Tokens (no disk side effects).
    let mut out_top = Vec::new();
    let code_top = run(Command::Tokens, &mut out_top).expect("cli::run Tokens");
    assert_eq!(code_top, ExitCode::SUCCESS);
    assert_eq!(text.as_bytes(), out_top.as_slice());
}

#[test]
fn cli_export_css_stdout_matches_write_css_for_both_dialects() {
    let env = TempEnv::new("export-stdout");
    let store = env.open_store();
    let theme = moinstech();

    for dialect in [CssDialect::Gtk4, CssDialect::Gtk3] {
        let mut expected = String::new();
        write_css(&theme, dialect, &mut expected);

        let mut out = Vec::new();
        let code = run_with(
            Command::ExportCss {
                dialect,
                out: None,
                force: false,
            },
            &store,
            &env.search_dirs(),
            SystemAppearance::default(),
            &mut out,
            |_| false,
        )
        .expect("export stdout succeeds");
        assert_eq!(code, ExitCode::SUCCESS);
        assert_eq!(
            String::from_utf8(out).expect("utf8"),
            expected,
            "stdout CSS must match write_css for {dialect:?}"
        );
    }
}

#[test]
fn cli_export_css_file_new_and_generated_header_update() {
    let env = TempEnv::new("export-file");
    let store = env.open_store();
    let target = env.export_dir().join("theme.css");

    let mut out = Vec::new();
    let code = run_with(
        Command::ExportCss {
            dialect: CssDialect::Gtk4,
            out: Some(&target),
            force: false,
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .expect("export new file succeeds");
    assert_eq!(code, ExitCode::SUCCESS);
    let initial_bytes = fs::read(&target).expect("read exported file");
    let mut expected = String::new();
    write_css(&moinstech(), CssDialect::Gtk4, &mut expected);
    assert_eq!(initial_bytes, expected.as_bytes());
    assert!(list_backups(&env.export_dir(), "theme.css").is_empty());

    // Update theme override and re-export over generated-header file -> creates .bak.
    env.write_config("[theme.overrides.palette]\naccent = \"#00CCFF\"\n");
    let store2 = env.open_store();
    let mut out2 = Vec::new();
    let code2 = run_with(
        Command::ExportCss {
            dialect: CssDialect::Gtk4,
            out: Some(&target),
            force: false,
        },
        &store2,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out2,
        |_| false,
    )
    .expect("re-export generated file succeeds");
    assert_eq!(code2, ExitCode::SUCCESS);
    let bak = env.export_dir().join("theme.css.bak");
    assert_eq!(fs::read(&bak).expect("read .bak"), initial_bytes);
    assert_ne!(fs::read(&target).expect("read updated"), initial_bytes);
}

#[test]
fn cli_export_css_foreign_file_d5_refused_declined_and_confirmed() {
    let env = TempEnv::new("export-d5");
    let store = env.open_store();
    let target = env.export_dir().join("user.css");
    let foreign_bytes = b"/* hand-authored user stylesheet */\nwindow { color: #123456; }\n";
    fs::write(&target, foreign_bytes).expect("write foreign file");

    // 1. Without --force: refused cleanly, file untouched, no backup.
    let mut out_refuse = Vec::new();
    let code_refuse = run_with(
        Command::ExportCss {
            dialect: CssDialect::Gtk4,
            out: Some(&target),
            force: false,
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_refuse,
        |_| panic!("confirm must not be called without --force"),
    )
    .expect("foreign refusal returns ExitCode::FAILURE");
    assert_eq!(code_refuse, ExitCode::FAILURE);
    assert_eq!(fs::read(&target).expect("read target"), foreign_bytes);
    assert!(list_backups(&env.export_dir(), "user.css").is_empty());
    assert!(
        String::from_utf8(out_refuse)
            .expect("utf8")
            .contains("--force")
    );

    // 2. With --force, confirmation declined: confirm invoked, nothing written.
    let prompted_decline = AtomicBool::new(false);
    let mut out_decline = Vec::new();
    let code_decline = run_with(
        Command::ExportCss {
            dialect: CssDialect::Gtk4,
            out: Some(&target),
            force: true,
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_decline,
        |p| {
            assert_eq!(p, target.as_path());
            prompted_decline.store(true, Ordering::SeqCst);
            false
        },
    )
    .expect("declined force returns ExitCode::FAILURE");
    assert!(prompted_decline.load(Ordering::SeqCst));
    assert_eq!(code_decline, ExitCode::FAILURE);
    assert_eq!(fs::read(&target).expect("read target"), foreign_bytes);
    assert!(list_backups(&env.export_dir(), "user.css").is_empty());

    // 3. With --force, confirmation accepted: <path>.bak-<unix> byte-identical, target replaced.
    let prompted_accept = AtomicBool::new(false);
    let mut out_accept = Vec::new();
    let code_accept = run_with(
        Command::ExportCss {
            dialect: CssDialect::Gtk4,
            out: Some(&target),
            force: true,
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out_accept,
        |p| {
            assert_eq!(p, target.as_path());
            prompted_accept.store(true, Ordering::SeqCst);
            true
        },
    )
    .expect("confirmed force succeeds");
    assert!(prompted_accept.load(Ordering::SeqCst));
    assert_eq!(code_accept, ExitCode::SUCCESS);

    let backups = list_backups(&env.export_dir(), "user.css");
    assert_eq!(backups.len(), 1, "expected exactly one .bak-<unix> backup");
    let bak_name = backups[0]
        .file_name()
        .and_then(|n| n.to_str())
        .expect("utf8 backup name");
    assert!(
        bak_name.starts_with("user.css.bak-"),
        "expected .bak-<unix>, got {bak_name}"
    );
    assert_eq!(
        fs::read(&backups[0]).expect("read backup"),
        foreign_bytes,
        "backup must be byte-identical to original foreign file"
    );

    let mut expected = String::new();
    write_css(&moinstech(), CssDialect::Gtk4, &mut expected);
    assert_eq!(
        fs::read(&target).expect("read replaced"),
        expected.as_bytes()
    );
}

#[test]
fn cli_export_css_symlink_always_refused() {
    let env = TempEnv::new("export-symlink");
    let store = env.open_store();
    let real_file = env.export_dir().join("real.css");
    let link = env.export_dir().join("link.css");
    fs::write(&real_file, b"/* real */\n").expect("write real");
    symlink(&real_file, &link).expect("create symlink");

    for force in [false, true] {
        let mut out = Vec::new();
        let err = run_with(
            Command::ExportCss {
                dialect: CssDialect::Gtk4,
                out: Some(&link),
                force,
            },
            &store,
            &env.search_dirs(),
            SystemAppearance::default(),
            &mut out,
            |_| panic!("confirm must not be called for symlinks"),
        )
        .expect_err("symlink must be refused");
        assert!(
            matches!(
                err,
                CliError::Export {
                    source: ExportError::SymlinkRefused { .. }
                }
            ),
            "expected SymlinkRefused, got {err:?}"
        );
        assert_eq!(fs::read(&real_file).expect("read real"), b"/* real */\n");
    }
}
