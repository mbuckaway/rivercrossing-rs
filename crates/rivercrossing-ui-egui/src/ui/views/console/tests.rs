// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the console: the rail's gate hints and hover, and the ride header's statistics.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use craft::egui::{Color32, Event, Id, Rect, Shape, Ui, Vec2};
use craft::theme::{Srgba, TypeRole};
use craft::ui::contract::Show as _;
use craft::ui::display::Text;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::runtime::env::Env;
use craft::ui::testing::Fixture;
use rivercrossing_cards::{JokersMode, Shoe};
use rivercrossing_ride::{
    EntryMode, PlateModel, RideConfig, RideConfigParams, RideEngine, SystemClock,
};
use rivercrossing_roster::roster::Roster;
use rivercrossing_roster::types::Rider;
use rstest::rstest;

use super::{
    FEED_TABLE, MIXED_RIDES_ONLY, NEEDS_RIDE, NO_AUDIT_ROWS, NOT_AVAILABLE_NOW, clocks_row, docks,
    entry_row, feed_columns, header, rail, rail_activate, rail_entry, rail_hint, review_panel,
};
use crate::ui::action::enable::{GateState, RidePhase};
use crate::ui::action::id::{
    ActionId, MI_AUDIT_TRAIL, MI_CHECK_RIDER_ISSUES, MI_OPEN_LIBRARY, MI_RIDER_EDITOR,
    MI_STANDINGS, MI_START_RIDE, MI_TEAM_EDITOR, WX_ID_PREFERENCES,
};
use crate::ui::layout;
use crate::ui::state::{AppState, ConsoleTab, LoadedRide};

/// Return the gate a running mixed ride gives, with an audit row when `has_audit_row` is set.
fn mixed_running_gate(has_audit_row: bool) -> GateState {
    GateState {
        phase: RidePhase::Running,
        teams_enabled: true,
        has_crossing: true,
        has_audit_row,
        ..GateState::default()
    }
}

/// Return the gate a running solo ride with an audit row gives.
fn solo_running_gate() -> GateState {
    GateState {
        phase: RidePhase::Running,
        teams_enabled: false,
        has_crossing: true,
        has_audit_row: true,
        ..GateState::default()
    }
}

// ------------------------------------------------------------------ rail hints

#[rstest]
#[case::library(MI_OPEN_LIBRARY, None)]
#[case::riders(MI_RIDER_EDITOR, Some(NEEDS_RIDE))]
#[case::teams(MI_TEAM_EDITOR, Some(NEEDS_RIDE))]
#[case::issues(MI_CHECK_RIDER_ISSUES, Some(NEEDS_RIDE))]
#[case::standings(MI_STANDINGS, None)]
#[case::audit(MI_AUDIT_TRAIL, Some(NEEDS_RIDE))]
#[case::settings(WX_ID_PREFERENCES, None)]
fn test_rail_hint_with_no_ride_names_the_missing_ride(
    #[case] action: ActionId,
    #[case] expected: Option<&'static str>,
) {
    // Arrange
    let gate = GateState::default();

    // Act
    let hint = rail_hint(action, gate);

    // Assert
    assert_eq!(hint, expected);
}

#[rstest]
#[case::library(MI_OPEN_LIBRARY, None)]
#[case::riders(MI_RIDER_EDITOR, None)]
#[case::teams(MI_TEAM_EDITOR, None)]
#[case::issues(MI_CHECK_RIDER_ISSUES, None)]
#[case::standings(MI_STANDINGS, None)]
#[case::audit(MI_AUDIT_TRAIL, Some(NO_AUDIT_ROWS))]
#[case::settings(WX_ID_PREFERENCES, None)]
fn test_rail_hint_on_a_running_mixed_ride_names_the_missing_audit_row(
    #[case] action: ActionId,
    #[case] expected: Option<&'static str>,
) {
    // Arrange: a mixed ride with crossings but no audit row.
    let gate = mixed_running_gate(false);

    // Act
    let hint = rail_hint(action, gate);

    // Assert
    assert_eq!(hint, expected);
}

#[rstest]
#[case::library(MI_OPEN_LIBRARY)]
#[case::riders(MI_RIDER_EDITOR)]
#[case::teams(MI_TEAM_EDITOR)]
#[case::issues(MI_CHECK_RIDER_ISSUES)]
#[case::standings(MI_STANDINGS)]
#[case::audit(MI_AUDIT_TRAIL)]
#[case::settings(WX_ID_PREFERENCES)]
fn test_rail_hint_on_a_running_mixed_ride_with_an_audit_row_gives_no_hint(
    #[case] action: ActionId,
) {
    // Arrange: every rail gate passes.
    let gate = mixed_running_gate(true);

    // Act
    let hint = rail_hint(action, gate);

    // Assert
    assert_eq!(hint, None);
}

#[rstest]
#[case::library(MI_OPEN_LIBRARY, None)]
#[case::riders(MI_RIDER_EDITOR, None)]
#[case::teams(MI_TEAM_EDITOR, Some(MIXED_RIDES_ONLY))]
#[case::issues(MI_CHECK_RIDER_ISSUES, None)]
#[case::standings(MI_STANDINGS, None)]
#[case::audit(MI_AUDIT_TRAIL, None)]
#[case::settings(WX_ID_PREFERENCES, None)]
fn test_rail_hint_on_a_running_solo_ride_names_mixed_rides_only(
    #[case] action: ActionId,
    #[case] expected: Option<&'static str>,
) {
    // Arrange
    let gate = solo_running_gate();

    // Act
    let hint = rail_hint(action, gate);

    // Assert
    assert_eq!(hint, expected);
}

#[test]
fn test_rail_hint_on_a_muted_action_outside_the_rail_says_not_available() {
    // Arrange: a running mixed ride, where Start Ride has already passed its gate.
    let gate = mixed_running_gate(true);

    // Act
    let hint = rail_hint(MI_START_RIDE, gate);

    // Assert
    assert_eq!(hint, Some(NOT_AVAILABLE_NOW));
}

// ------------------------------------------------------------- the hover state

/// Return the fill colour a rail entry paints under the pointer.
fn hover_fill(ui: &Ui) -> Color32 {
    Color32::from(Srgba::from(Env::of(ui).tokens.color.state.hover))
}

/// Return the rects the frame filled with *fill*.
fn filled_cells(shapes: &[Shape], fill: Color32) -> Vec<Rect> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
            _ => None,
        })
        .collect()
}

/// Return a fixture that shows two rail entries, the second one live when `second_enabled` is set.
fn two_entry_fixture(second_enabled: bool) -> (Fixture, Color32) {
    let fill = Rc::new(Cell::new(Color32::TRANSPARENT));
    let painted = Rc::clone(&fill);
    let mut fixture = Fixture::new(move |ui| {
        painted.set(hover_fill(ui));
        ui.push_id("library", |ui| {
            let _ = rail_entry(ui, "Library", "folder_open", true, None);
        });
        ui.push_id("riders", |ui| {
            let _ = rail_entry(ui, "Riders", "grid", second_enabled, None);
        });
    });
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(1);
    (fixture, fill.get())
}

#[test]
fn test_rail_entry_hover_fills_only_the_entry_under_the_pointer() {
    // Arrange: two enabled entries.
    let (mut fixture, fill) = two_entry_fixture(true);
    let library = fixture.by_label("Library").expect("the first rail entry");
    let riders = fixture.by_label("Riders").expect("the second rail entry");

    // Act: the pointer rests on the first entry.
    let shapes = fixture.frame_shapes_with(vec![Event::PointerMoved(library.center())]);

    // Assert
    let cells = filled_cells(&shapes, fill);
    assert!(!cells.is_empty(), "the entry under the pointer fills");
    assert!(
        cells
            .iter()
            .all(|cell| cell.contains(library.center()) && !cell.contains(riders.center())),
        "the hover belongs to the entry under the pointer alone"
    );
}

#[test]
fn test_rail_entry_hover_fills_the_second_entry_at_its_own_place() {
    // Arrange: two enabled entries.
    let (mut fixture, fill) = two_entry_fixture(true);
    let library = fixture.by_label("Library").expect("the first rail entry");
    let riders = fixture.by_label("Riders").expect("the second rail entry");

    // Act: the pointer rests on the second entry.
    let shapes = fixture.frame_shapes_with(vec![Event::PointerMoved(riders.center())]);

    // Assert
    let cells = filled_cells(&shapes, fill);
    assert!(!cells.is_empty(), "the entry under the pointer fills");
    assert!(
        cells
            .iter()
            .all(|cell| cell.contains(riders.center()) && !cell.contains(library.center())),
        "the hover follows the pointer to the second entry"
    );
}

#[test]
fn test_rail_entry_hover_leaves_a_muted_entry_unfilled() {
    // Arrange: the second entry is muted.
    let (mut fixture, fill) = two_entry_fixture(false);
    let riders = fixture.by_label("Riders").expect("the second rail entry");

    // Act: the pointer rests on the muted entry.
    let shapes = fixture.frame_shapes_with(vec![Event::PointerMoved(riders.center())]);

    // Assert
    assert_eq!(filled_cells(&shapes, fill), Vec::<Rect>::new());
}

// ------------------------------------------------------------- the rail's click

/// What a click on a rail entry should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RailClick {
    /// The entry runs its action, which opens the named window.
    Window(&'static str),
    /// The entry cannot run, so it opens the dialog that names the reason.
    Unavailable(&'static str),
}

/// Return the blank state over a draft ride in *mode* with *`audit_rows`* audit rows.
fn state_with_ride(mode: EntryMode, audit_rows: usize) -> AppState {
    let mut state = AppState::blank();
    let mut ride = fixture_ride();
    ride.config.entry_mode = mode;
    state.ride = Some(ride);
    state.audit_row_count = audit_rows;
    state
}

/// Return a fixture showing the console's rail over *state*.
fn rail_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| rail(ui, &mut shown.borrow_mut()));
    fixture.room(Vec2::new(240.0, 480.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(1);
    fixture
}

#[rstest]
#[case::library("Library", RailClick::Window("ride_library_dlg"))]
#[case::riders("Riders", RailClick::Unavailable(NEEDS_RIDE))]
#[case::teams("Teams", RailClick::Unavailable(NEEDS_RIDE))]
#[case::issues("Issues", RailClick::Unavailable(NEEDS_RIDE))]
#[case::standings("Standings", RailClick::Window("results_dlg"))]
#[case::audit("Audit", RailClick::Unavailable(NEEDS_RIDE))]
#[case::settings("Settings", RailClick::Window("settings_dlg"))]
fn test_rail_click_with_no_ride_opens_the_window_or_names_the_reason(
    #[case] label: &'static str,
    #[case] expected: RailClick,
) {
    // Arrange: the launch state, where the ride and the audit rows are missing.
    let state = Rc::new(RefCell::new(AppState::blank()));
    let mut fixture = rail_fixture(&state);
    let entry = fixture.by_label(label).expect("the rail entry");

    // Act
    fixture.click(&entry);

    // Assert: the click reaches its action or its reason.
    let shown = state.borrow();
    match expected {
        RailClick::Window(id) => {
            assert_eq!(shown.dialogs.top().map(|dialog| dialog.id), Some(id));
            assert_eq!(shown.unavailable_message, None);
        }
        RailClick::Unavailable(reason) => {
            assert_eq!(
                shown.dialogs.top().map(|dialog| dialog.id),
                Some("feature_unavailable_dlg")
            );
            assert_eq!(shown.unavailable_message.as_deref(), Some(reason));
        }
    }
}

#[test]
fn test_rail_click_on_teams_on_a_solo_ride_names_mixed_rides_only() {
    // Arrange: a draft solo ride with an audit row, so only Teams is muted.
    let state = Rc::new(RefCell::new(state_with_ride(EntryMode::Solo, 1)));
    let mut fixture = rail_fixture(&state);
    let entry = fixture.by_label("Teams").expect("the Teams entry");

    // Act
    fixture.click(&entry);

    // Assert
    let shown = state.borrow();
    assert_eq!(shown.unavailable_message.as_deref(), Some(MIXED_RIDES_ONLY));
    assert_eq!(
        shown.dialogs.top().map(|dialog| dialog.id),
        Some("feature_unavailable_dlg")
    );
}

#[test]
fn test_rail_click_on_audit_with_no_audit_rows_names_the_missing_rows() {
    // Arrange: a draft mixed ride that holds no audit row.
    let state = Rc::new(RefCell::new(state_with_ride(EntryMode::Mixed, 0)));
    let mut fixture = rail_fixture(&state);
    let entry = fixture.by_label("Audit").expect("the Audit entry");

    // Act
    fixture.click(&entry);

    // Assert
    let shown = state.borrow();
    assert_eq!(shown.unavailable_message.as_deref(), Some(NO_AUDIT_ROWS));
    assert_eq!(
        shown.dialogs.top().map(|dialog| dialog.id),
        Some("feature_unavailable_dlg")
    );
}

#[test]
fn test_rail_activate_given_a_muted_entry_without_a_hint_names_not_available_now() {
    // Arrange
    let mut state = AppState::blank();

    // Act: an entry that the rail mutes for a reason no sentence explains.
    rail_activate(&mut state, MI_RIDER_EDITOR, false, None);

    // Assert
    assert_eq!(
        state.unavailable_message.as_deref(),
        Some(NOT_AVAILABLE_NOW)
    );
    assert_eq!(
        state.dialogs.top().map(|dialog| dialog.id),
        Some("feature_unavailable_dlg")
    );
}

#[test]
fn test_rail_entry_given_a_muted_entry_reports_enabled_with_its_gate_description() {
    // Arrange: a muted entry that still carries its reason.
    let mut fixture = Fixture::new(|ui| {
        let _ = rail_entry(ui, "Riders", "grid", false, Some(NEEDS_RIDE));
    });
    fixture.room(Vec2::new(200.0, 100.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(1);

    // Act
    let target = fixture.by_label("Riders").expect("the muted rail entry");

    // Assert: the cell now acts, so it is not disabled, and it still explains its gate.
    assert!(!fixture.tree().is_disabled_key(target.node));
    assert_eq!(fixture.tree().description_of(target.node), Some(NEEDS_RIDE));
}

// ------------------------------------------------------------------ the ride header

/// Return a loaded ride carrying the mockup's identity.
fn fixture_ride() -> LoadedRide {
    let config = RideConfig::new(RideConfigParams {
        name: "GORBA EPIC 2026".to_owned(),
        event_date: time::Date::from_calendar_date(2026, time::Month::June, 13)
            .expect("the mockup date"),
        venue: "GORBA Park".to_owned(),
        lap_km: 7.5,
        organizer: "GORBA".to_owned(),
        scorer: "M. Buckaway".to_owned(),
        min_lap_s: 1200,
        planned_duration_s: 14_400,
        ..RideConfigParams::default()
    })
    .expect("the fixture config");
    let roster = Roster::new(EntryMode::Mixed, 4, PlateModel::RiderPooled, Some(7))
        .expect("the fixture roster");
    let shoe = Shoe::new(8, 1, 7, JokersMode::Total).expect("the fixture shoe");
    let engine = RideEngine::new(config.clone(), shoe, SystemClock, roster.clone());
    LoadedRide {
        ride_id: 1,
        config,
        roster,
        engine,
    }
}

/// Return a fixture showing the console's ride header in a wide room.
fn header_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        header(ui, &mut shown.borrow_mut(), 1000.0);
    });
    fixture.room(Vec2::new(1100.0, 200.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    fixture
}

#[test]
fn test_header_with_no_ride_writes_an_em_dash_under_every_caption() {
    // Arrange: the launch state, with no ride loaded.
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = header_fixture(&state);
    let shown: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert: one badge, the logo tile, then every caption over its value, and no empty string.
    let expected = [
        "NO RIDE",
        "LOGO",
        "Ride",
        "—",
        "Date",
        "—",
        "Venue",
        "—",
        "Organizer",
        "—",
        "Scorer",
        "—",
        "Lap km",
        "—",
        "Current lap",
        "—",
    ];
    assert_eq!(shown, expected);
}

#[test]
fn test_header_with_a_ride_shows_each_value_under_its_frozen_id() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().ride = Some(fixture_ride());

    // Act
    let fixture = header_fixture(&state);
    let name_of = |id: &str| {
        fixture
            .node_of(Id::unique(id))
            .and_then(|target| fixture.tree().name_of(target.node))
            .map(str::to_owned)
    };

    // Assert: the frozen ids survive, and each shows the presenter's value.
    assert_eq!(
        name_of("ride_name_value"),
        Some("GORBA EPIC 2026".to_owned())
    );
    assert_eq!(name_of("ride_date_value"), Some("2026-06-13".to_owned()));
    assert_eq!(name_of("ride_venue_value"), Some("GORBA Park".to_owned()));
    assert_eq!(name_of("ride_organizer_value"), Some("GORBA".to_owned()));
    assert_eq!(name_of("ride_scorer_value"), Some("M. Buckaway".to_owned()));
    assert_eq!(name_of("ride_lap_km_value"), Some("7.5".to_owned()));
    assert_eq!(name_of("current_lap_lbl"), Some("0".to_owned()));
}

// ------------------------------------------------------------------ the clocks

/// The size reference painted beside the clock row: the largest inline role below the readout.
///
/// A caption is smaller than the readout even at body size, so the caption alone cannot catch
/// a reading left at the body size. A readout taller than a heading run is drawn above every
/// ordinary text role, which is what the mockup's 22 px readout is. Comparing two painted runs
/// keeps the assertion off a hard-coded point size.
const CLOCK_SIZE_REFERENCE: &str = "Reference";

/// Return a fixture showing the console's clock row and one heading-size reference run.
fn clocks_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        clocks_row(ui, &mut shown.borrow_mut(), 1000.0);
        let _ = Text::new(CLOCK_SIZE_REFERENCE)
            .role(TypeRole::Heading)
            .show(ui);
    });
    fixture.room(Vec2::new(1100.0, 260.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    fixture
}

/// Return the rects of every painted run whose text is exactly *text*.
fn text_rects(fixture: &Fixture, text: &str) -> Vec<Rect> {
    fixture
        .texts()
        .iter()
        .filter(|run| run.text == text)
        .map(|run| run.rect)
        .collect()
}

/// Return the rect of the first painted run whose text is exactly *text*.
fn text_rect(fixture: &Fixture, text: &str) -> Rect {
    text_rects(fixture, text)
        .into_iter()
        .next()
        .expect("the run shows")
}

#[test]
fn test_clocks_row_draft_readings_exceed_heading_size() {
    // Arrange: a Draft ride reads a deterministic 0:00:00 in both clocks: the engine reports
    // zero elapsed and zero remaining until it starts, whatever the wall clock reads.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().ride = Some(fixture_ride());

    // Act
    let fixture = clocks_fixture(&state);
    let readings = text_rects(&fixture, "0:00:00");
    let elapsed_caption = text_rect(&fixture, "Elapsed");
    let remaining_caption = text_rect(&fixture, "Remaining");
    let reference = text_rect(&fixture, CLOCK_SIZE_REFERENCE);

    // Assert: both readings keep their text, clear their captions and clear heading size.
    assert_eq!(readings.len(), 2);
    assert!(
        readings
            .iter()
            .all(|rect| rect.height() > elapsed_caption.height())
    );
    assert!(
        readings
            .iter()
            .all(|rect| rect.height() > remaining_caption.height())
    );
    assert!(
        readings
            .iter()
            .all(|rect| rect.height() > reference.height())
    );
}

// ------------------------------------------------------------------ the entry row

/// Return a loaded ride whose engine has started, so the plate entry is open.
fn started_ride() -> LoadedRide {
    let mut ride = fixture_ride();
    // The engine refuses to start a roster with no riders, so the fixture adds one.
    ride.roster
        .create_solo_entry(
            Rider {
                first_name: "Ada".to_owned(),
                last_name: "Lovelace".to_owned(),
                ..Rider::default()
            },
            "101",
        )
        .expect("the fixture rider is added");
    let shoe = Shoe::new(8, 1, 7, JokersMode::Total).expect("the fixture shoe");
    ride.engine = RideEngine::new(ride.config.clone(), shoe, SystemClock, ride.roster.clone());
    ride.engine.start(None).expect("the fixture ride starts");
    ride
}

/// Return a fixture showing the console's plate-entry row over *state*.
fn entry_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        entry_row(ui, &mut shown.borrow_mut(), 1000.0);
    });
    fixture.room(Vec2::new(1100.0, 140.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    fixture
}

#[test]
fn test_entry_row_with_no_ride_closes_the_plate_and_the_record_button() {
    // Arrange: the launch state, with no ride running.
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = entry_fixture(&state);
    let plate = fixture
        .by_role(Role::TEXT_INPUT)
        .first()
        .map(|target| target.node)
        .expect("the plate field shows");
    let record = fixture
        .by_label(super::labels::RECORD_LABEL)
        .expect("the Record button shows");
    let hint = fixture
        .texts()
        .iter()
        .any(|run| run.text == "start the ride to record");

    // Assert: the closed entry is disabled and its hint says why.
    assert!(
        fixture.tree().is_disabled_key(plate),
        "the plate field is closed"
    );
    assert!(
        fixture.tree().is_disabled_key(record.node),
        "Record is disabled"
    );
    assert!(hint, "the plate hint names how to open the entry");
}

#[test]
fn test_entry_row_on_a_running_ride_opens_the_plate_and_the_record_button() {
    // Arrange: a started ride.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().ride = Some(started_ride());

    // Act
    let fixture = entry_fixture(&state);
    let plate = fixture
        .by_role(Role::TEXT_INPUT)
        .first()
        .map(|target| target.node)
        .expect("the plate field shows");
    let record = fixture
        .by_label(super::labels::RECORD_LABEL)
        .expect("the Record button shows");
    let closed_hint = fixture
        .texts()
        .iter()
        .any(|run| run.text == "start the ride to record");

    // Assert: the open entry takes input and Record records.
    assert!(
        !fixture.tree().is_disabled_key(plate),
        "the plate field is open"
    );
    assert!(
        !fixture.tree().is_disabled_key(record.node),
        "Record is enabled"
    );
    assert!(!closed_hint, "the closed hint is gone once the entry opens");
}

// -------------------------------------------------------- export outcome

/// Return a fixture showing the status bar over *state*.
fn status_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        super::status_bar(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(900.0, 120.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[test]
fn test_status_bar_given_a_finished_export_names_the_file_and_offers_open() {
    // Arrange
    let mut state = AppState::blank();
    state.exported_file = Some(std::path::PathBuf::from("/tmp/results.html"));
    let state = Rc::new(RefCell::new(state));

    // Act
    let fixture = status_fixture(&state);
    let texts: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert: the notice names the file, not the whole path, and offers Open.
    assert!(
        texts.contains(&"Exported results.html"),
        "the success notice names the file: {texts:?}"
    );
    assert!(texts.contains(&"Open"), "the notice is actionable");
}

#[test]
fn test_status_bar_given_the_open_action_queues_the_file() {
    // Arrange
    let path = std::path::PathBuf::from("/tmp/results.html");
    let mut state = AppState::blank();
    state.exported_file = Some(path.clone());
    let state = Rc::new(RefCell::new(state));
    let mut fixture = status_fixture(&state);
    let open = fixture.by_label("Open").expect("the Open action");

    // Act
    fixture.click(&open);

    // Assert
    let queued = state.borrow().open_export.clone();
    assert_eq!(queued, Some(path));
}

// ------------------------------------------------------------- the review notebook

/// Return a fixture showing the console's review notebook over *state*.
fn review_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        review_panel(ui, &mut shown.borrow_mut(), 320.0);
    });
    fixture.room(Vec2::new(700.0, 420.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[rstest]
#[case::riders("Riders", ConsoleTab::NeedsReview, ConsoleTab::Riders)]
#[case::needs_review("Needs Review", ConsoleTab::Riders, ConsoleTab::NeedsReview)]
fn test_review_panel_clicking_a_tab_shows_that_tab(
    #[case] label: &str,
    #[case] start: ConsoleTab,
    #[case] expected: ConsoleTab,
) {
    // Arrange: the notebook starts on the tab the click leaves.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().console_tab = start;
    let mut fixture = review_fixture(&state);
    let tab = fixture.by_label(label).expect("the review tab");

    // Act
    fixture.click(&tab);

    // Assert: the click reaches the notebook's stored tab.
    assert_eq!(state.borrow().console_tab, expected);
}

// ------------------------------------------------------------- the feed columns

#[rstest]
#[case::both_off(false, false, vec!["time", "plate", "name", "team", "card", "lap"])]
#[case::lap_time_on(true, false, vec!["time", "plate", "name", "team", "card", "lap", "lap_time"])]
#[case::total_on(false, true, vec!["time", "plate", "name", "team", "card", "lap", "total"])]
#[case::both_on(
    true,
    true,
    vec!["time", "plate", "name", "team", "card", "lap", "lap_time", "total"]
)]
fn test_feed_columns_given_the_time_settings_show_the_expected_keys(
    #[case] show_lap_time: bool,
    #[case] show_total: bool,
    #[case] expected: Vec<&'static str>,
) {
    // Act
    let columns = feed_columns(show_lap_time, show_total);
    let keys: Vec<&str> = columns
        .iter()
        .filter_map(|column| column.key.as_str())
        .collect();

    // Assert
    assert_eq!(keys, expected);
}

#[test]
fn test_feed_columns_given_both_settings_keep_the_design_widths_weights_and_numbers() {
    // Act
    let columns = feed_columns(true, true);
    let defaults: Vec<f32> = columns.iter().map(|column| column.default).collect();
    let weights: Vec<f32> = columns.iter().map(|column| column.weight).collect();
    let numeric: Vec<bool> = columns.iter().map(|column| column.numeric).collect();

    // Assert: the six base columns keep the widths `layout` owns; Lap time and Total follow them
    // at the same 80 points `feed_columns` gives them.
    let mut expected = layout::FEED_BASE_WIDTHS.to_vec();
    expected.extend([80.0, 80.0]);
    assert_eq!(defaults, expected);
    assert_eq!(weights, vec![0.0, 0.0, 2.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
    assert_eq!(
        numeric,
        vec![true, true, false, false, false, true, true, true]
    );
}

// -------------------------------------------------------------- the splitter line

/// Return the vertical line segments *x* runs down, with their width and colour.
fn vertical_lines(shapes: &[Shape], x: f32) -> Vec<(f32, Color32)> {
    shapes
        .iter()
        .filter_map(|shape| match shape {
            Shape::LineSegment { points, stroke } => {
                ((points[0].x - x).abs() < 0.5).then_some((stroke.width, stroke.color))
            }
            _ => None,
        })
        .collect()
}

/// Return a fixture showing the console's two docks, with the splitter's hover and border colours.
fn docks_fixture(state: &Rc<RefCell<AppState>>) -> (Fixture, Color32, Color32) {
    let shown = Rc::clone(state);
    let hover = Rc::new(Cell::new(Color32::TRANSPARENT));
    let border = Rc::new(Cell::new(Color32::TRANSPARENT));
    let (hover_seen, border_seen) = (Rc::clone(&hover), Rc::clone(&border));
    let mut fixture = Fixture::new(move |ui| {
        hover_seen.set(Color32::from(Srgba::from(
            Env::of(ui).tokens.color.state.hover,
        )));
        border_seen.set(Color32::from(Srgba::from(
            Env::of(ui).tokens.color.line.border,
        )));
        docks(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(1500.0, 600.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    (fixture, hover.get(), border.get())
}

#[test]
fn test_main_splitter_at_rest_paints_a_one_point_border_line() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    let (mut fixture, _, border) = docks_fixture(&state);
    let handle = fixture
        .by_label("Main splitter")
        .expect("the main splitter");

    // Act
    let shapes = fixture.frame_shapes_with(Vec::new());

    // Assert: one hairline in the border colour.
    let lines = vertical_lines(&shapes, handle.center().x);
    let widths: Vec<u32> = lines.iter().map(|(width, _)| width.to_bits()).collect();
    assert_eq!(widths, vec![1.0_f32.to_bits()]);
    assert_eq!(lines.first().map(|(_, colour)| *colour), Some(border));
}

#[test]
fn test_main_splitter_hover_paints_a_two_point_hover_line() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));
    let (mut fixture, hover, _) = docks_fixture(&state);
    let handle = fixture
        .by_label("Main splitter")
        .expect("the main splitter");

    // Act: the pointer rests on the handle.
    let shapes = fixture.frame_shapes_with(vec![Event::PointerMoved(handle.center())]);

    // Assert: the line thickens into the hover colour.
    let lines = vertical_lines(&shapes, handle.center().x);
    let widths: Vec<u32> = lines.iter().map(|(width, _)| width.to_bits()).collect();
    assert_eq!(widths, vec![2.0_f32.to_bits()]);
    assert_eq!(lines.first().map(|(_, colour)| *colour), Some(hover));
}

#[test]
fn test_main_splitter_drag_moves_the_sash_and_saves_it() {
    // Arrange: a state whose settings are written inside a fresh temporary directory.
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("settings.json");
    let mut app = AppState::blank();
    app.settings_path = path.clone();
    let state = Rc::new(RefCell::new(app));
    let (mut fixture, _, _) = docks_fixture(&state);
    let handle = fixture
        .by_label("Main splitter")
        .expect("the main splitter");

    // Act: the pointer drags the handle 80 points right and releases.
    fixture.drag(&handle, Vec2::new(80.0, 0.0));

    // Assert: the sash moved and the release saved it.
    assert_eq!(state.borrow().dock_sash.to_bits(), 930.0_f32.to_bits());
    assert_eq!(state.borrow().settings.splitter_sash, Some(930));
    let (stored, warnings) = rivercrossing_store::load_settings(&path);
    assert_eq!(stored.splitter_sash, Some(930));
    assert_eq!(warnings.len(), 0);
}

#[test]
fn test_feed_resize_event_stores_a_clamped_width() {
    // Arrange
    let mut state = AppState::blank();
    let key = feed_columns(false, false)
        .into_iter()
        .next()
        .expect("the time column")
        .key;

    // Act
    state.resized(FEED_TABLE, key.clone(), 20.0, 44.0);

    // Assert
    let stored = state
        .column_widths
        .get(FEED_TABLE)
        .and_then(|widths| widths.get(&key))
        .copied();
    assert_eq!(stored, Some(44.0));
}
