#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
//! Real CLI/store file-loading regressions, including bounded FIFO probes.
use ouro_config::{ConfigDirs, OpenOptions, Registry, Store};
use ouro_theme::cli::{Command, ExitCode, run_with};
use ouro_theme::{SystemAppearance, ThemeConfig, ThemeStore};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::{
    fs,
    path::PathBuf,
    process::{Command as Process, Stdio},
    time::{Duration, Instant},
};

const CAP: usize = 1024 * 1024;
const VALID: &str = "[theme]\nname = \"probe\"\nversion = 2\nmodes = [\"dark\"]\n[palette]\nwarning = \"#123456\"\n";
struct Fixture {
    root: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("theme-nofollow-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir_all(root.join("config/ouro/themes")).unwrap();
        fs::write(
            root.join("config/ouro/config.toml"),
            "[theme]\nname = \"probe\"\n",
        )
        .unwrap();
        Self { root }
    }
    fn dir(&self) -> PathBuf {
        self.root.join("config/ouro/themes")
    }
    fn path(&self) -> PathBuf {
        self.dir().join("probe.toml")
    }
    fn cfg(&self) -> Store {
        let reg = Registry::builder().with::<ThemeConfig>().build().unwrap();
        Store::open(
            &OpenOptions::user(
                ouro_config::app_name!("theme-read-test"),
                ConfigDirs::under(&self.root),
            ),
            &reg,
        )
        .unwrap()
        .0
    }
    fn input(&self, kind: &str) {
        match kind {
            "symlink" => {
                let target = self.dir().join("owned.data");
                fs::write(&target, VALID).unwrap();
                symlink("owned.data", self.path()).unwrap();
            }
            "fifo" => {
                assert!(
                    Process::new("/usr/bin/mkfifo")
                        .arg(self.path())
                        .status()
                        .unwrap()
                        .success()
                );
            }
            "ordinary" => {
                fs::write(self.path(), VALID).unwrap();
            }
            "cap" => {
                let mut text = VALID.to_owned();
                text.push('#');
                text.extend(std::iter::repeat_n(' ', CAP - text.len()));
                assert_eq!(text.len(), CAP);
                fs::write(self.path(), text).unwrap();
            }
            "oversize" => {
                let mut text = VALID.to_owned();
                text.push('#');
                text.extend(std::iter::repeat_n(' ', CAP + 1 - text.len()));
                fs::write(self.path(), text).unwrap();
            }
            _ => unreachable!(),
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

// Each probe is isolated in a child test process; a blocking-open mutant cannot
// strand a thread in the suite. Kill and reap on deadline before failing.
fn bounded(name: &str, body: impl FnOnce()) {
    if std::env::var("THEME_READ_CHILD").ok().as_deref() == Some(name) {
        body();
        return;
    }
    let mut child = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture"])
        .env("THEME_READ_CHILD", name)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success(), "child {name} failed: {status}");
            break;
        }
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("file-loading probe {name} blocked");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
fn check(kind: &str) {
    let f = Fixture::new();
    f.input(kind);
    let mut out = Vec::new();
    let code = run_with(
        Command::Check {
            name: Some("probe"),
        },
        &f.cfg(),
        &[f.dir()],
        SystemAppearance::default(),
        &mut out,
        |_| false,
    )
    .unwrap();
    let accept = matches!(kind, "ordinary" | "cap");
    assert_eq!(
        code,
        if accept {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        },
        "{}",
        String::from_utf8_lossy(&out)
    );
}
fn store(kind: &str) {
    let f = Fixture::new();
    f.input("ordinary");
    let cfg = f.cfg();
    let (mut theme, _) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), vec![f.dir()]).unwrap();
    let old = theme.current();
    assert_eq!(old.meta.name, "probe");
    fs::remove_file(f.path()).unwrap();
    f.input(kind);
    let result = theme.reload(&cfg, SystemAppearance::default()).unwrap();
    let accept = matches!(kind, "ordinary" | "cap");
    assert_eq!(
        matches!(result, ouro_theme::ThemeReload::Rejected(_)),
        !accept
    );
    assert!(std::sync::Arc::ptr_eq(&old, &theme.current()));
    let (opened, _) =
        ThemeStore::open_with_dirs(&cfg, SystemAppearance::default(), vec![f.dir()]).unwrap();
    assert_eq!(
        opened.current().meta.name,
        if accept { "probe" } else { "moinstech" }
    );
    assert_eq!(
        theme.list().iter().any(|x| x.name == "probe"),
        accept,
        "list must not follow owned symlink or read special/oversized file"
    );
}
macro_rules! probe {
    ($name:ident, $path:ident, $kind:literal) => {
        #[test]
        fn $name() {
            bounded(stringify!($name), || $path($kind));
        }
    };
}
probe!(check_owned_symlink, check, "symlink");
probe!(check_fifo, check, "fifo");
probe!(check_ordinary, check, "ordinary");
probe!(check_exact_cap, check, "cap");
probe!(check_over_cap, check, "oversize");
probe!(store_owned_symlink, store, "symlink");
probe!(store_fifo, store, "fifo");
probe!(store_ordinary, store, "ordinary");
probe!(store_exact_cap, store, "cap");
probe!(store_over_cap, store, "oversize");
