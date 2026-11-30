// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the ride library's status badge and its four columns.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::Vec2;
use craft::theme::Variant;
use craft::theme::variant::{Emphasis, Tone};
use craft::ui::display::Badge;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::testing::Fixture;
use rivercrossing_ride::RideStatus;
use rstest::rstest;

use super::body;
use crate::ui::presenters::library::RideRowModel;
use crate::ui::state::AppState;

/// Return the mockup's three rides.
fn rows() -> Vec<RideRowModel> {
    vec![
        RideRowModel {
            name: "GORBA EPIC 2026".to_owned(),
            date: "2026-06-13".to_owned(),
            status: RideStatus::Running,
            entries: 175,
        },
        RideRowModel {
            name: "Spring Classic".to_owned(),
            date: "2026-04-18".to_owned(),
            status: RideStatus::Finished,
            entries: 142,
        },
        RideRowModel {
            name: "Test Ride #4".to_owned(),
            date: "2026-03-02".to_owned(),
            status: RideStatus::Draft,
            entries: 0,
        },
    ]
}

/// Return a state whose library holds the mockup's rows.
fn library_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().library.rows = rows();
    state
}

/// Return a fixture showing the library body over *state*.
fn library_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(760.0, 500.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[test]
fn test_library_body_given_rides_draws_each_status_as_a_badge() {
    // Arrange
    let state = library_state();

    // Act
    let fixture = library_fixture(&state);
    let badges = fixture.styles_of(std::any::type_name::<Badge>()).len();

    // Assert: one badge per ride, not a plain text cell.
    assert_eq!(badges, 3, "each ride's status is a badge");
}

#[test]
fn test_library_body_given_a_running_ride_shows_the_status_word() {
    // Arrange
    let state = library_state();

    // Act
    let fixture = library_fixture(&state);
    let shown = fixture.texts().iter().any(|run| run.text == "RUNNING");

    // Assert: the badge says what its tone means.
    assert!(shown, "the RUNNING badge shows its word");
}

#[rstest]
#[case::draft(RideStatus::Draft, Tone::Neutral)]
#[case::running(RideStatus::Running, Tone::Good)]
#[case::finished(RideStatus::Finished, Tone::Info)]
#[case::reopened(RideStatus::Reopened, Tone::Warn)]
fn test_library_body_given_each_status_paints_the_badge_in_its_tone(
    #[case] status: RideStatus,
    #[case] tone: Tone,
) {
    // Arrange: one ride in the given lifecycle status.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().library.rows = vec![RideRowModel {
        name: "Spring Classic".to_owned(),
        date: "2026-04-18".to_owned(),
        status,
        entries: 0,
    }];

    // Act
    let fixture = library_fixture(&state);
    let painted = fixture.styles_of(std::any::type_name::<Badge>());
    let variant = painted.first().map(|seen| seen.variant);

    // Assert: the design pairs each lifecycle state with one tone.
    assert_eq!(variant, Some(Variant::look(Emphasis::Soft, tone)));
}

#[test]
fn test_library_body_given_rides_keeps_its_four_columns() {
    // Arrange
    let state = library_state();

    // Act
    let fixture = library_fixture(&state);
    let headers: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .filter(|text| ["Ride", "Date", "Status", "Entries"].contains(text))
        .collect();

    // Assert
    assert_eq!(headers, ["Ride", "Date", "Status", "Entries"]);
}

/// Return a fixture showing the Delete Ride body over *state*.
fn delete_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        super::delete_body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(420.0, 240.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[test]
fn test_delete_body_caption_names_the_confirmation_the_contract_requires() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = delete_fixture(&state);
    let texts: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert
    assert!(
        texts.contains(&"Type the ride name to confirm"),
        "the field caption carries the contract copy: {texts:?}"
    );
    assert!(
        !texts.contains(&"Ride name"),
        "the field caption no longer reads Ride name"
    );
}

#[test]
fn test_delete_body_confirm_field_fills_the_body_width() {
    // Arrange: the 440 pt narrow dialog, pinned to its own body width.
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open("delete_ride_dlg", None)
        .expect("the delete dialog opens");
    let spec = crate::ui::dialogs::spec::spec("delete_ride_dlg").expect("the frozen delete dialog");
    let expected = Rc::new(RefCell::new(0.0_f32));
    let sink = Rc::clone(&expected);
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| {
        *sink.borrow_mut() = crate::ui::views::dialogs::body_min_width(ui, spec);
        crate::ui::views::dialogs::show(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(520.0, 400.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);

    // Act
    let field = fixture
        .by_role(Role::TEXT_INPUT)
        .first()
        .map(|target| target.rect)
        .expect("the typed confirm field shows");
    let expected = *expected.borrow();

    // Assert: the field spans the body, within a few points of its body width.
    assert!(
        (field.width() - expected).abs() <= 4.0,
        "the confirm field fills the {expected}-point body: {field:?}"
    );
}
