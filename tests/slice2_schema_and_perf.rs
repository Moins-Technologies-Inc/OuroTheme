#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! Slice 2 schema, role vocabulary (acceptance 10) and resolution-latency (acceptance 6) tests.

use ouro_config::{ConfigDirs, EnumMap, OpenOptions, Registry, Store};
use ouro_theme::{
    ContrastCheckMode, MOINSTECH_TOML, ResolveOptions, SurfaceRole, SystemAppearance, ThemeConfig,
    ThemeSource, ThemeStore, load_toml_with_options,
};
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static SEQ: AtomicU64 = AtomicU64::new(0);

ouro_config::section_type! {
    /// Test surface look settings mirroring CORE-001 `render.surfaces.<SurfaceRole>`.
    pub struct TestSurfaceLook {
        /// Render look name.
        look: String = String::from("solid");
    }
}

ouro_config::section! {
    /// Test render section exercising `EnumMap<SurfaceRole, _>` (CORE-004 acceptance 10).
    pub struct TestRenderConfig in "render" (version = 1) {
        /// Per-surface look overrides keyed strictly by `SurfaceRole`.
        surfaces: EnumMap<SurfaceRole, TestSurfaceLook> = EnumMap::EMPTY, reload = hot;
    }
}

#[test]
fn surface_role_all_matches_interfaces_md() {
    let names: Vec<&str> = SurfaceRole::ALL.iter().map(|r| r.name()).collect();
    assert_eq!(names, vec!["bar", "panel", "popup", "tooltip", "osd"]);
}

#[test]
fn render_surfaces_tile_warned_or_rejected_under_strict_while_theme_overrides_glass_tile_accepted()
{
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let root =
        std::env::temp_dir().join(format!("ouro-theme-s2-roles-{}-{id}", std::process::id()));
    drop(fs::remove_dir_all(&root));
    fs::create_dir_all(root.join("config/ouro")).expect("mkdir");

    let registry = Registry::builder()
        .with::<ThemeConfig>()
        .with::<TestRenderConfig>()
        .build()
        .expect("registry");

    // 1. Non-strict: render.surfaces.tile is rejected with a warning, while
    //    theme.overrides.glass.tile is accepted.
    fs::write(
        root.join("config/ouro/config.toml"),
        "[render.surfaces.tile]\nlook = \"glass\"\n[theme.overrides.glass.tile]\nfrost = 9.0\n",
    )
    .expect("write config");
    let opts = OpenOptions::user(
        ouro_config::app_name!("roles-test"),
        ConfigDirs::under(&root),
    );
    let (store, warnings) = Store::open(&opts, &registry).expect("non-strict opens with warning");
    assert!(
        warnings.iter().any(|w| matches!(
            w,
            ouro_config::ConfigWarning::Broken { key: Some(k), .. }
                if k.to_string().starts_with("render.surfaces.tile")
        )),
        "expected warning for render.surfaces.tile, got {warnings:?}"
    );
    let render_cfg = store.get::<TestRenderConfig>().expect("render section");
    assert!(
        render_cfg.surfaces().is_empty(),
        "render.surfaces.tile must not be loaded into EnumMap<SurfaceRole, _>"
    );
    let theme_cfg = store.get::<ThemeConfig>().expect("theme section");
    assert!(
        theme_cfg
            .overrides()
            .glass
            .get(ouro_theme::GlassRole::Tile)
            .is_some()
    );

    // 2. Under config.strict = true, render.surfaces.tile is still refused and warned
    //    (User trust retains defaults and reports the rejection in warnings).
    fs::write(
        root.join("config/ouro/config.toml"),
        "[config]\nstrict = true\n[render.surfaces.tile]\nlook = \"glass\"\n",
    )
    .expect("write strict config");
    match Store::open(&opts, &registry) {
        Err(_) => {}
        Ok((strict_store, strict_warnings)) => {
            assert!(
                strict_warnings.iter().any(|w| matches!(
                    w,
                    ouro_config::ConfigWarning::Broken { key: Some(k), .. }
                        if k.to_string().starts_with("render.surfaces.tile")
                )),
                "expected strict warning/rejection for render.surfaces.tile, got {strict_warnings:?}"
            );
            assert!(
                strict_store
                    .get::<TestRenderConfig>()
                    .expect("render")
                    .surfaces()
                    .is_empty()
            );
        }
    }

    // 3. Strict with only theme.overrides.glass.tile succeeds cleanly with zero warnings.
    fs::write(
        root.join("config/ouro/config.toml"),
        "[config]\nstrict = true\n[theme.overrides.glass.tile]\nfrost = 9.0\n",
    )
    .expect("write strict valid config");
    let (store_ok, warnings_ok) =
        Store::open(&opts, &registry).expect("theme.overrides.glass.tile accepted under strict");
    assert!(
        !warnings_ok
            .iter()
            .any(|w| format!("{w:?}").contains("theme") || format!("{w:?}").contains("render")),
        "unexpected theme/render warnings: {warnings_ok:?}"
    );
    assert!(
        store_ok
            .get::<ThemeConfig>()
            .expect("theme cfg")
            .overrides()
            .glass
            .get(ouro_theme::GlassRole::Tile)
            .is_some()
    );

    drop(fs::remove_dir_all(&root));
}

#[cfg(feature = "schema")]
#[test]
fn schema_rejects_render_surfaces_tile_and_accepts_theme_overrides_glass_tile() {
    let registry = Registry::builder()
        .with::<ThemeConfig>()
        .with::<TestRenderConfig>()
        .build()
        .expect("registry");
    let doc = ouro_config::schema_json(&registry, None);

    let defs = doc.get("definitions").and_then(|v| v.as_object());
    macro_rules! resolve_ref {
        ($node:expr) => {{
            let n = $node;
            let ref_name = n
                .get("$ref")
                .and_then(|v| v.as_str())
                .or_else(|| {
                    n.get("allOf").and_then(|v| v.as_array()).and_then(|arr| {
                        arr.iter()
                            .find_map(|item| item.get("$ref").and_then(|r| r.as_str()))
                    })
                })
                .and_then(|r| r.strip_prefix("#/definitions/"));
            if let Some(name) = ref_name
                && let Some(d) = defs.and_then(|m| m.get(name))
            {
                d
            } else {
                n
            }
        }};
    }

    let render_surfaces = resolve_ref!(&doc["properties"]["render"]["properties"]["surfaces"]);
    assert_eq!(render_surfaces["additionalProperties"], false);
    assert!(render_surfaces["properties"].get("tile").is_none());
    assert!(render_surfaces["properties"].get("panel").is_some());

    let theme_overrides = resolve_ref!(&doc["properties"]["theme"]["properties"]["overrides"]);
    let theme_glass = resolve_ref!(&theme_overrides["properties"]["glass"]);
    assert_eq!(theme_glass["additionalProperties"], false);
    assert!(theme_glass["properties"].get("tile").is_some());
    assert!(theme_glass["properties"].get("bar").is_some());
}

#[test]
fn resolution_latency_under_half_millisecond_and_shared_arc() {
    let opts = ResolveOptions {
        contrast_check: ContrastCheckMode::Warn,
        ..ResolveOptions::default()
    };
    let _ = load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &opts).expect("warmup");

    let iters = 200u32;
    let start = Instant::now();
    for _ in 0..iters {
        let out =
            load_toml_with_options(MOINSTECH_TOML, ThemeSource::Embedded, &opts).expect("resolve");
        std::hint::black_box(out.theme.fingerprint());
    }
    let avg_us = start.elapsed().as_micros() / u128::from(iters);
    // In release builds assert the strict < 0.5 ms (500 us) acceptance budget;
    // in unoptimized debug builds assert a generous < 5 ms sanity ceiling.
    let budget_us: u128 = if cfg!(debug_assertions) { 5_000 } else { 500 };
    assert!(
        avg_us < budget_us,
        "average resolution took {avg_us} us, budget is < {budget_us} us"
    );

    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!("ouro-theme-s2-arc-{}-{id}", std::process::id()));
    drop(fs::remove_dir_all(&root));
    let registry = Registry::builder()
        .with::<ThemeConfig>()
        .build()
        .expect("registry");
    let (cfg, _) = Store::open(
        &OpenOptions::user(ouro_config::app_name!("arc-test"), ConfigDirs::under(&root)),
        &registry,
    )
    .expect("open cfg");
    let (store, _) = ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), Vec::new())
        .expect("open store");
    let a = store.current();
    let b = store.current();
    assert!(Arc::ptr_eq(&a, &b));
    drop(fs::remove_dir_all(&root));
}
