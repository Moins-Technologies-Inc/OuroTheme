#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Additional Slice 4 CLI regression tests (`CORE-004`, issue #5).
//!
//! Kept in a separate integration test target so `tests/slice4_cli.rs` stays under the
//! 800-line file cap. Covers:
//! - High-contrast variant `TokenOrigin` gating on `SystemAppearance::contrast` (B2)
//! - Inline-table recognition for `TokenOrigin` (`has_key_2` / `has_key_3`, N3)
//! - Path-traversal refusal in `Command::Check` without loading outside files (N5)
//! - Safe regular-file loading (`O_NOFOLLOW | O_NONBLOCK`, bounded size) across
//!   `Command::Show`, `Command::Check`, and `ThemeStore` (N4)

use ouro_config::{ConfigDirs, OpenOptions, Registry, Store};
use ouro_theme::cli::{Command, ExitCode, run_with};
use ouro_theme::{Contrast, SystemAppearance, ThemeConfig, ThemeReload, ThemeStore};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command as Process, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempEnv {
    root: PathBuf,
}

impl TempEnv {
    fn new(tag: &str) -> Self {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "ouro-theme-s4-extra-{tag}-{}-{id}",
            std::process::id()
        ));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("config/ouro/themes")).expect("mkdir user themes");
        fs::create_dir_all(root.join("share/ouro/themes")).expect("mkdir share themes");
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).expect("chmod root");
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
            ouro_config::app_name!("theme-cli-extra-test"),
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

const HC_VARIANT_ONLY_TOML: &str = r##"
[theme]
name = "hc_demo"
display_name = "High Contrast Demo"
version = 2
modes = ["dark"]

[palette]
ink = "#121A14"
canvas = "#F4F7F2"

[color]
text = "canvas"
panel = "ink"

[variants.high_contrast.palette]
warning = "#FFEE00"
"##;

const INLINE_TABLES_TOML: &str = r##"
color = { text = "#F4F7F2", panel = "#121A14" }
glass = { bar = { radius = 12 } }

[theme]
name = "inline_demo"
display_name = "Inline Tables Demo"
version = 2
modes = ["dark"]
"##;

const OUTSIDE_VALID_TOML: &str = r##"
[theme]
name = "outside"
display_name = "Outside Secret"
version = 2
modes = ["dark"]

[palette]
ink = "#101010"
canvas = "#F8F8F8"

[color]
text = "canvas"
panel = "ink"
"##;

#[test]
fn show_high_contrast_variant_origin_gated_on_system_contrast() {
    let env = TempEnv::new("hc-origin");
    fs::write(env.user_themes().join("hc_demo.toml"), HC_VARIANT_ONLY_TOML)
        .expect("write hc_demo.toml");
    env.write_config(
        r#"
[theme]
name = "hc_demo"
follow_high_contrast = true
"#,
    );
    let store = env.open_store();

    let normal_sys = SystemAppearance {
        contrast: Contrast::Normal,
        ..SystemAppearance::default()
    };
    let mut out_normal = Vec::new();
    let code_normal = run_with(
        Command::Show {
            token: Some("palette.warning"),
        },
        &store,
        &env.search_dirs(),
        normal_sys,
        &mut out_normal,
        |_: &Path| false,
    )
    .expect("show under Normal contrast");
    assert_eq!(code_normal, ExitCode::SUCCESS);
    let line_normal = String::from_utf8(out_normal).expect("utf8");
    let cols_normal: Vec<&str> = line_normal.trim().split('\t').collect();
    assert_eq!(cols_normal.len(), 3, "unexpected output: {line_normal}");
    assert_eq!(cols_normal[0], "palette.warning");
    assert_eq!(
        cols_normal[2], "fallback",
        "HC-only token must report fallback under Normal contrast: {line_normal}"
    );

    let high_sys = SystemAppearance {
        contrast: Contrast::High,
        ..SystemAppearance::default()
    };
    let mut out_high = Vec::new();
    let code_high = run_with(
        Command::Show {
            token: Some("palette.warning"),
        },
        &store,
        &env.search_dirs(),
        high_sys,
        &mut out_high,
        |_: &Path| false,
    )
    .expect("show under High contrast");
    assert_eq!(code_high, ExitCode::SUCCESS);
    let line_high = String::from_utf8(out_high).expect("utf8");
    let cols_high: Vec<&str> = line_high.trim().split('\t').collect();
    assert_eq!(cols_high.len(), 3, "unexpected output: {line_high}");
    assert_eq!(cols_high[0], "palette.warning");
    assert_eq!(
        cols_high[2], "theme",
        "HC-only token must report theme under High contrast: {line_high}"
    );
}

#[test]
fn show_inline_table_reports_theme_origin() {
    let env = TempEnv::new("inline-origin");
    fs::write(
        env.user_themes().join("inline_demo.toml"),
        INLINE_TABLES_TOML,
    )
    .expect("write inline_demo.toml");
    env.write_config(
        r#"
[theme]
name = "inline_demo"
"#,
    );
    let store = env.open_store();

    for token in ["color.text", "glass.bar.radius"] {
        let mut out = Vec::new();
        let code = run_with(
            Command::Show { token: Some(token) },
            &store,
            &env.search_dirs(),
            SystemAppearance::default(),
            &mut out,
            |_: &Path| false,
        )
        .expect("show inline token");
        assert_eq!(code, ExitCode::SUCCESS);
        let line = String::from_utf8(out).expect("utf8");
        let cols: Vec<&str> = line.trim().split('\t').collect();
        assert_eq!(cols.len(), 3, "unexpected output for {token}: {line}");
        assert_eq!(cols[0], token);
        assert_eq!(
            cols[2], "theme",
            "inline table token {token} must report theme origin: {line}"
        );
    }
}

#[test]
fn check_refuses_path_traversal_without_loading_outside_file() {
    let env = TempEnv::new("path-traversal");
    // Valid theme placed directly outside `config/ouro/themes/` (i.e. `../outside.toml`).
    let outside_path = env.root.join("config/ouro/outside.toml");
    fs::write(&outside_path, OUTSIDE_VALID_TOML).expect("write outside.toml");
    // Valid theme placed in a subdirectory (`a/b.toml`).
    let nested_dir = env.user_themes().join("a");
    fs::create_dir_all(&nested_dir).expect("mkdir nested");
    fs::write(nested_dir.join("b.toml"), OUTSIDE_VALID_TOML).expect("write a/b.toml");

    let store = env.open_store();

    for bad_name in ["../outside", "a/b"] {
        let mut out = Vec::new();
        let code = run_with(
            Command::Check {
                name: Some(bad_name),
            },
            &store,
            &env.search_dirs(),
            SystemAppearance::default(),
            &mut out,
            |_: &Path| false,
        )
        .expect("check traversal returns Ok(ExitCode::FAILURE)");
        let text = String::from_utf8(out).expect("utf8");
        assert_eq!(
            code,
            ExitCode::FAILURE,
            "traversal name {bad_name:?} must fail: {text}"
        );
        assert!(
            text.contains("not found"),
            "expected not-found error for {bad_name:?}, got: {text}"
        );
        assert!(
            !text.contains("theme: outside"),
            "must not load outside file for {bad_name:?}, got: {text}"
        );
    }
}

const MAX_THEME_FILE_BYTES: usize = 1024 * 1024;

const SAFE_READ_PROBE_TOML: &str = r##"
[theme]
name = "safe_probe"
display_name = "Safe Read Probe"
version = 2
modes = ["dark"]

[palette]
ink = "#121A14"
canvas = "#F4F7F2"
warning = "#123456"

[color]
text = "canvas"
panel = "ink"
"##;

#[derive(Clone, Copy)]
enum ProbeInput {
    OwnedSymlink,
    Fifo,
    Oversized,
    Ordinary,
}

impl ProbeInput {
    fn tag(self) -> &'static str {
        match self {
            Self::OwnedSymlink => "symlink",
            Self::Fifo => "fifo",
            Self::Oversized => "oversized",
            Self::Ordinary => "ordinary",
        }
    }

    fn accepted(self) -> bool {
        matches!(self, Self::Ordinary)
    }

    fn materialize(self, dir: &Path, path: &Path) {
        match self {
            Self::OwnedSymlink => {
                let target = dir.join("owned_target.data");
                fs::write(&target, SAFE_READ_PROBE_TOML).expect("write symlink target");
                symlink("owned_target.data", path).expect("create owned symlink");
            }
            Self::Fifo => {
                let status = Process::new("/usr/bin/mkfifo")
                    .arg(path)
                    .status()
                    .expect("run /usr/bin/mkfifo");
                assert!(status.success(), "mkfifo failed: {status}");
            }
            Self::Oversized => {
                let mut text = SAFE_READ_PROBE_TOML.to_owned();
                text.push('#');
                text.extend(std::iter::repeat_n(
                    ' ',
                    MAX_THEME_FILE_BYTES + 1 - text.len(),
                ));
                assert!(text.len() > MAX_THEME_FILE_BYTES);
                fs::write(path, text).expect("write oversized theme");
            }
            Self::Ordinary => {
                fs::write(path, SAFE_READ_PROBE_TOML).expect("write ordinary theme");
            }
        }
    }
}

/// Run a file-loading probe in a bounded child test process so a blocking-open
/// regression on a FIFO cannot hang the test runner.
fn run_bounded_probe(test_name: &str, body: impl FnOnce()) {
    const CHILD_ENV: &str = "OURO_THEME_EXTRA_SAFE_READ_CHILD";
    if std::env::var(CHILD_ENV).ok().as_deref() == Some(test_name) {
        body();
        return;
    }
    let mut child = Process::new(std::env::current_exe().expect("current_exe"))
        .args(["--exact", test_name, "--nocapture"])
        .env(CHILD_ENV, test_name)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("spawn bounded probe child");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().expect("try_wait child") {
            assert!(status.success(), "probe {test_name} failed: {status}");
            return;
        }
        if Instant::now() >= deadline {
            drop(child.kill());
            drop(child.wait());
            panic!("probe {test_name} blocked past 10s deadline");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn assert_show_probe(kind: ProbeInput) {
    let env = TempEnv::new(&format!("show-{}", kind.tag()));
    env.write_config("[theme]\nname = \"safe_probe\"\n");
    let theme_path = env.user_themes().join("safe_probe.toml");
    kind.materialize(&env.user_themes(), &theme_path);
    let store = env.open_store();

    let mut out = Vec::new();
    let code = run_with(
        Command::Show {
            token: Some("palette.warning"),
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_: &Path| false,
    )
    .expect("Command::Show returns Ok");
    assert_eq!(code, ExitCode::SUCCESS);
    let line = String::from_utf8(out).expect("utf8");
    let cols: Vec<&str> = line.trim().split('\t').collect();
    assert_eq!(cols.len(), 3, "unexpected show output: {line}");
    assert_eq!(cols[0], "palette.warning");
    if kind.accepted() {
        assert_eq!(
            cols[1], "#123456",
            "ordinary theme file must be loaded by Command::Show: {line}"
        );
        assert_eq!(
            cols[2], "theme",
            "ordinary theme file must report theme provenance: {line}"
        );
    } else {
        assert_ne!(
            cols[1],
            "#123456",
            "Command::Show must refuse {} and fall back to embedded theme: {line}",
            kind.tag()
        );
    }
}

fn assert_check_probe(kind: ProbeInput) {
    let env = TempEnv::new(&format!("check-{}", kind.tag()));
    env.write_config("[theme]\nname = \"safe_probe\"\n");
    let theme_path = env.user_themes().join("safe_probe.toml");
    kind.materialize(&env.user_themes(), &theme_path);
    let store = env.open_store();

    let mut out = Vec::new();
    let code = run_with(
        Command::Check {
            name: Some("safe_probe"),
        },
        &store,
        &env.search_dirs(),
        SystemAppearance::default(),
        &mut out,
        |_: &Path| false,
    )
    .expect("Command::Check returns Ok");
    let text = String::from_utf8(out).expect("utf8");
    if kind.accepted() {
        assert_eq!(
            code,
            ExitCode::SUCCESS,
            "ordinary theme must pass check: {text}"
        );
    } else {
        assert_eq!(
            code,
            ExitCode::FAILURE,
            "Command::Check must refuse {}: {text}",
            kind.tag()
        );
        assert!(
            text.contains("error:"),
            "expected error diagnostic for {}, got: {text}",
            kind.tag()
        );
    }
}

fn assert_store_probe(kind: ProbeInput) {
    let env = TempEnv::new(&format!("store-{}", kind.tag()));
    env.write_config("[theme]\nname = \"safe_probe\"\n");
    let theme_path = env.user_themes().join("safe_probe.toml");
    ProbeInput::Ordinary.materialize(&env.user_themes(), &theme_path);
    let cfg = env.open_store();

    let (mut theme_store, _open_warnings) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), env.search_dirs())
            .expect("open ThemeStore with ordinary theme");
    let initial = theme_store.current();
    assert_eq!(initial.meta.name, "safe_probe");

    fs::remove_file(&theme_path).expect("remove initial ordinary theme");
    kind.materialize(&env.user_themes(), &theme_path);

    let reload = theme_store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload ThemeStore");
    assert_eq!(
        matches!(reload, ThemeReload::Rejected(_)),
        !kind.accepted(),
        "reload result mismatch for {}",
        kind.tag()
    );

    let (reopened, _) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), env.search_dirs())
            .expect("reopen ThemeStore");
    assert_eq!(
        reopened.current().meta.name,
        if kind.accepted() {
            "safe_probe"
        } else {
            "moinstech"
        },
        "open_with_dirs mismatch for {}",
        kind.tag()
    );
    assert_eq!(
        theme_store.list().iter().any(|t| t.name == "safe_probe"),
        kind.accepted(),
        "list() mismatch for {}",
        kind.tag()
    );
}

macro_rules! safe_read_test {
    ($name:ident, $runner:ident, $kind:expr) => {
        #[test]
        fn $name() {
            run_bounded_probe(stringify!($name), || $runner($kind));
        }
    };
}

safe_read_test!(
    show_refuses_owned_symlink,
    assert_show_probe,
    ProbeInput::OwnedSymlink
);
safe_read_test!(
    show_refuses_fifo_without_blocking,
    assert_show_probe,
    ProbeInput::Fifo
);
safe_read_test!(
    show_refuses_oversized_theme,
    assert_show_probe,
    ProbeInput::Oversized
);
safe_read_test!(
    show_loads_ordinary_regular_theme,
    assert_show_probe,
    ProbeInput::Ordinary
);

safe_read_test!(
    check_refuses_owned_symlink,
    assert_check_probe,
    ProbeInput::OwnedSymlink
);
safe_read_test!(
    check_refuses_fifo_without_blocking,
    assert_check_probe,
    ProbeInput::Fifo
);
safe_read_test!(
    check_refuses_oversized_theme,
    assert_check_probe,
    ProbeInput::Oversized
);
safe_read_test!(
    check_loads_ordinary_regular_theme,
    assert_check_probe,
    ProbeInput::Ordinary
);

safe_read_test!(
    store_refuses_owned_symlink,
    assert_store_probe,
    ProbeInput::OwnedSymlink
);
safe_read_test!(
    store_refuses_fifo_without_blocking,
    assert_store_probe,
    ProbeInput::Fifo
);
safe_read_test!(
    store_refuses_oversized_theme,
    assert_store_probe,
    ProbeInput::Oversized
);
safe_read_test!(
    store_loads_ordinary_regular_theme,
    assert_store_probe,
    ProbeInput::Ordinary
);
