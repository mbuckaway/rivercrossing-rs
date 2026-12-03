// SPDX-License-Identifier: GPL-3.0-only

//! The testable core of `cargo xtask`: the argument gate and the outcome of the layering check.
//!
//! `main.rs` reads the arguments and the metadata, then prints what [`run`] returns. The gate and
//! the failure handling live here, so a unit test drives every branch without running cargo.

use std::process::{ExitCode, ExitStatus};

use thiserror::Error;

use crate::layers::{self, LayersError};

#[cfg(test)]
mod tests;

/// The exit code of a failed check.
const FAILURE: u8 = 1;

/// The exit code of an unknown subcommand.
const USAGE_ERROR: u8 = 2;

/// The only subcommand that this tool runs.
const LAYERS_TASK: &str = "layers";

/// The usage line that a refused argument list prints.
pub(crate) const USAGE: &str = "usage: cargo xtask layers";

/// A failure while acquiring the `cargo metadata` output.
#[derive(Debug, Error)]
pub(crate) enum MetadataError {
    /// `cargo metadata` could not be started.
    #[error("cannot run cargo metadata")]
    Spawn(#[source] std::io::Error),
    /// `cargo metadata` exited with a failure status.
    #[error("cargo metadata failed with {status}")]
    Failed {
        /// The status that cargo exited with.
        status: ExitStatus,
    },
    /// `cargo metadata` wrote output that is not UTF-8.
    #[error("cargo metadata wrote output that is not UTF-8")]
    NotUtf8(#[source] std::string::FromUtf8Error),
}

/// A failure that stops the layering check before it can list a violation.
#[derive(Debug, Error)]
pub(crate) enum CheckError {
    /// The metadata command failed.
    #[error(transparent)]
    Metadata(#[from] MetadataError),
    /// The metadata is not the document that the check expects.
    #[error(transparent)]
    Layers(#[from] LayersError),
}

/// What one `cargo xtask` invocation asks the shell to print and return.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// The arguments name no task, or more than one.
    Usage,
    /// The workspace obeys the layering rule.
    Passed,
    /// The check stopped before it could list a violation.
    Failed(CheckError),
    /// The workspace breaks the rule in these sorted report lines.
    Violations(Vec<String>),
}

impl Outcome {
    /// Return the process exit code for this outcome.
    pub(crate) fn exit_code(&self) -> ExitCode {
        match self {
            Self::Passed => ExitCode::SUCCESS,
            Self::Violations(_) | Self::Failed(_) => ExitCode::from(FAILURE),
            Self::Usage => ExitCode::from(USAGE_ERROR),
        }
    }
}

/// Return the outcome of one `cargo xtask` invocation.
///
/// *metadata* returns the `cargo metadata --format-version 1` output. `main` passes the real
/// command and a unit test passes a fixed document, so the gate and each failure path run
/// without cargo.
pub(crate) fn run(
    args: &[String],
    metadata: impl FnOnce() -> Result<String, MetadataError>,
) -> Outcome {
    if !matches!(args, [task] if task.as_str() == LAYERS_TASK) {
        return Outcome::Usage;
    }
    let checked = metadata()
        .map_err(CheckError::from)
        .and_then(|json| layers::violations(&json).map_err(CheckError::from));
    match checked {
        Err(error) => Outcome::Failed(error),
        Ok(violations) if violations.is_empty() => Outcome::Passed,
        Ok(violations) => Outcome::Violations(violations),
    }
}
