#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Exercises the actual CLI provenance loader, not just its I/O helper.
use super::*;
use crate::file_read::MAX_THEME_FILE_BYTES;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::{
    fs,
    process::{Command as Process, Stdio},
    time::{Duration, Instant},
};

fn probe(kind: &str) {
    let name = format!("cli::file_tests::provenance_{kind}");
    if std::env::var("THEME_PROVENANCE_CHILD").ok().as_deref() != Some(name.as_str()) {
        let mut child = Process::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--nocapture"])
            .env("THEME_PROVENANCE_CHILD", &name)
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success(), "{name}: {status}");
                return;
            }
            if Instant::now() >= deadline {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("provenance loader blocked on {kind}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    let root = std::env::temp_dir().join(format!("theme-provenance-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    let _cleanup = Cleanup(root.clone());
    let target = root.join("theme.toml");
    let mut text = "[palette]\nwarning = \"#123456\"\n".to_owned();
    match kind {
        "owned_symlink" => {
            let regular = root.join("owned.toml");
            fs::write(&regular, &text).unwrap();
            symlink("owned.toml", &target).unwrap();
        }
        "fifo" => {
            assert!(
                Process::new("/usr/bin/mkfifo")
                    .arg(&target)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        "exact_cap" | "over_cap" => {
            text.push('#');
            let len = MAX_THEME_FILE_BYTES as usize + usize::from(kind == "over_cap");
            text.extend(std::iter::repeat_n(' ', len - text.len()));
            fs::write(&target, text).unwrap();
        }
        "ordinary" => {
            fs::write(&target, text).unwrap();
        }
        _ => unreachable!(),
    }
    let source = ThemeSource::File(target.display().to_string());
    let table = load_raw_theme_table(
        &source,
        ThemeMode::Dark,
        &ThemeConfig::default(),
        SystemAppearance::default(),
    );
    assert_eq!(table.is_some(), matches!(kind, "ordinary" | "exact_cap"));
    if let Some(table) = table {
        assert_eq!(
            table
                .get("palette")
                .unwrap()
                .get("warning")
                .unwrap()
                .as_str(),
            Some("#123456")
        );
    }
}
#[test]
fn provenance_owned_symlink() {
    probe("owned_symlink");
}
#[test]
fn provenance_fifo() {
    probe("fifo");
}
#[test]
fn provenance_ordinary() {
    probe("ordinary");
}
#[test]
fn provenance_exact_cap() {
    probe("exact_cap");
}
#[test]
fn provenance_over_cap() {
    probe("over_cap");
}
