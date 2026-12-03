// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the About box's stat rows and the registry-generated shortcut table.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Rect, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::testing::Fixture;

use super::{
    AUTHOR, COPYRIGHT, GORBA_TARGET, GORBA_URL, LICENSE, VERSION, about, shortcut_table, shortcuts,
};
use crate::ui::action::spec::ACTIONS;
use crate::ui::state::AppState;
use crate::ui::views::dialogs::{SHORTCUT, TableData};

/// Return the rect of the first painted run whose text is exactly *text*.
fn text_rect(fixture: &Fixture, text: &str) -> Rect {
    fixture
        .texts()
        .iter()
        .find(|run| run.text == text)
        .map(|run| run.rect)
        .expect("the run shows")
}

/// Return the labels of the shortcut rows the registry documents.
fn documented_labels() -> Vec<&'static str> {
    ACTIONS
        .iter()
        .filter_map(|row| row.shortcut.map(|_| row.label))
        .collect()
}

/// Return the shortcut cell of the row labelled *label*.
fn shortcut_of<'a>(table: &'a TableData, label: &str) -> Option<&'a str> {
    table
        .rows
        .iter()
        .find(|row| row.label == label)?
        .cells
        .iter()
        .find(|(column, _)| *column == SHORTCUT)
        .map(|(_, text)| text.as_str())
}

/// The crossing commands the design lists after the menu rows, in order.
const CROSSING_LABELS: [&str; 4] = [
    "Record crossing",
    "Crossing detail",
    "Delete selected crossing",
    "Edit plate",
];

#[test]
fn test_shortcut_table_given_the_registry_lists_the_menu_rows_first() {
    // Arrange
    let mut expected = documented_labels();
    expected.extend(CROSSING_LABELS);

    // Act
    let table = shortcut_table();
    let labels: Vec<&str> = table.rows.iter().map(|row| row.label.as_str()).collect();

    // Assert: the registry's rows lead, then the crossing commands the design lists.
    assert_eq!(labels, expected);
}

#[test]
fn test_shortcut_table_given_the_crossing_commands_lists_their_keys() {
    // Arrange
    let delete = if cfg!(target_os = "macos") {
        "Delete / ⌘D"
    } else {
        "Delete / Ctrl+D"
    };
    let edit = if cfg!(target_os = "macos") {
        "⌘E"
    } else {
        "Ctrl+E"
    };

    // Act
    let table = shortcut_table();

    // Assert: the four keys the design names (`#s-shortcuts`).
    assert_eq!(shortcut_of(&table, "Record crossing"), Some("Enter"));
    assert_eq!(shortcut_of(&table, "Crossing detail"), Some("F2"));
    assert_eq!(
        shortcut_of(&table, "Delete selected crossing"),
        Some(delete)
    );
    assert_eq!(shortcut_of(&table, "Edit plate"), Some(edit));
}

#[test]
fn test_shortcuts_given_the_registry_shows_every_command_in_the_dialog() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| shortcuts(ui, &mut shown.borrow_mut()));
    fixture.room(Vec2::new(600.0, 500.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);

    // Act
    let shown: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert: the seven commands read in the dialog, four of them with their keys.
    assert!(shown.contains(&"Record crossing"), "Record crossing shows");
    assert!(shown.contains(&"Crossing detail"), "Crossing detail shows");
    assert!(
        shown.contains(&"Delete selected crossing"),
        "Delete selected crossing shows"
    );
    assert!(shown.contains(&"Edit plate"), "Edit plate shows");
    assert!(shown.contains(&"Enter"), "Enter shows");
    assert!(shown.contains(&"F2"), "F2 shows");
}

#[test]
fn test_shortcut_table_given_the_registry_keeps_its_two_columns() {
    // Arrange

    // Act
    let table = shortcut_table();

    // Assert
    let headers: Vec<&str> = table.fit.iter().map(|column| column.header).collect();
    assert_eq!(headers, ["Command", "Shortcut"]);
}

#[test]
fn test_shortcut_table_given_the_registry_drops_the_rows_without_a_shortcut() {
    // Arrange

    // Act
    let table = shortcut_table();
    let has_library = table.rows.iter().any(|row| row.label == "Ride Library");

    // Assert: the Ride Library action has no shortcut row.
    assert!(!has_library, "a row without a shortcut never shows");
}

#[test]
fn test_shortcut_table_given_the_mockup_lists_its_seven_commands() {
    // Arrange: the design draws seven rows (`design/mockups/index.html`, `#s-shortcuts`).

    // Act
    let table = shortcut_table();

    // Assert
    assert_eq!(table.rows.len(), 7);
}

/// Assert that *value* sits under *caption*, on the caption's edge.
fn assert_stat_row(fixture: &Fixture, caption: &str, value: &str) {
    let label = text_rect(fixture, caption);
    let shown = text_rect(fixture, value);
    assert!(
        shown.min.y >= label.max.y - 0.5,
        "{caption} puts its value below the caption: {label:?} {shown:?}"
    );
    assert!(
        (shown.min.x - label.min.x).abs() < 0.5,
        "{caption} keeps its value on the caption's edge: {label:?} {shown:?}"
    );
}

#[test]
fn test_about_given_its_metadata_puts_each_value_under_its_caption() {
    // Arrange
    let mut fixture = Fixture::new(about);
    fixture.room(Vec2::new(500.0, 420.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);

    // Act and assert: a stat row per value, with the value below its caption.
    assert_stat_row(&fixture, "Version", VERSION);
    assert_stat_row(&fixture, "Author", AUTHOR);
    assert_stat_row(&fixture, "Copyright", COPYRIGHT);
    assert_stat_row(&fixture, "License", LICENSE);
    assert_stat_row(&fixture, "URL", GORBA_URL);
}

#[test]
fn test_about_given_r_82_shows_the_five_attribution_rows_and_no_description() {
    // Arrange: R-82 fixes the attribution as "Mark Buckaway · © 2026 Mark Buckaway ·
    // Licensed under GPL-3.0-only", and the design draws no product-description line.
    let mut fixture = Fixture::new(about);
    fixture.room(Vec2::new(500.0, 420.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    let expected = [
        "Version",
        VERSION,
        "Author",
        "Mark Buckaway",
        "Copyright",
        "© 2026 Mark Buckaway",
        "License",
        "GPL-3.0-only",
        "URL",
        GORBA_URL,
    ];

    // Act
    let texts: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert: exactly the five rows, so no description line rides between them.
    assert_eq!(texts, expected);
}

#[test]
fn test_gorba_target_given_r_82_opens_the_organizer_site() {
    // Act
    let target = GORBA_TARGET;

    // Assert
    assert_eq!(target, "https://gorba.ca");
}

#[test]
fn test_gorba_url_given_r_82_spells_the_organizer_site() {
    // Act
    let label = GORBA_URL;

    // Assert: the visible label matches the target it opens.
    assert_eq!(label, GORBA_TARGET);
}
