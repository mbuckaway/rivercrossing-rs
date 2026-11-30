// SPDX-License-Identifier: GPL-3.0-only

//! Tests for the CSV import data model.

use pretty_assertions::assert_eq;
use rivercrossing_roster::enums::EntryType;

use super::{ImportOptions, ParsedEntry, ParsedRider};

/// Return one parsed rider with the given name and plate.
fn fixture_rider(first_name: &str, last_name: &str, plate: Option<&str>) -> ParsedRider {
    ParsedRider {
        first_name: first_name.to_owned(),
        last_name: last_name.to_owned(),
        plate: plate.map(str::to_owned),
        sex: None,
    }
}

#[test]
fn test_model_import_options_default_is_all_false() {
    assert_eq!(
        ImportOptions::default(),
        ImportOptions {
            map_unknown_sex_to_male: false,
            convert_teams_of_one_to_solo: false,
        }
    );
}

#[test]
fn test_model_parsed_entry_solo_rider_given_one_rider_returns_it() {
    let rider = fixture_rider("Ada", "Lovelace", Some("7"));
    let entry = ParsedEntry {
        plate: "7".to_owned(),
        display_name: "Ada Lovelace".to_owned(),
        kind: EntryType::Solo,
        riders: vec![rider.clone()],
        notes: String::new(),
    };

    assert_eq!(entry.solo_rider(), Some(&rider));
}

#[test]
fn test_model_parsed_entry_solo_rider_given_no_rider_returns_none() {
    let entry = ParsedEntry {
        plate: "7".to_owned(),
        display_name: String::new(),
        kind: EntryType::Solo,
        riders: Vec::new(),
        notes: String::new(),
    };

    assert_eq!(entry.solo_rider(), None);
}
