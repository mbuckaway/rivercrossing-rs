// SPDX-License-Identifier: GPL-3.0-only

//! The name keys: the rider key, the canonical person name, and the team key
//! that the CSV preview and the rider-issue report share.
//!
//! Each key keeps the Python oracle's behaviour for the registration name
//! domain. The oracle folds with Python's `str.casefold`; the port folds with
//! Unicode lowercasing, which matches the oracle on ASCII and Latin-1 names.
//! The two differ only on the casefold table's extra expansions, such as the
//! German sharp s.

/// The fuzzy team key drops these characters before it tokenizes.
const TEAM_QUOTES: [char; 6] = ['\'', '"', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}'];

/// The tokens that the fuzzy team key treats as a conjunction.
const TEAM_CONJUNCTIONS: [&str; 2] = ["and", "&"];

/// Return a case-folded, whitespace-collapsed rider-name key.
///
/// CSV import and the rider-issue check compare names through this key, so
/// `"Mary Anne  Knibbe"` and `"mary   anne knibbe"` share one key.
#[must_use]
pub fn rider_name_key(first_name: &str, last_name: &str) -> String {
    collapse_fold(&format!("{first_name} {last_name}"))
}

/// Return *raw* trimmed with each whitespace run collapsed and its letters
/// lowercased.
///
/// The CSV preview and the rider-issue report both key a team name through
/// this fold, so the two cannot disagree on what "the same team" means.
#[must_use]
pub fn collapse_fold(raw: &str) -> String {
    let mut collapsed = String::with_capacity(raw.len());
    for word in raw.split_whitespace() {
        if !collapsed.is_empty() {
            collapsed.push(' ');
        }
        collapsed.push_str(word);
    }
    collapsed.to_lowercase()
}

/// Return *raw*'s canonical display case.
///
/// The function trims the field, then capitalizes a field written in one
/// uniform case: `"john"` and `"JOHN"` both become `"John"`. A field with any
/// case mixture is returned exactly as typed, so a surname the operator
/// spelled deliberately, such as `"McDonald"`, survives.
#[must_use]
pub fn canonical_person_name(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.to_uppercase() == trimmed || trimmed.to_lowercase() == trimmed {
        return capitalize(trimmed);
    }
    trimmed.to_owned()
}

/// Return *raw* with its first character uppercased and the rest lowercased.
fn capitalize(raw: &str) -> String {
    let mut chars = raw.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut capitalized = first.to_uppercase().collect::<String>();
    capitalized.push_str(&chars.as_str().to_lowercase());
    capitalized
}

/// Return *name*'s fuzzy key for near-duplicate team detection.
///
/// The key folds case, drops apostrophes and quotes, drops the standalone
/// `and` and `&` tokens, then keeps only the alphanumeric characters and
/// lowercases them. So `"BNBA 1"` and `"BNBA1"` key to `"bnba1"`, and
/// `"Win Win More Win"` and `"Win Win and more Win"` to `"winwinmorewin"`.
#[must_use]
pub fn team_name_key(name: &str) -> String {
    let folded = name.to_lowercase();
    let unquoted: String = folded
        .chars()
        .filter(|character| !TEAM_QUOTES.contains(character))
        .collect();
    unquoted
        .split_whitespace()
        .filter(|token| !TEAM_CONJUNCTIONS.contains(token))
        .flat_map(|token| token.chars())
        .filter(|character| character.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// One accumulating near-duplicate group: its fuzzy key, the first name and
/// the later names that share the key.
type Group<'a, T> = (String, &'a str, Vec<(&'a str, T)>);

/// Group near-duplicate names by their [`team_name_key`].
///
/// Each group is the name seen first and the later `(name, item)` pairs that
/// share its fuzzy key, in input order. A group that holds no later name is
/// dropped, so every returned pair is a real near-duplicate. The caller passes
/// distinct names and keeps the payload (its entry or its row) attached.
#[must_use]
pub fn near_duplicate_groups<'a, T>(
    names: impl IntoIterator<Item = (&'a str, T)>,
) -> Vec<(&'a str, Vec<(&'a str, T)>)> {
    let mut groups: Vec<Group<'a, T>> = Vec::new();
    for (name, item) in names {
        let key = team_name_key(name);
        match groups
            .iter_mut()
            .find(|(group_key, _, _)| *group_key == key)
        {
            Some((_, _, later)) => later.push((name, item)),
            None => groups.push((key, name, Vec::new())),
        }
    }
    groups
        .into_iter()
        .filter(|(_, _, later)| !later.is_empty())
        .map(|(_, first, later)| (first, later))
        .collect()
}

#[cfg(test)]
mod tests;
