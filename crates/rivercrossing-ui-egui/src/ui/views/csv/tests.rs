// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the CSV preview's conflict table and its warning.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Rect, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::testing::Fixture;

use super::{body, conflict_table};
use crate::ui::presenters::riders::{CsvConflict, CsvPreviewModel};
use crate::ui::state::AppState;

/// The tolerance for a preview column width, in points.
const POINT_EPSILON: f32 = f32::EPSILON;

/// Return the mockup's two conflicts.
fn conflicts() -> Vec<CsvConflict> {
    vec![
        CsvConflict {
            row: 17,
            message: "Duplicate plate".to_owned(),
        },
        CsvConflict {
            row: 43,
            message: "Missing plate".to_owned(),
        },
    ]
}

/// Return a state whose CSV preview holds *conflicts*.
fn preview_state(conflicts: Vec<CsvConflict>) -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().csv_preview.model = Some(CsvPreviewModel {
        summary: "174 riders parsed · 2 conflicts require a decision.".to_owned(),
        can_import: conflicts.is_empty(),
        conflicts,
    });
    state
}

/// Return a fixture showing the CSV preview body over *state*.
fn preview_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(760.0, 600.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

/// Return the rect of the first painted run whose text is exactly *text*.
fn text_rect(fixture: &Fixture, text: &str) -> Rect {
    fixture
        .texts()
        .iter()
        .find(|run| run.text == text)
        .map(|run| run.rect)
        .expect("the run shows")
}

#[test]
fn test_conflict_table_given_conflicts_shows_row_and_problem_columns() {
    // Arrange
    let conflicts = conflicts();

    // Act
    let data = conflict_table(&conflicts);

    // Assert
    let headers: Vec<&str> = data.fit.iter().map(|column| column.header).collect();
    assert_eq!(headers, ["Row", "Problem"]);
    let row = data.fit.first().expect("the row column");
    assert!((row.default - super::ROW_WIDTH).abs() < POINT_EPSILON);
    assert!(row.numeric, "the row number is numeric");
}

#[test]
fn test_conflict_table_given_a_problem_fills_the_remaining_width() {
    // Arrange
    let conflicts = conflicts();

    // Act
    let data = conflict_table(&conflicts);

    // Assert
    let problem = data.fit.get(1).expect("the problem column");
    assert!((problem.default - 240.0).abs() < POINT_EPSILON);
    assert!((problem.weight - 1.0).abs() < POINT_EPSILON);
}

#[test]
fn test_conflict_table_given_a_conflict_puts_the_row_beside_the_problem() {
    // Arrange
    let conflicts = conflicts();

    // Act
    let data = conflict_table(&conflicts);

    // Assert
    let first = data.rows.first().expect("the first conflict");
    assert_eq!(first.label, "Duplicate plate");
    assert_eq!(first.cells, vec![(super::ROW, "17".to_owned())]);
}

#[test]
fn test_csv_body_given_a_conflict_puts_the_warning_under_the_options() {
    // Arrange
    let state = preview_state(conflicts());

    // Act
    let fixture = preview_fixture(&state);
    let warning = text_rect(&fixture, "Import is disabled while conflicts remain.");
    let option = text_rect(&fixture, "Convert teams of one to solo");

    // Assert: the design puts the warning under the options, next to the Import it disables.
    assert!(
        warning.min.y >= option.max.y,
        "the warning sits under the options: {warning:?} {option:?}"
    );
}

#[test]
fn test_csv_body_given_a_refusal_shows_the_infobar() {
    // Arrange
    let state = preview_state(conflicts());
    state.borrow_mut().csv_preview.errors = Some("Import refused".to_owned());

    // Act
    let fixture = preview_fixture(&state);
    let shown = fixture
        .texts()
        .iter()
        .any(|run| run.text.contains("Import refused"));

    // Assert
    assert!(shown, "the dialog reports the refusal on its infobar");
}

#[test]
fn test_csv_body_given_no_preview_shows_the_prompt_and_no_rows() {
    // Arrange: no CSV file has been previewed.
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = preview_fixture(&state);
    let shown: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert: the prompt stands in for the summary, and no conflict row or warning paints.
    assert!(shown.contains(&"Choose a CSV file to preview."));
    assert!(!shown.contains(&"Duplicate plate"));
    assert!(!shown.contains(&"Import is disabled while conflicts remain."));
}

#[test]
fn test_csv_body_given_no_conflict_shows_no_warning() {
    // Arrange
    let state = preview_state(Vec::new());

    // Act
    let fixture = preview_fixture(&state);
    let warning = fixture
        .texts()
        .iter()
        .any(|run| run.text == "Import is disabled while conflicts remain.");

    // Assert: a clean preview needs no warning above the Import.
    assert!(!warning, "a clean preview shows no conflict warning");
}

#[test]
fn test_csv_body_given_a_conflict_does_not_elide_the_problem_header() {
    // Arrange
    let state = preview_state(conflicts());

    // Act
    let fixture = preview_fixture(&state);
    let header = fixture
        .texts()
        .iter()
        .find(|run| run.text == "Problem")
        .expect("the Problem header shows");

    // Assert
    assert!(!header.elided, "the Problem header shows in full");
}
