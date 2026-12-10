//! Internal fd-relative regular-file reads shared by theme loading and CSS export.
//!
//! The file is opened once with no-follow/nonblocking flags, then checked and
//! read through that same descriptor. Directory anchors may follow ordinary
//! parent symlinks (like a symlinked XDG config directory), matching `Dir::open_user`.
use ouro_config::fs::{Dir, FsOps, Mode, OFlags, RealFs, ResolveFlags, Stat};
use ouro_config::{DecodeErrorKind, TomlFileError};
use std::ffi::{CStr, CString};
use std::io;
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use thiserror::Error;
use toml_edit::Document;

/// Maximum theme file size, including input parsed for CLI provenance (1 MiB).
pub(crate) const MAX_THEME_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Error)]
pub(crate) enum ReadError {
    #[error("cannot open, inspect or read file: {0}")]
    Io(#[from] io::Error),
    #[error("not a regular file")]
    NotRegular,
    #[error("file size {size} exceeds {cap} bytes")]
    TooLarge { size: u64, cap: u64 },
}

/// Open a single name beneath an existing directory and return bounded bytes
/// plus the stat of that opened file (for export's compare-and-replace fingerprint).
pub(crate) fn read_regular_at(
    dir: &Dir,
    name: &CStr,
    cap: u64,
) -> Result<(Vec<u8>, Stat), ReadError> {
    let flags =
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    let resolve = ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS;
    let fd = RealFs.openat2(dir.as_fd(), name, flags, Mode::empty(), resolve)?;
    let stat = RealFs.fstat(fd.as_fd())?;
    if stat.st_mode & 0o170_000 != 0o100_000 {
        return Err(ReadError::NotRegular);
    }
    let size = u64::try_from(stat.st_size)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if size > cap {
        return Err(ReadError::TooLarge { size, cap });
    }
    let mut bytes = Vec::new();
    RealFs
        .read_to_end(fd.as_fd(), &mut bytes, cap)
        .map_err(|source| {
            if source.kind() == io::ErrorKind::FileTooLarge {
                // The opened regular file grew after fstat. This is a lower bound,
                // not the original stat size; the read itself enforces the cap too.
                ReadError::TooLarge {
                    size: cap.saturating_add(1),
                    cap,
                }
            } else {
                ReadError::Io(source)
            }
        })?;
    Ok((bytes, stat))
}

/// Safely read bytes and parse them in memory, retaining spanned diagnostics.
/// Never call `parse_file`: its pinned implementation follows owned symlinks.
pub(crate) fn read_theme_document(path: &Path) -> Result<Document<String>, TomlFileError> {
    let io_error = |source| TomlFileError::Io {
        path: path.to_path_buf(),
        op: "read",
        source,
    };
    let absolute = std::path::absolute(path).map_err(io_error)?;
    let parent = absolute
        .parent()
        .ok_or_else(|| io_error(io::Error::from(io::ErrorKind::InvalidInput)))?;
    let name = absolute
        .file_name()
        .ok_or_else(|| io_error(io::Error::from(io::ErrorKind::InvalidInput)))?;
    let name = CString::new(name.as_bytes())
        .map_err(|e| io_error(io::Error::new(io::ErrorKind::InvalidInput, e)))?;
    let dir = Dir::open_user(&RealFs, parent).map_err(|e| io_error(io::Error::other(e)))?;
    let (bytes, _) =
        read_regular_at(&dir, &name, MAX_THEME_FILE_BYTES).map_err(|error| match error {
            ReadError::Io(source) => io_error(source),
            ReadError::NotRegular => TomlFileError::NotRegularFile {
                path: path.to_path_buf(),
            },
            ReadError::TooLarge { size, cap } => TomlFileError::TooLarge {
                path: path.to_path_buf(),
                size,
                cap,
            },
        })?;
    let text = String::from_utf8(bytes).map_err(|error| {
        let offset = error.utf8_error().valid_up_to();
        TomlFileError::Parse {
            path: path.to_path_buf(),
            line: None,
            col: None,
            span: Some(offset..offset),
            kind: DecodeErrorKind::InvalidUtf8,
        }
    })?;
    // Document owns the original text, unlike DocumentMut; load_spanned_document
    // continues to recover token spans with ouro-config's line_col/key_path_at.
    Document::parse(text.clone()).map_err(|error| {
        let span = error.span();
        let (line, col) = span
            .as_ref()
            .map(|s| ouro_config::toml::line_col(&text, s.start))
            .map_or((None, None), |(l, c)| (Some(l), Some(c)));
        let kind = if error.message().contains("duplicate") {
            DecodeErrorKind::DuplicateKey
        } else if error.message().contains("recursion") {
            DecodeErrorKind::RecursionLimit
        } else {
            DecodeErrorKind::Syntax
        };
        TomlFileError::Parse {
            path: path.to_path_buf(),
            line,
            col,
            span,
            kind,
        }
    })
}
