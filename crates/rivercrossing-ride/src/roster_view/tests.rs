// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the roster read/write seam types.

use super::EntryId;

#[test]
fn test_entry_id_from_string_keeps_the_identity() {
    // Act
    let id = EntryId::from("key-1".to_owned());

    // Assert
    assert_eq!(id, EntryId("key-1".to_owned()));
}

#[test]
fn test_entry_id_from_str_keeps_the_identity() {
    // Act
    let id = EntryId::from("key-1");

    // Assert
    assert_eq!(id, EntryId("key-1".to_owned()));
}
