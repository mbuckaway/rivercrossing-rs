// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the debug-only control-flag parser, its usage text and the token notice.

use std::path::PathBuf;

use super::{ControlOutcome, help_text, notice_text, parse_control_flags};
use craft::automation::args::{ControlOptions, Source};

/// Wrap the flag spellings as the binary receives them after the program name.
fn args(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

// --------------------------------------------------------------- parse

#[test]
fn test_parse_control_flag_sets_the_port() {
    // Arrange
    let input = args(&["--control", "0"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    let ControlOutcome::Options(options) = result.expect("the port flag parses") else {
        panic!("a port flag yields options, not help");
    };
    assert_eq!(options.port, Some(0));
    assert_eq!(options.sources.port, Some(Source::Flag));
}

#[test]
fn test_parse_control_flag_with_a_later_value_sets_its_own_port() {
    // Arrange
    let input = args(&["--control", "4040"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    let ControlOutcome::Options(options) = result.expect("the port flag parses") else {
        panic!("a port flag yields options, not help");
    };
    assert_eq!(options.port, Some(4040));
}

#[test]
fn test_parse_control_token_sets_the_token() {
    // Arrange
    let input = args(&["--control-token", "abcd"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    let ControlOutcome::Options(options) = result.expect("the token flag parses") else {
        panic!("a token flag yields options, not help");
    };
    assert_eq!(options.token.as_deref(), Some("abcd"));
    assert_eq!(options.sources.token, Some(Source::Flag));
}

#[test]
fn test_parse_control_token_file_sets_the_path() {
    // Arrange
    let input = args(&["--control-token-file", "/tmp/secret"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    let ControlOutcome::Options(options) = result.expect("the token-file flag parses") else {
        panic!("a token-file flag yields options, not help");
    };
    assert_eq!(options.token_file, Some(PathBuf::from("/tmp/secret")));
    assert_eq!(options.sources.token_file, Some(Source::Flag));
}

#[test]
fn test_parse_two_flags_sets_both_values() {
    // Arrange
    let input = args(&["--control", "0", "--control-token", "abcd"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    let ControlOutcome::Options(options) = result.expect("both flags parse") else {
        panic!("two flags yield options, not help");
    };
    assert_eq!(options.port, Some(0));
    assert_eq!(options.token.as_deref(), Some("abcd"));
}

#[test]
fn test_parse_long_help_returns_help() {
    // Arrange
    let input = args(&["--help"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(result, Ok(ControlOutcome::Help));
}

#[test]
fn test_parse_short_help_returns_help() {
    // Arrange
    let input = args(&["-h"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(result, Ok(ControlOutcome::Help));
}

#[test]
fn test_parse_no_arguments_returns_empty_options() {
    // Arrange
    let input = args(&[]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(
        result,
        Ok(ControlOutcome::Options(ControlOptions::default()))
    );
}

#[test]
fn test_parse_unknown_flag_returns_its_name() {
    // Arrange
    let input = args(&["--bogus"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(result, Err("unrecognised argument `--bogus`".to_owned()));
}

#[test]
fn test_parse_control_with_no_value_returns_the_missing_value_text() {
    // Arrange
    let input = args(&["--control"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(result, Err("missing value for --control <PORT>".to_owned()));
}

#[test]
fn test_parse_control_token_with_no_value_returns_the_missing_value_text() {
    // Arrange
    let input = args(&["--control-token"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(
        result,
        Err("missing value for --control-token <HEX>".to_owned())
    );
}

#[test]
fn test_parse_control_token_file_with_no_value_returns_the_missing_value_text() {
    // Arrange
    let input = args(&["--control-token-file"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(
        result,
        Err("missing value for --control-token-file <PATH>".to_owned())
    );
}

#[test]
fn test_parse_control_with_a_non_port_value_names_the_flag() {
    // Arrange
    let input = args(&["--control", "nope"]);

    // Act
    let result = parse_control_flags(&input);

    // Assert
    assert_eq!(
        result,
        Err("invalid value 'nope' for '--control <PORT>': expected a port, 0-65535".to_owned())
    );
}

// ----------------------------------------------------------- help text

#[test]
fn test_help_text_lists_every_flag() {
    // Arrange
    let text = help_text();

    // Act
    let has_usage = text.starts_with("usage: rivercrossing");
    let has_port = text.contains("--control <PORT>");
    let has_token = text.contains("--control-token <HEX>");
    let has_token_file = text.contains("--control-token-file <PATH>");
    let has_help = text.contains("--help, -h");

    // Assert
    assert_eq!(
        (has_usage, has_port, has_token, has_token_file, has_help),
        (true, true, true, true, true)
    );
}

// -------------------------------------------------------- notice text

#[test]
fn test_notice_text_for_a_generated_token_shows_the_token() {
    // Arrange
    let options = ControlOptions::default();

    // Act
    let text = notice_text(&options, "feedface");

    // Assert
    assert_eq!(text, "control token: feedface");
}

#[test]
fn test_notice_text_for_a_supplied_token_hides_it() {
    // Arrange
    let options = ControlOptions {
        token: Some("abcd".to_owned()),
        ..ControlOptions::default()
    };

    // Act
    let text = notice_text(&options, "abcd");

    // Assert
    assert_eq!(text, "using supplied control token");
}

#[test]
fn test_notice_text_for_a_token_file_names_the_file() {
    // Arrange
    let options = ControlOptions {
        token_file: Some(PathBuf::from("/tmp/secret")),
        ..ControlOptions::default()
    };

    // Act
    let text = notice_text(&options, "abcd");

    // Assert
    assert_eq!(text, "control token file: /tmp/secret");
}
