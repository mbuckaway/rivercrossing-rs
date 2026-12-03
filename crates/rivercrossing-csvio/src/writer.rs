// SPDX-License-Identifier: GPL-3.0-only

//! The atomic swap that both CSV exporters land their bytes through.
//!
//! The writer stages the payload in a unique same-directory staging sibling
//! and renames it over the destination, so a failed export never truncates a
//! previous file (R-21). The staging file is opened exclusively, so a
//! pre-planted file or symlink at a predicted name is never followed.

use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::CsvIoError;

/// The process-wide counter that keeps one export's staging name apart from
/// another's.
static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Write *bytes* to *path* through a same-directory temporary file.
///
/// # Errors
///
/// Return [`CsvIoError::Io`] when *path* has no file name, when the staging
/// file cannot be created or written, or when the rename fails.
pub(crate) fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), CsvIoError> {
    write_bytes_atomic_with(path, bytes, |from, to| std::fs::rename(from, to))
}

/// Write *bytes* to a sibling staging file, then replace *path* with *rename*.
///
/// The rename is the seam: a test injects a failing one and proves that a
/// pre-existing file survives untouched. Production passes the real rename, so
/// one implementation serves both. A create, write or rename failure removes
/// the staging file (best effort) and leaves the destination alone.
///
/// # Errors
///
/// Return [`CsvIoError::Io`] when *path* has no file name, when the staging
/// file cannot be created or written, or when *rename* fails.
pub(crate) fn write_bytes_atomic_with(
    path: &Path,
    bytes: &[u8],
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), CsvIoError> {
    let temporary = temp_path(path)?;
    let mut file = match create_staging_file(&temporary) {
        Ok(file) => file,
        Err(error) => return Err(CsvIoError::Io(error)),
    };
    if let Err(error) = file.write_all(bytes) {
        remove_temporary(&temporary);
        return Err(CsvIoError::Io(error));
    }
    drop(file);
    if let Err(error) = rename(&temporary, path) {
        remove_temporary(&temporary);
        return Err(CsvIoError::Io(error));
    }
    Ok(())
}

/// Return a unique same-directory staging path for *path*.
///
/// The name carries the process id and a process-wide sequence, so two exports
/// never race for one staging file.
fn temp_path(path: &Path) -> Result<PathBuf, CsvIoError> {
    let Some(name) = path.file_name() else {
        return Err(CsvIoError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "the export path has no file name",
        )));
    };
    let sequence = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let mut temporary = OsString::from(".");
    temporary.push(name);
    temporary.push(format!(".{}.{sequence}.tmp", std::process::id()));
    Ok(path.with_file_name(temporary))
}

/// Create *path* exclusively, refusing an existing file or symlink.
fn create_staging_file(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

/// Remove the staged temporary file after a failed write or rename.
fn remove_temporary(temporary: &Path) {
    // Best effort: the caller already reports the write or rename failure.
    std::fs::remove_file(temporary).ok();
}

#[cfg(test)]
mod tests;
