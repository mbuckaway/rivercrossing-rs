// SPDX-License-Identifier: GPL-3.0-only

//! The workspace maintenance tasks, run as `cargo xtask <task>`.

mod cli;
mod layers;

use std::io::Write as _;
use std::process::{Command, ExitCode, Stdio};

use cli::{MetadataError, Outcome, USAGE};

/// The prefix of every message that this tool writes.
const PREFIX: &str = "layers: ";

/// Run the subcommand that the arguments name.
fn main() -> Result<ExitCode, std::io::Error> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let outcome = cli::run(&arguments, cargo_metadata_json);
    report(&outcome)?;
    Ok(outcome.exit_code())
}

/// Write the outcome's lines to the matching stream.
fn report(outcome: &Outcome) -> Result<(), std::io::Error> {
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    match outcome {
        Outcome::Usage => writeln!(err, "{USAGE}"),
        Outcome::Passed => writeln!(out, "{PREFIX}OK"),
        Outcome::Failed(error) => report_error(&mut err, error),
        Outcome::Violations(lines) => {
            for line in lines {
                writeln!(err, "{PREFIX}{line}")?;
            }
            Ok(())
        }
    }
}

/// Write one failure line and each cause below it.
fn report_error(
    err: &mut impl std::io::Write,
    error: &dyn std::error::Error,
) -> Result<(), std::io::Error> {
    writeln!(err, "{PREFIX}{error}")?;
    let mut cause = error.source();
    while let Some(inner) = cause {
        writeln!(err, "{PREFIX}{inner}")?;
        cause = inner.source();
    }
    Ok(())
}

/// Return the `cargo metadata --format-version 1` output of this workspace.
fn cargo_metadata_json() -> Result<String, MetadataError> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(MetadataError::Spawn)?;
    if !output.status.success() {
        return Err(MetadataError::Failed {
            status: output.status,
        });
    }
    String::from_utf8(output.stdout).map_err(MetadataError::NotUtf8)
}
