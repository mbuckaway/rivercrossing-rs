// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the argument gate and the outcome of one `cargo xtask` invocation.

use std::process::ExitCode;

use super::{CheckError, MetadataError, Outcome, run};
use crate::layers::LayersError;

/// A metadata document whose packages declare no forbidden dependency.
const CLEAN: &str = r#"{ "packages": [] }"#;

/// A metadata document whose one package declares `eframe` under `crates/`.
const WITH_EFRAME: &str = r#"{
  "packages": [
    {
      "name": "cards",
      "manifest_path": "/work/crates/cards/Cargo.toml",
      "dependencies": [{ "name": "eframe", "kind": null }]
    }
  ]
}"#;

/// Wrap the argument spellings as the binary receives them after the program name.
fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// Return the metadata document *json* as a successful `cargo metadata` run.
fn metadata_ok(json: &'static str) -> impl FnOnce() -> Result<String, MetadataError> {
    move || Ok(json.to_owned())
}

/// Return the failure of a cargo that cannot start.
fn cargo_missing() -> Result<String, MetadataError> {
    Err(MetadataError::Spawn(std::io::Error::other(
        "cargo is not installed",
    )))
}

#[test]
fn test_cli_layers_with_clean_metadata_returns_passed() {
    // Arrange
    let arguments = args(&["layers"]);

    // Act
    let outcome = run(&arguments, metadata_ok(CLEAN));

    // Assert
    assert!(matches!(outcome, Outcome::Passed));
}

#[test]
fn test_cli_with_no_argument_returns_usage() {
    // Arrange
    let arguments = args(&[]);

    // Act
    let outcome = run(&arguments, metadata_ok(CLEAN));

    // Assert
    assert!(matches!(outcome, Outcome::Usage));
}

#[test]
fn test_cli_unknown_task_returns_usage() {
    // Arrange
    let arguments = args(&["check"]);

    // Act
    let outcome = run(&arguments, metadata_ok(CLEAN));

    // Assert
    assert!(matches!(outcome, Outcome::Usage));
}

#[test]
fn test_cli_layers_with_an_extra_argument_returns_usage() {
    // Arrange
    let arguments = args(&["layers", "--verbose"]);

    // Act
    let outcome = run(&arguments, metadata_ok(CLEAN));

    // Assert
    assert!(matches!(outcome, Outcome::Usage));
}

#[test]
fn test_cli_metadata_failure_returns_the_metadata_failure() {
    // Arrange
    let arguments = args(&["layers"]);

    // Act
    let outcome = run(&arguments, cargo_missing);

    // Assert
    let Outcome::Failed(CheckError::Metadata(MetadataError::Spawn(error))) = outcome else {
        panic!("a cargo that cannot start is a metadata failure");
    };
    assert_eq!(error.kind(), std::io::ErrorKind::Other);
}

#[test]
fn test_cli_malformed_metadata_returns_the_layers_failure() {
    // Arrange
    let arguments = args(&["layers"]);

    // Act
    let outcome = run(&arguments, metadata_ok(r#"{ "packages": [ }"#));

    // Assert
    assert!(matches!(
        outcome,
        Outcome::Failed(CheckError::Layers(LayersError::InvalidJson(_)))
    ));
}

#[test]
fn test_cli_metadata_without_packages_returns_the_layers_failure() {
    // Arrange
    let arguments = args(&["layers"]);

    // Act
    let outcome = run(&arguments, metadata_ok(r#"{ "workspace_root": "/work" }"#));

    // Assert
    assert!(matches!(
        outcome,
        Outcome::Failed(CheckError::Layers(LayersError::MissingPackages))
    ));
}

#[test]
fn test_cli_forbidden_dependency_returns_the_violation_lines() {
    // Arrange
    let arguments = args(&["layers"]);

    // Act
    let outcome = run(&arguments, metadata_ok(WITH_EFRAME));

    // Assert
    let Outcome::Violations(lines) = outcome else {
        panic!("a forbidden dependency is a violation");
    };
    assert_eq!(lines, vec!["cards -> eframe".to_owned()]);
}

#[test]
fn test_cli_passed_outcome_exits_zero() {
    // Arrange
    let outcome = Outcome::Passed;

    // Act
    let code = outcome.exit_code();

    // Assert
    assert_eq!(code, ExitCode::SUCCESS);
}

#[test]
fn test_cli_violation_outcome_exits_one() {
    // Arrange
    let outcome = Outcome::Violations(vec!["cards -> eframe".to_owned()]);

    // Act
    let code = outcome.exit_code();

    // Assert
    assert_eq!(code, ExitCode::from(1));
}

#[test]
fn test_cli_failed_outcome_exits_one() {
    // Arrange
    let outcome = Outcome::Failed(CheckError::Layers(LayersError::MissingPackages));

    // Act
    let code = outcome.exit_code();

    // Assert
    assert_eq!(code, ExitCode::from(1));
}

#[test]
fn test_cli_usage_outcome_exits_two() {
    // Arrange
    let outcome = Outcome::Usage;

    // Act
    let code = outcome.exit_code();

    // Assert
    assert_eq!(code, ExitCode::from(2));
}
