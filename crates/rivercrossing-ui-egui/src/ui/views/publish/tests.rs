// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the `WordPress` publish form's captions and its fixed help line.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::Vec2;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::testing::Fixture;

use super::{HELP, form_body};
use crate::ui::state::AppState;

/// Return a fixture showing the publish form over *state*.
fn publish_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        form_body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(520.0, 720.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[test]
fn test_publish_form_shows_the_help_line_under_its_selects() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = publish_fixture(&state);

    // Assert
    assert!(
        fixture.texts().iter().any(|run| run.text == HELP),
        "the mockup's help line sits under the kind and status selects"
    );
}

#[test]
fn test_publish_form_shows_the_mockup_captions() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = publish_fixture(&state);

    // Assert
    assert!(
        fixture.texts().iter().any(|run| run.text == "URL"),
        "the mockup's URL caption names the site field"
    );
    assert!(
        fixture.texts().iter().any(|run| run.text == "Title"),
        "the mockup's Title caption names the page-title field"
    );
    assert!(
        fixture.texts().iter().any(|run| run.text == "Parent page"),
        "the mockup's Parent page caption names the parent field"
    );
}

#[test]
fn test_publish_form_drops_the_long_captions() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = publish_fixture(&state);

    // Assert
    assert!(
        fixture.texts().iter().all(|run| run.text != "Site URL"),
        "the mockup drops the Site URL caption"
    );
    assert!(
        fixture.texts().iter().all(|run| run.text != "Page title"),
        "the mockup drops the Page title caption"
    );
    assert!(
        fixture
            .texts()
            .iter()
            .all(|run| run.text != "Parent page id"),
        "the mockup drops the Parent page id caption"
    );
}

#[test]
fn test_publish_form_draws_no_section_heading() {
    // Arrange
    let state = Rc::new(RefCell::new(AppState::blank()));

    // Act
    let fixture = publish_fixture(&state);
    let headings: Vec<&str> = fixture
        .by_role(Role::HEADING)
        .into_iter()
        .filter_map(|target| fixture.tree().name_of(target.node))
        .collect();

    // Assert: the mockup's "Site" and "Page" are quiet captions, not ruled section headings.
    assert!(
        headings.is_empty(),
        "the publish form draws no section heading: {headings:?}"
    );
    let shown: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();
    assert!(
        shown.contains(&"Site"),
        "the Site caption still paints: {shown:?}"
    );
    assert!(
        shown.contains(&"Page"),
        "the Page caption still paints: {shown:?}"
    );
}
