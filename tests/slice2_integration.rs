#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Slice 2 integration tests: temp HOME + `ouro_config::Store`, theme search path,
//! live hot-reload via `watch_extra`, `glass_only` classification, `Rejected` retaining
//! previous `Arc<Theme>` with `path:line:col`, read-only theme files, missing theme fallback,
//! and in-memory v1->v2 migration + v0 error path.

use ouro_config::{ConfigDirs, OpenOptions, Registry, Store};
use ouro_theme::{
    ColorScheme, Contrast, DepthRule, GlassRole, Rgba, SystemAppearance, ThemeConfig, ThemeMode,
    ThemeReload, ThemeSource, ThemeStore, WarningKind,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempHome {
    root: PathBuf,
}

impl TempHome {
    fn new(tag: &str) -> Self {
        let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("ouro-theme-s2-{tag}-{}-{id}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("config/ouro/themes")).expect("mkdir user themes");
        fs::create_dir_all(root.join("share/ouro/themes")).expect("mkdir share themes");
        Self { root }
    }

    fn config_toml(&self) -> PathBuf {
        self.root.join("config/ouro/config.toml")
    }

    fn user_themes_dir(&self) -> PathBuf {
        self.root.join("config/ouro/themes")
    }

    fn share_themes_dir(&self) -> PathBuf {
        self.root.join("share/ouro/themes")
    }

    fn search_dirs(&self) -> Vec<PathBuf> {
        vec![self.user_themes_dir(), self.share_themes_dir()]
    }

    fn open_config_store(&self) -> Store {
        let registry = Registry::builder()
            .with::<ThemeConfig>()
            .build()
            .expect("registry");
        let opts = OpenOptions::user(
            ouro_config::app_name!("theme-test"),
            ConfigDirs::under(&self.root),
        );
        let (store, _warnings) = Store::open(&opts, &registry).expect("open config store");
        store
    }
}

impl Drop for TempHome {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.root));
    }
}

const MEADOW_THEME: &str = r##"
[theme]
name = "meadow"
display_name = "Meadow"
version = 2
modes = ["dark", "light"]

[palette]
ink = "#121A14"
canvas = "#F4F7F2"
accent = "#44CC77"
surface = "#1C261E"
raised = "#28362B"

[color]
text = "canvas"
panel = "ink / 0.90"
tile_active = "accent"
text_on_accent = "ink"

[glass.tile]
base = "regular"
frost = 6.0
radius = 16
fallback = "raised"

[variants.light.palette]
ink = "#F4F7F2"
canvas = "#121A14"
"##;

#[test]
fn second_fixture_theme_loads_and_lists_with_xdg_precedence() {
    let home = TempHome::new("second-theme");
    fs::write(
        home.share_themes_dir().join("meadow.toml"),
        MEADOW_THEME.replace("#44CC77", "#112233"),
    )
    .expect("write share meadow");
    fs::write(home.user_themes_dir().join("meadow.toml"), MEADOW_THEME).expect("write user meadow");
    fs::write(home.config_toml(), "[theme]\nname = \"meadow\"\n").expect("write config");

    let cfg = home.open_config_store();
    let (store, warnings) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), home.search_dirs())
            .expect("open theme store");

    assert!(
        warnings.iter().all(|w| w.warn_only),
        "unexpected non-warn-only warnings: {warnings:?}"
    );
    let cur = store.current();
    assert_eq!(cur.meta.name, "meadow");
    assert_eq!(cur.palette.accent, Rgba::hex(0x44CC77));
    assert!(matches!(cur.meta.source, ThemeSource::File(_)));

    let listed = store.list();
    assert!(listed.iter().any(|t| t.name == "meadow"));
    assert!(listed.iter().any(|t| t.name == "moinstech"));
}

#[test]
fn live_reload_file_edit_override_and_system_appearance_within_debounce_budget() {
    let home = TempHome::new("live-reload");
    let theme_path = home.user_themes_dir().join("meadow.toml");
    fs::write(&theme_path, MEADOW_THEME).expect("write meadow");
    fs::write(
        home.config_toml(),
        "[config]\nreload_debounce_ms = 50\n[theme]\nname = \"meadow\"\nmode = \"auto\"\n",
    )
    .expect("write config");

    let mut cfg = home.open_config_store();
    let (mut store, _) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), home.search_dirs())
            .expect("open theme store");
    store.register_watches(&mut cfg).expect("register watches");

    // 1. Edit theme file (glass-only change) and wait via watch_extra.
    let before = store.current();
    let started = Instant::now();
    fs::write(
        &theme_path,
        MEADOW_THEME.replace("frost = 6.0", "frost = 11.0"),
    )
    .expect("edit meadow glass");
    let cs = cfg
        .wait_changes(Some(Duration::from_millis(250)))
        .expect("wait_changes")
        .expect("change set fired");
    assert!(
        cs.extra
            .iter()
            .any(|(t, _)| t.as_str() == ThemeStore::WATCH_TAG),
        "expected theme watch tag, got {:?}",
        cs.extra
    );
    let rel = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload glass");
    let elapsed = started.elapsed();
    assert_eq!(rel, ThemeReload::Changed { glass_only: true });
    assert!(
        elapsed <= Duration::from_millis(200),
        "reload took {elapsed:?}, expected within debounce + 50ms budget"
    );
    assert!(!Arc::ptr_eq(&before, &store.current()));
    assert!((store.current().glass.get(GlassRole::Tile).frost - 11.0).abs() < 1e-4);

    // 2. No-op reload returns Unchanged and preserves Arc.
    let cur = store.current();
    assert_eq!(
        store
            .reload(&cfg, SystemAppearance::default())
            .expect("noop"),
        ThemeReload::Unchanged
    );
    assert!(Arc::ptr_eq(&cur, &store.current()));

    // 3. Edit theme.overrides.* in config.toml (glass.tile override -> glass_only).
    fs::write(
        home.config_toml(),
        "[config]\nreload_debounce_ms = 50\n[theme]\nname = \"meadow\"\nmode = \"auto\"\n[theme.overrides.glass.tile]\nfrost = 14.0\n",
    )
    .expect("edit config glass override");
    let _ = cfg
        .wait_changes(Some(Duration::from_millis(250)))
        .expect("wait config change");
    let rel = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload override");
    assert_eq!(rel, ThemeReload::Changed { glass_only: true });
    assert!((store.current().glass.get(GlassRole::Tile).frost - 14.0).abs() < 1e-4);

    // 4. Edit non-glass override -> glass_only: false.
    fs::write(
        home.config_toml(),
        "[config]\nreload_debounce_ms = 50\n[theme]\nname = \"meadow\"\nmode = \"auto\"\n[theme.overrides.palette]\naccent = \"#EE5522\"\n",
    )
    .expect("edit config palette override");
    let _ = cfg
        .wait_changes(Some(Duration::from_millis(250)))
        .expect("wait palette change");
    let rel = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload palette");
    assert_eq!(rel, ThemeReload::Changed { glass_only: false });
    assert_eq!(store.current().palette.accent, Rgba::hex(0xEE5522));

    // 5. SystemAppearance change switches auto dark -> light.
    let rel = store
        .reload(
            &cfg,
            SystemAppearance {
                color_scheme: ColorScheme::Light,
                contrast: Contrast::Normal,
            },
        )
        .expect("reload appearance");
    assert_eq!(rel, ThemeReload::Changed { glass_only: false });
    assert_eq!(store.current().meta.mode, ThemeMode::Light);
}

#[test]
fn broken_file_and_invalid_override_rejected_retaining_previous_arc_and_file_unchanged() {
    let home = TempHome::new("reject-keep");
    let theme_path = home.user_themes_dir().join("meadow.toml");
    fs::write(&theme_path, MEADOW_THEME).expect("write meadow");
    fs::write(home.config_toml(), "[theme]\nname = \"meadow\"\n").expect("write config");

    let mut cfg = home.open_config_store();
    let (mut store, _) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), home.search_dirs())
            .expect("open");
    let good = store.current();

    // Break theme file with an invalid colour on a known line.
    let broken_src = "[theme]\nname = \"meadow\"\nversion = 2\n[palette]\naccent = \"#12345\"\n";
    fs::write(&theme_path, broken_src).expect("write broken");
    let rel = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload broken");
    match rel {
        ThemeReload::Rejected(warnings) => {
            assert!(!warnings.is_empty());
            let joined: String = warnings
                .iter()
                .map(|w| w.message.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            assert!(
                joined.contains("meadow.toml:") && joined.contains("palette.accent"),
                "expected path:line:col and token in warning, got: {joined}"
            );
        }
        other => panic!("expected Rejected, got {other:?}"),
    }
    assert!(Arc::ptr_eq(&good, &store.current()));
    // Read-only rule: broken theme file on disk is never rewritten.
    assert_eq!(fs::read_to_string(&theme_path).expect("read"), broken_src);

    // Restore valid theme file, then break via invalid theme.overrides.
    fs::write(&theme_path, MEADOW_THEME).expect("restore meadow");
    fs::write(
        home.config_toml(),
        "[theme]\nname = \"meadow\"\n[theme.overrides.palette]\nink = \"#nothex\"\n",
    )
    .expect("write bad override");
    let _ = cfg.reload().expect("reload cfg");
    let rel = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload bad override");
    assert!(matches!(rel, ThemeReload::Rejected(_)));
    assert!(Arc::ptr_eq(&good, &store.current()));
}

#[test]
fn missing_theme_falls_back_on_open_and_rejects_on_reload() {
    let home = TempHome::new("missing");
    fs::write(home.config_toml(), "[theme]\nname = \"ghost\"\n").expect("write config");
    let mut cfg = home.open_config_store();
    let (mut store, warnings) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), home.search_dirs())
            .expect("open falls back to moinstech");
    assert_eq!(store.current().meta.name, "moinstech");
    assert!(
        warnings
            .iter()
            .any(|w| w.kind == WarningKind::ThemeNotFound)
    );

    // Switch to meadow, then ask for another missing theme -> Rejected, keeps meadow.
    fs::write(home.user_themes_dir().join("meadow.toml"), MEADOW_THEME).expect("write meadow");
    fs::write(home.config_toml(), "[theme]\nname = \"meadow\"\n").expect("write config");
    let _ = cfg.reload().expect("reload cfg");
    assert_eq!(
        store
            .reload(&cfg, SystemAppearance::default())
            .expect("load meadow"),
        ThemeReload::Changed { glass_only: false }
    );
    let meadow = store.current();

    fs::write(home.config_toml(), "[theme]\nname = \"still-missing\"\n").expect("write config");
    let _ = cfg.reload().expect("reload cfg");
    let rel = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload missing");
    assert!(matches!(rel, ThemeReload::Rejected(_)));
    assert!(Arc::ptr_eq(&meadow, &store.current()));
}

#[test]
fn in_memory_v1_migration_and_v0_error_never_rewrite_disk_files() {
    let home = TempHome::new("migrate-disk");
    let v1_path = home.user_themes_dir().join("legacy.toml");
    let v1_src = r##"[theme]
name = "legacy"
display_name = "Legacy"
version = 1
modes = ["dark"]

[glass.bar]
base = "regular"
depth = { ratio = 0.5, min = 4.0, max = 14.0 }
tint = "ink / 0.55"
radius = 19
fallback = "ink / 0.90"
"##;
    fs::write(&v1_path, v1_src).expect("write v1");
    fs::write(home.config_toml(), "[theme]\nname = \"legacy\"\n").expect("write config");

    let mut cfg = home.open_config_store();
    let (mut store, warnings) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), home.search_dirs())
            .expect("open migrated v1");
    assert_eq!(
        store.current().glass.get(GlassRole::Bar).depth,
        DepthRule::Divide {
            by: 2.0,
            min: 4.0,
            max: 14.0,
        }
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.kind == WarningKind::MigratedToken)
    );
    assert_eq!(fs::read_to_string(&v1_path).expect("read v1"), v1_src);

    // Now test failing version-0 migration on disk: Rejected, previous kept, file untouched.
    let v0_path = home.user_themes_dir().join("v0.toml");
    let v0_src = "[theme]\nname = \"v0\"\nversion = 0\n";
    fs::write(&v0_path, v0_src).expect("write v0");
    fs::write(home.config_toml(), "[theme]\nname = \"v0\"\n").expect("write config");
    let _ = cfg.reload().expect("reload cfg");
    let prev = store.current();
    let rel = store
        .reload(&cfg, SystemAppearance::default())
        .expect("reload v0");
    assert!(matches!(rel, ThemeReload::Rejected(_)));
    assert!(Arc::ptr_eq(&prev, &store.current()));
    assert_eq!(fs::read_to_string(&v0_path).expect("read v0"), v0_src);
    let _ = Path::new(&v0_path);
}

#[test]
fn path_traversal_and_symlink_theme_names_are_refused() {
    let home = TempHome::new("traversal");

    // Valid theme files placed outside themes/, in a nested subdir, and with a literal backslash.
    let outside_path = home.root.join("config/ouro/outside.toml");
    fs::write(
        &outside_path,
        MEADOW_THEME.replace("name = \"meadow\"", "name = \"outside\""),
    )
    .expect("write outside theme");

    let nested_dir = home.user_themes_dir().join("sub");
    fs::create_dir_all(&nested_dir).expect("mkdir sub");
    fs::write(
        nested_dir.join("nested.toml"),
        MEADOW_THEME.replace("name = \"meadow\"", "name = \"nested\""),
    )
    .expect("write nested theme");

    fs::write(
        home.user_themes_dir().join("a\\b.toml"),
        MEADOW_THEME.replace("name = \"meadow\"", "name = \"backslash\""),
    )
    .expect("write backslash theme");

    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside_path, home.user_themes_dir().join("linked.toml"))
        .expect("symlink theme");

    let mut bad_names = vec!["../outside", "sub/nested", "a\\b"];
    #[cfg(unix)]
    bad_names.push("linked");

    for bad in &bad_names {
        let escaped = bad.replace('\\', "\\\\");
        fs::write(
            home.config_toml(),
            format!("[theme]\nname = \"{escaped}\"\n"),
        )
        .expect("write bad config");
        let cfg = home.open_config_store();
        let (store, warnings) =
            ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), home.search_dirs())
                .expect("open refuses traversal and falls back to moinstech");
        assert_eq!(
            store.current().meta.name,
            "moinstech",
            "open_with_dirs must not load {bad}"
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.kind == WarningKind::ThemeNotFound),
            "expected ThemeNotFound on open for {bad}, got {warnings:?}"
        );
    }

    // Start from a valid loaded theme and verify reload refuses every traversal/symlink name.
    fs::write(home.user_themes_dir().join("meadow.toml"), MEADOW_THEME).expect("write meadow");
    fs::write(home.config_toml(), "[theme]\nname = \"meadow\"\n").expect("write meadow config");
    let mut cfg = home.open_config_store();
    let (mut store, _) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), home.search_dirs())
            .expect("open meadow");
    let prev = store.current();
    assert_eq!(prev.meta.name, "meadow");

    for bad in &bad_names {
        let escaped = bad.replace('\\', "\\\\");
        fs::write(
            home.config_toml(),
            format!("[theme]\nname = \"{escaped}\"\n"),
        )
        .expect("write bad reload config");
        let _ = cfg.reload().expect("reload cfg");
        let rel = store
            .reload(&cfg, SystemAppearance::default())
            .expect("reload refuses traversal");
        match rel {
            ThemeReload::Rejected(warnings) => {
                assert!(
                    warnings
                        .iter()
                        .any(|w| w.kind == WarningKind::ThemeNotFound),
                    "expected ThemeNotFound on reload for {bad}, got {warnings:?}"
                );
            }
            other => panic!("expected Rejected for {bad}, got {other:?}"),
        }
        assert!(
            Arc::ptr_eq(&prev, &store.current()),
            "reload must keep previous theme Arc for {bad}"
        );
    }
}
