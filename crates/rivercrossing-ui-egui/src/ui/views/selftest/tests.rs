// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the self-test report's bounded, scrolling panel.

use std::cell::RefCell;
use std::rc::Rc;

use craft::egui::{Color32, Rect, Shape, Vec2};
use craft::theme::Srgba;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::runtime::env::Env;
use craft::ui::testing::Fixture;

use super::{REPORT_HEIGHT, body};
use crate::ui::state::AppState;

/// The app window's width and height, in points, for the dialog figure test.
const DIALOG_ROOM_X: f32 = 1100.0;
const DIALOG_ROOM_Y: f32 = 780.0;

/// The self-test dialog's mockup width tier, in points (`design/mockups/index.html`, `#s-selftest`).
const SELFTEST_TIER: f32 = 760.0;

/// Return a state holding *lines* self-test lines.
fn report_state(lines: usize) -> Rc<RefCell<AppState>> {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().selftest_lines = (0..lines)
        .map(|line| format!("check {line:02} ................ PASS"))
        .collect();
    state
}

/// Return a fixture showing the self-test body over *state*.
fn report_fixture(state: &Rc<RefCell<AppState>>) -> Fixture {
    let shown = Rc::clone(state);
    let mut fixture = Fixture::new(move |ui| {
        body(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(640.0, 760.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

/// Return the report panel's painted rect: the widest rect on the panel's surface colour.
fn panel_rect(fixture: &mut Fixture) -> Rect {
    panel_fills(fixture)
        .into_iter()
        .max_by(|left, right| left.width().total_cmp(&right.width()))
        .expect("the report panel paints its surface")
}

/// Return the report panel's rect inside *dialog*: the dialog surface shares the panel's colour, so
/// the panel is the tallest fill that sits strictly inside the dialog.
fn panel_rect_in(fixture: &mut Fixture, dialog: Rect) -> Rect {
    panel_fills(fixture)
        .into_iter()
        .filter(|rect| dialog.contains_rect(*rect) && rect.width() < dialog.width())
        .max_by(|left, right| left.height().total_cmp(&right.height()))
        .expect("the report panel paints inside the dialog")
}

/// Return every painted rect filled with the panel surface colour.
fn panel_fills(fixture: &mut Fixture) -> Vec<Rect> {
    let fill = Color32::from(Srgba::from(
        Env::of_root(fixture.ctx()).tokens.color.surface.panel,
    ));
    fixture
        .frame_shapes()
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == fill => Some(rect.rect),
            _ => None,
        })
        .collect()
}

/// Return the dialog's node rect.
fn dialog_rect(fixture: &Fixture) -> Rect {
    fixture
        .by_role(Role::DIALOG)
        .first()
        .map(|target| target.rect)
        .expect("the dialog shows")
}

#[test]
fn test_selftest_body_given_a_long_report_caps_the_panel_height() {
    // Arrange
    let state = report_state(60);

    // Act
    let mut fixture = report_fixture(&state);
    let panel = panel_rect(&mut fixture);

    // Assert: the design caps the report at 280 points (`#s-selftest` `max-height:280px`).
    assert!(
        panel.height() <= REPORT_HEIGHT + 1.0,
        "the panel caps at {REPORT_HEIGHT}: {panel:?}"
    );
    assert!(
        panel.height() >= REPORT_HEIGHT - 1.0,
        "a long report fills the cap: {panel:?}"
    );
}

#[test]
fn test_selftest_body_given_a_short_report_hugs_its_lines() {
    // Arrange
    let state = report_state(6);

    // Act
    let mut fixture = report_fixture(&state);
    let panel = panel_rect(&mut fixture);

    // Assert: 280 is a cap, not a fixed allocation.
    assert!(
        panel.height() < REPORT_HEIGHT,
        "a short report keeps its own height: {panel:?}"
    );
}

#[test]
fn test_selftest_body_given_a_long_report_scrolls_past_the_panel() {
    // Arrange
    let state = report_state(60);
    let mut fixture = report_fixture(&state);
    let panel = panel_rect(&mut fixture);

    // Act
    let beyond = fixture
        .texts()
        .iter()
        .any(|run| run.text.starts_with("check ") && run.rect.max.y > panel.max.y + 1.0);

    // Assert: the panel is shorter than its report, so the rest scrolls into view.
    assert!(beyond, "the report runs past the panel");
}

#[test]
fn test_selftest_given_the_dialog_keeps_the_panel_inside_its_body() {
    // Arrange: the whole dialog frame, pinned to the self-test tier's body width.
    let state = report_state(60);
    state
        .borrow_mut()
        .dialogs
        .open("selftest_dlg", None)
        .expect("the self-test dialog opens");
    let spec = crate::ui::dialogs::spec::spec("selftest_dlg").expect("the frozen self-test dialog");
    let expected = Rc::new(RefCell::new(0.0_f32));
    let sink = Rc::clone(&expected);
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| {
        *sink.borrow_mut() = crate::ui::views::dialogs::body_min_width(ui, spec);
        crate::ui::views::dialogs::show(ui, &mut shown.borrow_mut());
    });
    fixture.room(Vec2::new(DIALOG_ROOM_X, DIALOG_ROOM_Y));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);

    // Act
    let dialog = dialog_rect(&fixture);
    let panel = panel_rect_in(&mut fixture, dialog);
    let expected = *expected.borrow();

    // Assert: the dialog stays at its tier, and the tallest inner surface is the report panel, which
    // fills the padded body rather than the whole dialog.
    assert!(
        (dialog.width() - SELFTEST_TIER).abs() <= 4.0,
        "the dialog renders its tier: {dialog:?}"
    );
    assert!(
        dialog.contains_rect(panel),
        "the panel sits inside the dialog: {panel:?} {dialog:?}"
    );
    assert!(
        (panel.width() - expected).abs() <= 4.0,
        "the panel fills the {expected}-point body: {panel:?}"
    );
}
