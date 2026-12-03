// SPDX-License-Identifier: GPL-3.0-only

//! The bundled user guide: the embedded page, its per-user copy and the browser launch.
//!
//! The guide ships inside the binary and is written to the per-user config directory on demand, so
//! Help ▸ User Guide never depends on a file the installer forgot. The browser launch sits behind
//! [`BrowserLauncher`] so a test can assert the written path without starting a real browser.

use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The guide page's file name inside the per-user config directory.
pub(crate) const USER_GUIDE_FILE: &str = "user-guide.html";

/// The bundled guide page.
pub(crate) const USER_GUIDE: &str = include_str!("../../../../docs/user-guide.html");

/// Why the bundled guide could not be written.
#[derive(Debug)]
pub(crate) enum GuideError {
    /// The per-user directory could not be created.
    Create {
        /// The directory that could not be created.
        path: PathBuf,
        /// The system's own refusal.
        source: std::io::Error,
    },
    /// The guide page could not be written.
    Write {
        /// The page path that could not be written.
        path: PathBuf,
        /// The system's own refusal.
        source: std::io::Error,
    },
}

impl std::fmt::Display for GuideError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Create { path, source } => {
                write!(formatter, "cannot create {}: {source}", path.display())
            }
            Self::Write { path, source } => {
                write!(formatter, "cannot write {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for GuideError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Create { source, .. } | Self::Write { source, .. } => Some(source),
        }
    }
}

/// Why the platform opener could not start.
#[derive(Debug)]
pub(crate) enum LaunchError {
    /// The platform opener reported its own sentence.
    Spawn {
        /// The opener's sentence.
        message: String,
    },
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Spawn { message } => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for LaunchError {}

/// Open *path* with the platform's default handler.
///
/// This is the same `craft` opener the export previews use, so the guide and a preview open
/// alike. The path goes through `to_string_lossy` exactly as the preview route does.
///
/// # Errors
///
/// Return [`LaunchError::Spawn`] when the opener cannot start.
pub(crate) fn open_in_browser(path: &Path) -> Result<(), LaunchError> {
    craft::platform::open::open_external(&path.to_string_lossy())
        .map_err(|message| LaunchError::Spawn { message })
}

/// Write the bundled guide into *directory* and return the written path.
///
/// The app passes the directory that holds its settings file, which is the per-user config
/// directory (`default_settings_path`'s parent, `config_dir_for(...)`, in production).
///
/// # Errors
///
/// Return [`GuideError::Create`] when the directory cannot be created, and
/// [`GuideError::Write`] when the page cannot be written.
pub(crate) fn write_user_guide(directory: &Path) -> Result<PathBuf, GuideError> {
    std::fs::create_dir_all(directory).map_err(|source| GuideError::Create {
        path: directory.to_path_buf(),
        source,
    })?;
    let path = directory.join(USER_GUIDE_FILE);
    std::fs::write(&path, USER_GUIDE).map_err(|source| GuideError::Write {
        path: path.clone(),
        source,
    })?;
    Ok(path)
}

/// The browser that opens the written guide.
#[cfg_attr(test, mockall::automock)]
pub(crate) trait BrowserLauncher: std::fmt::Debug {
    /// Open *path* with the user's default handler.
    ///
    /// # Errors
    ///
    /// Return [`LaunchError::Spawn`] when the opener cannot start.
    fn open(&self, path: &Path) -> Result<(), LaunchError>;
}

/// The real launcher: the platform opener over [`open_in_browser`].
#[derive(Debug)]
pub(crate) struct SystemLauncher;

impl BrowserLauncher for SystemLauncher {
    fn open(&self, path: &Path) -> Result<(), LaunchError> {
        open_in_browser(path)
    }
}
