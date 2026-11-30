// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the audit viewer's action filter.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::Vec2;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::testing::Fixture;

use super::body;
use crate::ui::state::AppState;

/// Return a state whose stored action filter is *action*.
fn audit_state(action: &str) -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().audit.action = action.to_owned();
    state
}

/// Return a fixture showing the audit body over *state*.
fn audit_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(760.0, 520.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[test]
fn test_audit_body_clicking_an_action_stores_the_picked_choice() {
    // Arrange: the filter starts on every action.
    let state = audit_state("All actions");
    let mut fixture = audit_fixture(&state);
    let select = fixture
        .by_label("Action filter")
        .expect("the action filter select");

    // Act: open the select and pick one of the shown options.
    fixture.click(&select);
    fixture.idle(2);
    let option = fixture
        .by_label("Edit Crossing")
        .expect("the Edit Crossing option");
    fixture.click(&option);

    // Assert: the view writes the picked value back to the stored filter.
    assert_eq!(state.borrow().audit.action, "edit_crossing");
}

#[test]
fn test_audit_body_given_a_stored_action_filter_names_the_stored_choice() {
    // Arrange: the filter names one action.
    let state = audit_state("record_crossing");

    // Act
    let fixture = audit_fixture(&state);
    let shown = fixture
        .texts()
        .iter()
        .any(|run| run.text == "Record Crossing");

    // Assert: the select shows the stored action's own label.
    assert!(shown, "the select names the stored action");
}
