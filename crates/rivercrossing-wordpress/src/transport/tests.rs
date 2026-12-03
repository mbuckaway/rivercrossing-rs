// SPDX-License-Identifier: GPL-3.0-only

//! Tests for the pinned `ureq` agent policy.

use std::time::Duration;

use pretty_assertions::assert_eq;
use ureq::config::RedirectAuthHeaders;

use super::{TransportError, agent_config, shared_transport};

#[test]
fn test_transport_error_from_a_status_code_keeps_the_status() {
    // Act
    let error = TransportError::from(ureq::Error::StatusCode(503));

    // Assert
    assert!(matches!(error, TransportError::Status { status: 503 }));
}

#[test]
fn test_transport_error_from_an_io_error_keeps_the_cause() {
    // Act
    let error = TransportError::from(ureq::Error::Io(std::io::Error::other("reset")));

    // Assert
    assert!(matches!(
        error,
        TransportError::Io(ref cause) if cause.kind() == std::io::ErrorKind::Other
    ));
}

#[test]
fn test_transport_error_from_another_agent_error_keeps_its_text() {
    // Act
    let error = TransportError::from(ureq::Error::HostNotFound);

    // Assert
    assert!(matches!(error, TransportError::Other(ref text) if text == "host not found"));
}

#[test]
fn test_transport_config_treats_status_as_values() {
    // Arrange
    let config = agent_config();

    // Act
    let status_as_error = config.http_status_as_error();

    // Assert
    assert!(!status_as_error);
}

#[test]
fn test_transport_config_keeps_auth_off_redirects() {
    // Arrange
    let config = agent_config();

    // Act
    let policy = config.redirect_auth_headers();

    // Assert
    assert_eq!(policy, RedirectAuthHeaders::Never);
}

#[test]
fn test_transport_config_requires_https_for_every_redirect() {
    // Arrange
    let config = agent_config();

    // Act
    let https_only = config.https_only();

    // Assert
    assert!(https_only);
}

#[test]
fn test_shared_transport_is_one_process_wide_client() {
    // Act
    let first = shared_transport();
    let second = shared_transport();

    // Assert: one agent and its connection pool serve every public call.
    assert!(std::ptr::eq(first, second));
}

#[test]
fn test_transport_config_sets_the_30_second_timeout() {
    // Arrange
    let config = agent_config();

    // Act
    let global = config.timeouts().global;

    // Assert
    assert_eq!(global, Some(Duration::from_secs(30)));
}
