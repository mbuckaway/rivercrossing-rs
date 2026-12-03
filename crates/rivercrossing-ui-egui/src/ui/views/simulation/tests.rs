// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the simulator form's four-row two-column grid.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Rect, Vec2};
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::testing::Fixture;

use super::{form_body, interval_range};
use crate::ui::state::AppState;

/// Return a state with the simulator dialog open, so its frozen fields can be written.
fn simulation_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    let opened = state.borrow_mut().dialogs.open("simulation_dlg", None);

    // The frozen dialog accepts its own id.
    assert_eq!(opened, Ok(()));
    state
}

/// Return a fixture showing the simulator body over *state* in a default-tier room.
fn simulation_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        form_body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(760.0, 720.0));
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

/// Return whether two rects share a vertical band.
fn same_row(left: Rect, right: Rect) -> bool {
    left.min.y < right.max.y && right.min.y < left.max.y
}

#[test]
fn test_simulation_pairs_the_eight_controls_in_four_rows() {
    // Arrange
    let state = simulation_state();

    // Act
    let fixture = simulation_fixture(&state);
    let riders = text_rect(&fixture, "Number of riders");
    let teams = text_rect(&fixture, "Number of teams");
    let solo = text_rect(&fixture, "Solo riders");
    let laps = text_rect(&fixture, "Laps");
    let interval = text_rect(&fixture, "Interval (minutes)");
    let short_lap = text_rect(&fixture, "Short-lap riders");
    let lapped = text_rect(&fixture, "Lapped riders");
    let team_stop = text_rect(&fixture, "Team riders who stop");

    // Assert: the mockup's four rows, each a left and a right cell.
    assert!(same_row(riders, teams), "{riders:?} {teams:?}");
    assert!(same_row(solo, laps), "{solo:?} {laps:?}");
    assert!(same_row(interval, short_lap), "{interval:?} {short_lap:?}");
    assert!(same_row(lapped, team_stop), "{lapped:?} {team_stop:?}");
    assert!(
        teams.min.x > riders.min.x,
        "the right cell follows the left"
    );
    assert!(laps.min.x > solo.min.x, "the right cell follows the left");
    assert!(
        short_lap.min.x > interval.min.x,
        "the right cell follows the left"
    );
    assert!(
        team_stop.min.x > lapped.min.x,
        "the right cell follows the left"
    );
}

#[test]
fn test_simulation_stacks_the_four_rows_down_the_body() {
    // Arrange
    let state = simulation_state();

    // Act
    let fixture = simulation_fixture(&state);
    let first = text_rect(&fixture, "Number of riders");
    let second = text_rect(&fixture, "Solo riders");
    let third = text_rect(&fixture, "Interval (minutes)");
    let fourth = text_rect(&fixture, "Lapped riders");

    // Assert: each row sits below the one above it.
    assert!(second.min.y >= first.max.y, "{first:?} {second:?}");
    assert!(third.min.y >= second.max.y, "{second:?} {third:?}");
    assert!(fourth.min.y >= third.max.y, "{third:?} {fourth:?}");
}

#[test]
fn test_simulation_given_a_refusal_shows_the_infobar() {
    // Arrange: the last Check or GO refused the settings.
    let state = simulation_state();
    state.borrow_mut().sim_message =
        Some("Team riders = teams × riders per team (2–4 per team).".to_owned());

    // Act
    let fixture = simulation_fixture(&state);
    let shown = fixture
        .texts()
        .iter()
        .any(|run| run.text.contains("Team riders = teams"));

    // Assert
    assert!(shown, "the simulator infobar shows the refusal");
}

#[test]
fn test_interval_range_given_the_simulator_bounds_matches_them() {
    // Arrange: the simulator validates the interval against its own named window.

    // Act
    let range = interval_range();

    // Assert: the simulator's documented 1..=240 minute window.
    assert_eq!((*range.start(), *range.end()), (1.0, 240.0));
}
