// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the rider editor's two-pane layout and the Add/Edit rider grid.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Rect, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::testing::Fixture;
use rivercrossing_cards::{JokersMode, Shoe};
use rivercrossing_ride::{
    EntryId, EntryMode, PlateModel, RideConfig, RideConfigParams, RideEngine, SystemClock,
};
use rivercrossing_roster::roster::Roster;
use rivercrossing_roster::types::Rider;

use super::{DELETE_NOTICE, PLATE_NOTICE, editor_body, form_body};
use crate::ui::presenters::riders::RiderRow;
use crate::ui::state::{AppState, LoadedRide, RiderEditorRow, RiderSelection};

/// Return one editor row over entry `e1`.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn row(plate: &str, name: &str, team: &str, rider_index: usize) -> RiderEditorRow {
    RiderEditorRow {
        row: RiderRow {
            plate: plate.to_owned(),
            name: name.to_owned(),
            team: team.to_owned(),
            sex: None,
        },
        entry: EntryId("e1".to_owned()),
        rider_index,
    }
}

/// Return a state whose rider editor holds the mockup's two riders and a selection.
fn editor_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    let opened = state.borrow_mut().dialogs.open("rider_editor_dlg", None);
    // The frozen dialog accepts its own id.
    assert_eq!(opened, Ok(()));
    {
        let mut app = state.borrow_mut();
        app.rider_editor.rows = vec![
            row("123", "Sam Ellis", "River Rats", 0),
            row("077", "Ana Ruiz", "River Rats", 1),
        ];
        app.rider_editor.selected = Some(RiderSelection {
            entry: EntryId("e1".to_owned()),
            rider_index: 0,
        });
    }
    state
}

/// Return a state whose Add rider dialog is open with the mockup's form values.
fn add_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    {
        let mut app = state.borrow_mut();
        assert_eq!(app.dialogs.open("add_rider_dlg", None), Ok(()));
        for (field, value) in [
            ("plate_input", "123"),
            ("first_name_input", "Sam"),
            ("last_name_input", "Ellis"),
            ("team_choice", "solo"),
            ("sex_choice", ""),
        ] {
            let _ = app.dialogs.set_field(field, value);
        }
    }
    state
}

/// Return a ride holding one solo rider, "Ada Lovelace" on plate `123`, recorded F.
fn ride_with_rider() -> LoadedRide {
    let config = RideConfig::new(RideConfigParams {
        name: "GORBA EPIC 2026".to_owned(),
        event_date: time::Date::from_calendar_date(2026, time::Month::June, 13)
            .expect("the mockup date"),
        venue: "GORBA Park".to_owned(),
        lap_km: 7.5,
        organizer: "GORBA".to_owned(),
        scorer: "M. Buckaway".to_owned(),
        entry_mode: EntryMode::Mixed,
        plate_model: PlateModel::RiderPooled,
        min_lap_s: 1200,
        planned_duration_s: 14_400,
        ..RideConfigParams::default()
    })
    .expect("the fixture config");
    let mut roster = Roster::new(EntryMode::Mixed, 4, PlateModel::RiderPooled, Some(7))
        .expect("the fixture roster");
    roster
        .create_solo_entry(
            Rider {
                first_name: "Ada".to_owned(),
                last_name: "Lovelace".to_owned(),
                sex: Some("F".to_owned()),
                ..Rider::default()
            },
            "123",
        )
        .expect("the fixture rider");
    let shoe = Shoe::new(8, 1, 7, JokersMode::Total).expect("the fixture shoe");
    let engine = RideEngine::new(config.clone(), shoe, SystemClock, roster.clone());
    LoadedRide {
        ride_id: 1,
        config,
        roster,
        engine,
    }
}

/// Return a state whose rider editor is open over the one-rider ride, the rider selected.
fn ride_editor_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    {
        let mut app = state.borrow_mut();
        app.ride = Some(ride_with_rider());
        app.open_rider_editor();
        let row = app
            .rider_editor
            .rows
            .first()
            .expect("the roster row")
            .clone();
        app.rider_editor.selected = Some(RiderSelection {
            entry: row.entry,
            rider_index: row.rider_index,
        });
    }
    state
}

/// Return a fixture showing the rider editor body over *state* in a wide room.
fn editor_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    body_fixture(state, Vec2::new(1100.0, 900.0), editor_body)
}
/// Return a fixture showing the Add rider form over *state*.
fn form_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    body_fixture(state, Vec2::new(760.0, 720.0), form_body)
}

/// Return a fixture showing `body` over *state*.
fn body_fixture(
    state: &Rc<RefCell<AppState>>,
    room: Vec2,
    body: fn(&mut craft::egui::Ui, &mut AppState),
) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(room);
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

/// Return whether the latest frame painted *needle* anywhere.
fn paints(fixture: &Fixture, needle: &str) -> bool {
    fixture.texts().iter().any(|run| run.text.contains(needle))
}

/// Return whether two rects share a vertical band.
fn same_row(left: Rect, right: Rect) -> bool {
    left.min.y < right.max.y && right.min.y < left.max.y
}

// ------------------------------------------------------------------ the split

#[test]
fn test_editor_puts_the_record_form_right_of_the_roster() {
    // Arrange
    let state = editor_state();

    // Act
    let fixture = editor_fixture(&state);
    let header = text_rect(&fixture, "Sex");
    let record = text_rect(&fixture, "First name");

    // Assert: the last table column ends before the record pane starts.
    assert!(
        record.min.x > header.max.x,
        "the record pane sits right of the list: {record:?} {header:?}"
    );
}

#[test]
fn test_editor_lets_the_split_hug_its_content() {
    // Arrange: two roster rows, so the old fixed 300 pt allocation would leave a dead band.
    let state = editor_state();

    // Act
    let fixture = editor_fixture(&state);
    let header = text_rect(&fixture, "Name");
    let notice = text_rect(&fixture, DELETE_NOTICE);

    // Assert: the notice follows the panes' content instead of a fixed-height allocation.
    assert!(
        notice.min.y - header.min.y < 280.0,
        "the split hugs its rows: {notice:?} {header:?}"
    );
}

#[test]
fn test_editor_puts_the_search_and_actions_above_the_split() {
    // Arrange
    let state = editor_state();

    // Act
    let fixture = editor_fixture(&state);
    let search = text_rect(&fixture, "Search plate, name or team");
    let add = fixture.by_label("Add rider…").expect("the Add button").rect;
    let edit = fixture
        .by_label("Edit Rider…")
        .expect("the Edit button")
        .rect;
    let delete = fixture.by_label("Delete").expect("the Delete button").rect;
    let header = text_rect(&fixture, "Name");

    // Assert: the mockup's one row, the search leading and the actions at its end.
    assert!(same_row(search, add), "the search shares the actions' row");
    assert!(same_row(add, edit), "Add and Edit share one row");
    assert!(same_row(edit, delete), "Edit and Delete share one row");
    assert!(search.min.x < add.min.x, "the search leads the row");
    assert!(add.max.x <= edit.min.x, "Add leads Edit");
    assert!(edit.max.x <= delete.min.x, "Edit leads Delete");
    assert!(
        delete.max.y <= header.min.y,
        "the row stands above the table: {delete:?} {header:?}"
    );
}

#[test]
fn test_editor_lists_the_sex_column_after_name() {
    // Arrange
    let state = editor_state();

    // Act
    let fixture = editor_fixture(&state);
    let name = text_rect(&fixture, "Name");
    let sex = text_rect(&fixture, "Sex");

    // Assert
    assert!(same_row(name, sex), "Sex shares the header row: {name:?}");
    assert!(sex.min.x > name.min.x, "Sex follows Name: {sex:?}");
}

#[test]
fn test_editor_shows_the_riders_recorded_sex_in_the_sex_cell() {
    // Arrange: the ride's one rider is recorded F.
    let state = ride_editor_state();

    // Act
    let fixture = editor_fixture(&state);

    // Assert: the row carries the record's own sex into its cell.
    assert!(
        fixture.texts().iter().any(|run| run.text == "F"),
        "the Sex cell shows the recorded sex"
    );
}

#[test]
fn test_editor_clicking_add_rider_in_this_pass_keeps_the_forms_own_prefill() {
    // Arrange: the editor shows the selected rider, "Ada Lovelace" on plate 123.
    let state = ride_editor_state();
    let mut fixture = editor_fixture(&state);
    let add = fixture.by_label("Add rider…").expect("the Add button");

    // Act: the click opens the Add form on top of the editor in this same pass.
    fixture.click(&add);

    // Assert: the editor's record did not overwrite the form's preloaded fields.
    let shown = state.borrow();
    assert_eq!(
        shown.dialogs.top().map(|dialog| dialog.id),
        Some("add_rider_dlg")
    );
    assert_eq!(
        shown.dialogs.field("first_name_input"),
        Some(""),
        "the Add form keeps its blank first name"
    );
    assert_ne!(
        shown.dialogs.field("plate_input"),
        Some("123"),
        "the Add form keeps its own plate, not the editor's record"
    );
}

// ----------------------------------------------------------------- the notices

#[test]
fn test_editor_shows_the_delete_notice() {
    // Arrange
    let state = editor_state();

    // Act
    let fixture = editor_fixture(&state);

    // Assert: the mockup's exact line.
    assert!(
        paints(&fixture, DELETE_NOTICE),
        "the delete rule shows: {DELETE_NOTICE}"
    );
}

#[test]
fn test_editor_search_has_the_mockups_placeholder() {
    // Arrange
    let state = editor_state();

    // Act
    let fixture = editor_fixture(&state);

    // Assert
    assert!(
        paints(&fixture, "Search plate, name or team"),
        "the search field carries the mockup's prompt"
    );
}

// -------------------------------------------------------------------- the form

#[test]
fn test_form_puts_sex_beside_plate() {
    // Arrange
    let state = add_state();

    // Act
    let fixture = form_fixture(&state);
    let plate = text_rect(&fixture, "Plate");
    let sex = text_rect(&fixture, "Sex");

    // Assert: the mockup's `.grid2` first row, split across the two columns.
    assert!(same_row(plate, sex), "Sex shares Plate's row");
    assert!(sex.min.x > plate.max.x, "Sex takes the right cell");
}

#[test]
fn test_form_puts_last_name_beside_first_name() {
    // Arrange
    let state = add_state();

    // Act
    let fixture = form_fixture(&state);
    let plate = text_rect(&fixture, "Plate");
    let first = text_rect(&fixture, "First name");
    let last = text_rect(&fixture, "Last name");

    // Assert: the grid's second row, under the first.
    assert!(same_row(first, last), "Last name shares First name's row");
    assert!(last.min.x > first.max.x, "Last name takes the right cell");
    assert!(
        first.min.y >= plate.max.y,
        "the second row sits under the first"
    );
}

#[test]
fn test_form_puts_team_alone_on_its_row() {
    // Arrange
    let state = add_state();

    // Act
    let fixture = form_fixture(&state);
    let plate = text_rect(&fixture, "Plate");
    let sex = text_rect(&fixture, "Sex");
    let first = text_rect(&fixture, "First name");
    let last = text_rect(&fixture, "Last name");
    let team = text_rect(&fixture, "Team");

    // Assert: the third row holds Team alone, under the first two rows.
    assert!(team.min.y >= first.max.y, "Team sits under the grid");
    assert!(!same_row(team, plate), "no field shares Team's row");
    assert!(!same_row(team, sex), "no field shares Team's row");
    assert!(!same_row(team, first), "no field shares Team's row");
    assert!(!same_row(team, last), "no field shares Team's row");
}

#[test]
fn test_form_select_fills_its_cell() {
    // Arrange
    let state = add_state();

    // Act
    let fixture = form_fixture(&state);
    let plate = fixture
        .by_role(Role::TEXT_INPUT)
        .first()
        .map(|target| target.rect)
        .expect("the Plate field");
    let sex = fixture
        .by_role(Role::COMBO_BOX)
        .first()
        .map(|target| target.rect)
        .expect("the Sex select");

    // Assert: the select and the field take the same cell, not their text's width.
    assert!(
        (sex.width() - plate.width()).abs() < 8.0,
        "the select fills its cell: {sex:?} {plate:?}"
    );
    assert!(sex.width() > 150.0, "the cell is a column: {sex:?}");
}

#[test]
fn test_form_shows_the_plate_notice() {
    // Arrange
    let state = add_state();

    // Act
    let fixture = form_fixture(&state);

    // Assert: the mockup's exact line.
    assert!(
        paints(&fixture, PLATE_NOTICE),
        "the plate rule shows: {PLATE_NOTICE}"
    );
}

// -------------------------------------------------------------- the selection

/// Return whether the row at *index* is the selected record.
fn selection_at(state: &AppState, index: usize) -> bool {
    let Some(selection) = state.rider_editor.selected.as_ref() else {
        return false;
    };
    state
        .rider_editor
        .rows
        .get(index)
        .is_some_and(|row| selection.entry == row.entry && selection.rider_index == row.rider_index)
}

#[test]
fn test_selection_at_given_no_selection_returns_false() {
    // Arrange: the editor holds a row but nothing is selected.
    let mut state = AppState::blank();
    state.rider_editor.rows = vec![row("123", "Sam Ellis", "River Rats", 0)];

    // Act
    let chosen = selection_at(&state, 0);

    // Assert
    assert!(!chosen);
}

#[test]
fn test_selection_at_given_the_selected_row_returns_true() {
    // Arrange
    let mut state = AppState::blank();
    state.rider_editor.rows = vec![row("123", "Sam Ellis", "River Rats", 0)];
    state.rider_editor.selected = Some(RiderSelection {
        entry: EntryId("e1".to_owned()),
        rider_index: 0,
    });

    // Act
    let chosen = selection_at(&state, 0);

    // Assert
    assert!(chosen);
}

#[test]
fn test_selection_at_given_another_row_returns_false() {
    // Arrange: the selection names the second row.
    let mut state = AppState::blank();
    state.rider_editor.rows = vec![
        row("123", "Sam Ellis", "River Rats", 0),
        row("077", "Ana Ruiz", "River Rats", 1),
    ];
    state.rider_editor.selected = Some(RiderSelection {
        entry: EntryId("e1".to_owned()),
        rider_index: 1,
    });

    // Act
    let chosen = selection_at(&state, 0);

    // Assert
    assert!(!chosen);
}

// ------------------------------------------------------- the filtered table

#[test]
fn test_the_editor_table_keeps_every_filtered_row_of_a_multi_page_roster() {
    // Arrange: 12 riders, every other one on team Alpha.
    let state = Rc::new(RefCell::new(AppState::blank()));
    {
        let mut app = state.borrow_mut();
        let teams = ["Alpha", "Bravo"];
        app.rider_editor.rows = (0..12)
            .map(|index| {
                row(
                    &format!("{index:03}"),
                    &format!("Rider {index}"),
                    teams.get(index % 2).copied().unwrap_or("Alpha"),
                    index,
                )
            })
            .collect();
        app.rider_editor.search = "alpha".to_owned();
    }

    // Act
    let (visible, labels) = {
        let mut app = state.borrow_mut();
        let visible = app.rider_editor.visible().to_vec();
        let labels: Vec<String> = app
            .rider_editor
            .take_table()
            .rows
            .iter()
            .map(|row| row.label.clone())
            .collect();
        (visible, labels)
    };

    // Assert: the filter keeps the Alpha half, and the table keeps every one of them.
    assert_eq!(visible, vec![0, 2, 4, 6, 8, 10]);
    assert_eq!(
        labels,
        vec![
            "Rider 0".to_owned(),
            "Rider 2".to_owned(),
            "Rider 4".to_owned(),
            "Rider 6".to_owned(),
            "Rider 8".to_owned(),
            "Rider 10".to_owned(),
        ]
    );
}
