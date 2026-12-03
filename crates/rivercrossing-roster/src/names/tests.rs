// SPDX-License-Identifier: GPL-3.0-only

//! Tests for the shared name keys and the canonical name case.

use pretty_assertions::assert_eq;
use rstest::rstest;

use super::{
    canonical_person_name, collapse_fold, near_duplicate_groups, rider_name_key, team_name_key,
};

#[rstest]
#[case("  Full   Send ", "full send")]
#[case("BNBA1", "bnba1")]
#[case("BNBA 1", "bnba 1")]
#[case("", "")]
#[case("   ", "")]
#[case("ÉCLAIR", "éclair")]
#[case("Straße", "straße")]
fn test_collapse_fold_given_a_name_returns_the_trimmed_folded_spelling(
    #[case] raw: &str,
    #[case] expected: &str,
) {
    assert_eq!(collapse_fold(raw), expected);
}

#[test]
fn test_near_duplicate_groups_given_distinct_names_returns_no_group() {
    let groups = near_duplicate_groups([("Alpha", 1), ("Beta", 2)]);

    assert_eq!(groups.len(), 0);
}

#[test]
fn test_near_duplicate_groups_given_one_fuzzy_pair_returns_the_first_and_the_later() {
    let groups = near_duplicate_groups([("Good 2 Go", 1), ("Good 2Go", 2)]);

    assert_eq!(groups, vec![("Good 2 Go", vec![("Good 2Go", 2)])]);
}

#[test]
fn test_near_duplicate_groups_given_a_later_name_sharing_the_key_appends_it() {
    let groups = near_duplicate_groups([("Good 2 Go", 1), ("Beta", 2), ("Good 2Go", 3)]);

    assert_eq!(groups, vec![("Good 2 Go", vec![("Good 2Go", 3)])]);
}

#[test]
fn test_near_duplicate_groups_keeps_the_first_names_payload_with_it() {
    let groups = near_duplicate_groups([("Win Win More Win", "a"), ("Win Win and more Win", "b")]);

    assert_eq!(
        groups,
        vec![("Win Win More Win", vec![("Win Win and more Win", "b")])]
    );
}

#[rstest]
#[case("Mary Anne", "Knibbe", "mary anne knibbe")]
#[case("  mary   anne ", " KNIBBE ", "mary anne knibbe")]
#[case("John", "", "john")]
#[case("", "", "")]
#[case("Élodie", "MÜLLER", "élodie müller")]
fn test_rider_name_key_given_a_name_returns_the_folded_collapsed_key(
    #[case] first_name: &str,
    #[case] last_name: &str,
    #[case] expected: &str,
) {
    assert_eq!(rider_name_key(first_name, last_name), expected);
}

#[test]
fn test_rider_name_key_given_two_casings_is_the_same_key() {
    assert_eq!(rider_name_key("JoHN", ""), rider_name_key("john", ""));
}

#[rstest]
#[case("john", "John")]
#[case("JOHN", "John")]
#[case("John", "John")]
#[case("  john  ", "John")]
#[case("j", "J")]
#[case(" van der berg ", "Van der berg")]
#[case("MCDONALD", "Mcdonald")]
#[case("", "")]
#[case("   ", "")]
#[case("J.", "J.")]
#[case("ÉCLAIR", "Éclair")]
#[case("MÜLLER", "Müller")]
fn test_canonical_person_name_given_a_uniform_case_field_returns_the_capitalised_form(
    #[case] raw: &str,
    #[case] expected: &str,
) {
    assert_eq!(canonical_person_name(raw), expected);
}

#[rstest]
#[case("McDonald")]
#[case("O'Brien")]
#[case("McDonald Jr.")]
#[case("Van Der Berg")]
#[case("jOhN")]
fn test_canonical_person_name_given_a_mixed_case_field_keeps_the_operators_spelling(
    #[case] raw: &str,
) {
    assert_eq!(canonical_person_name(raw), raw);
}

#[rstest]
#[case("BNBA 1", "bnba1")]
#[case("BNBA1", "bnba1")]
#[case("Good 2 Go", "good2go")]
#[case("Good 2Go", "good2go")]
#[case("Win Win More Win", "winwinmorewin")]
#[case("Win Win and more Win", "winwinmorewin")]
#[case("Win AND More", "winmore")]
#[case("A & B", "ab")]
#[case("A&B", "ab")]
#[case("Team #1!", "team1")]
#[case("Bob's Boys", "bobsboys")]
#[case("O\u{2019}Brien\u{2019}s", "obriens")]
#[case("The \u{201C}A\u{201D} Team", "theateam")]
#[case("", "")]
#[case("   ", "")]
fn test_team_name_key_given_a_name_returns_the_fuzzy_key(
    #[case] name: &str,
    #[case] expected: &str,
) {
    assert_eq!(team_name_key(name), expected);
}

#[test]
fn test_team_name_key_given_a_spaced_and_a_joined_spelling_is_the_same_key() {
    assert_eq!(team_name_key("BNBA 1"), team_name_key("BNBA1"));
}
