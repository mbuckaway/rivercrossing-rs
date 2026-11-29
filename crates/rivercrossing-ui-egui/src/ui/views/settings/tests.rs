// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the Settings dialog's section headings, its average-speed column and its
//! default-tier frame.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::Vec2;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::testing::Fixture;

use super::body;
use crate::ui::state::AppState;
use crate::ui::views::dialogs::{self, show};

/// Return a state whose settings form is open on the stored values.
fn settings_state() -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().open_settings();
    state
}

/// Return a fixture showing the settings body over *state* in a default-tier room.
fn body_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(720.0, 720.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[test]
fn test_settings_body_draws_no_section_heading() {
    // Arrange
    let state = settings_state();

    // Act
    let fixture = body_fixture(&state);
    let headings: Vec<&str> = fixture
        .by_role(Role::HEADING)
        .into_iter()
        .filter_map(|target| fixture.tree().name_of(target.node))
        .collect();

    // Assert: the design's "Appearance" and "Console" are quiet captions, not ruled headings.
    assert!(
        headings.is_empty(),
        "the settings body draws no section heading: {headings:?}"
    );
    let shown: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();
    assert!(
        shown.contains(&"Appearance"),
        "the Appearance caption still paints: {shown:?}"
    );
    assert!(
        shown.contains(&"Console"),
        "the Console caption still paints: {shown:?}"
    );
}

#[test]
fn test_settings_avg_speed_given_its_field_stays_in_the_designs_narrow_cell() {
    // Arrange: the mockup caps the average-speed field's cell at 220 points.
    let state = settings_state();
    let fixture = body_fixture(&state);

    // Act
    let spinner = fixture
        .by_role(Role::SPIN_BUTTON)
        .first()
        .copied()
        .expect("the average-speed spin shows");

    // Assert: the rendered field, not a mirror of its constant, stays inside the 220-point cell
    // the design gives it. Craft content-sizes the leaf, so it is never wider than the cell.
    assert_eq!(
        fixture.tree().name_of(spinner.node),
        Some("Avg Lap Time (kmh)")
    );
    assert!(
        spinner.rect.width() > 0.0 && spinner.rect.width() <= 220.0,
        "the average-speed spin stays inside its 220-point cell: {:?}",
        spinner.rect
    );
}

#[test]
fn test_settings_dialog_given_its_form_renders_the_default_tier() {
    // Arrange: the tier test opens a blank state, whose settings form draws nothing.
    let state = settings_state();
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| show(ui, &mut shown.borrow_mut()));
    fixture.room(Vec2::new(1600.0, 1200.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);

    // Act
    let dialog = fixture
        .by_role(Role::DIALOG)
        .first()
        .map_or_else(|| panic!("the settings dialog shows"), |target| target.rect);

    // Assert: the filled form does not stretch the dialog to the 80 % cap.
    let tier = dialogs::tier(
        crate::ui::dialogs::spec::spec("settings_dlg").expect("the frozen settings dialog"),
    );
    assert!(
        (dialog.width() - tier).abs() <= 4.0,
        "the settings dialog renders its tier: {dialog:?}"
    );
}
