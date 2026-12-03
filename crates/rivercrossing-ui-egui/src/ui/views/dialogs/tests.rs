// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the dialog host's button roles and close mapping.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use craft::behavior::SelectionChange;
use craft::egui::{Color32, Key, Modifiers, Rect, Shape, Vec2};
use craft::theme::{Srgba, Variant};
use craft::ui::contract::CollectionEvent;
use craft::ui::fonts::{I18nScripts, UiFonts};
use craft::ui::runtime::access::Role;
use craft::ui::runtime::env::Env;
use craft::ui::runtime::overlay::CloseReason;
use craft::ui::sections::DialogRole;
use craft::ui::testing::Fixture;
use craft::ui::testing::focus::AccessActionKind;
use rstest::rstest;

use super::{
    Activation, DEFAULT, NARROW, SmallState, WIDE, activation, button_enabled, button_label,
    button_role, decimal_value, dialog_title, field_caption, message_body, message_spans,
    radio_group, select_value, show, small_button, small_look, split, tab_pick, tier, triple,
};
use crate::ui::dialogs::spec::{Button, DialogSpec, spec};
use crate::ui::presenters::riders::CsvPreviewModel;
use crate::ui::state::AppState;

/// The tolerance for a dialog width or rendered height, in points.
const POINT_EPSILON: f32 = f32::EPSILON;

/// Return the frozen contract of *id*; the test fixtures name frozen dialogs only.
fn dialog(id: &str) -> &'static DialogSpec {
    spec(id).expect("the fixture names a frozen dialog")
}

// ------------------------------------------------------------------- tab pick

#[test]
fn test_tab_pick_given_a_selection_change_picks_its_last_key() {
    // Arrange: a multi-key selection, whose last key is the lead.
    let events = vec![CollectionEvent::<u8, ()>::Selection(SelectionChange::Set(
        vec![0, 1],
    ))];

    // Act
    let picked = tab_pick(&events, None);

    // Assert
    assert_eq!(picked, Some(1));
}

#[test]
fn test_tab_pick_given_an_activation_picks_its_key() {
    // Arrange: Enter or a double click on the first tab.
    let events = vec![CollectionEvent::<u8, ()>::Activate(0)];

    // Act
    let picked = tab_pick(&events, None);

    // Assert
    assert_eq!(picked, Some(0));
}

#[test]
fn test_tab_pick_given_an_empty_selection_takes_the_overflow_pick() {
    // Arrange: a selection change clearing the strip, and the overflow menu's pick beside it.
    let events = vec![CollectionEvent::<u8, ()>::Selection(SelectionChange::Set(
        Vec::new(),
    ))];

    // Act
    let picked = tab_pick(&events, Some(1));

    // Assert
    assert_eq!(picked, Some(1));
}

#[test]
fn test_tab_pick_given_another_event_takes_the_overflow_pick() {
    // Arrange: an event the strip reports that names no tab, and the overflow menu's pick.
    let events = vec![CollectionEvent::<u8, ()>::EmptyActivated];

    // Act
    let picked = tab_pick(&events, Some(1));

    // Assert
    assert_eq!(picked, Some(1));
}

#[test]
fn test_tab_pick_given_no_event_and_no_overflow_pick_returns_none() {
    // Arrange: a pass with no tab input.
    let events: Vec<CollectionEvent<u8, ()>> = Vec::new();

    // Act
    let picked = tab_pick(&events, None);

    // Assert
    assert_eq!(picked, None);
}

#[test]
fn test_button_role_given_the_enter_default_returns_accept() {
    // Arrange
    let dialog = dialog("ride_setup_dlg");

    // Act
    let role = button_role(dialog, Button::Ok);

    // Assert
    assert_eq!(role, DialogRole::Accept);
}

#[test]
fn test_button_role_given_the_cancel_button_returns_cancel() {
    // Arrange
    let dialog = dialog("ride_setup_dlg");

    // Act
    let role = button_role(dialog, Button::Cancel);

    // Assert
    assert_eq!(role, DialogRole::Cancel);
}

#[test]
fn test_button_role_given_the_delete_button_returns_destructive() {
    // Arrange
    let dialog = dialog("delete_ride_dlg");

    // Act
    let role = button_role(dialog, Button::Delete);

    // Assert
    assert_eq!(role, DialogRole::Destructive);
}

#[test]
fn test_button_role_given_a_destructive_dialogs_cancel_returns_accept() {
    // Arrange: Delete Ride defaults to Cancel, so Enter must accept the safe button.
    let dialog = dialog("delete_ride_dlg");

    // Act
    let role = button_role(dialog, Button::Cancel);

    // Assert
    assert_eq!(role, DialogRole::Accept);
}

#[test]
fn test_button_role_given_a_library_close_returns_cancel() {
    // Arrange: the ride library accepts on Open, so Close leaves without an outcome.
    let dialog = dialog("ride_library_dlg");

    // Act
    let role = button_role(dialog, Button::Close);

    // Assert
    assert_eq!(role, DialogRole::Cancel);
}

#[test]
fn test_button_role_given_the_quit_that_keeps_the_ride_returns_destructive() {
    // Arrange: Quit — keep ride running is neither the default nor the cancel.
    let dialog = dialog("exit_running_dlg");

    // Act
    let role = button_role(dialog, Button::Ok);

    // Assert
    assert_eq!(role, DialogRole::Destructive);
}

#[test]
fn test_button_role_given_the_exit_cancel_returns_accept() {
    // Arrange: Cancel is the safe default of Exit Running.
    let dialog = dialog("exit_running_dlg");

    // Act
    let role = button_role(dialog, Button::Cancel);

    // Assert
    assert_eq!(role, DialogRole::Accept);
}

#[test]
fn test_button_role_given_a_secondary_custom_button_returns_other() {
    // Arrange
    let dialog = dialog("resume_dlg");

    // Act
    let role = button_role(dialog, Button::Custom("library_btn"));

    // Assert
    assert_eq!(role, DialogRole::Other);
}

#[test]
fn test_button_role_given_the_resume_default_returns_accept() {
    // Arrange
    let dialog = dialog("resume_dlg");

    // Act
    let role = button_role(dialog, Button::Custom("continue_btn"));

    // Assert
    assert_eq!(role, DialogRole::Accept);
}

#[test]
fn test_button_role_given_the_simulator_go_button_returns_accept() {
    // Arrange
    let dialog = dialog("simulation_dlg");

    // Act
    let role = button_role(dialog, Button::Custom("go_btn"));

    // Assert
    assert_eq!(role, DialogRole::Accept);
}

#[test]
fn test_button_role_given_the_crossing_delete_returns_destructive() {
    // Arrange
    let dialog = dialog("crossing_detail_dlg");

    // Act
    let role = button_role(dialog, Button::Custom("delete_btn"));

    // Assert
    assert_eq!(role, DialogRole::Destructive);
}

#[test]
fn test_button_role_given_a_single_cancel_running_dialog_returns_accept() {
    // Arrange: the running dialogs' only button is both default and cancel.
    let dialog = dialog("sim_running_dlg");

    // Act
    let role = button_role(dialog, Button::Custom("cancel_btn"));

    // Assert
    assert_eq!(role, DialogRole::Accept);
}

#[test]
fn test_button_role_given_the_crossing_void_card_returns_destructive() {
    // Arrange
    let dialog = dialog("crossing_detail_dlg");

    // Act
    let role = button_role(dialog, Button::Custom("void_card_btn"));

    // Assert
    assert_eq!(role, DialogRole::Destructive);
}

#[test]
fn test_dialog_title_given_a_new_setup_returns_ride_setup() {
    // Arrange
    let state = AppState::blank();

    // Act
    let title = dialog_title(&state, dialog("ride_setup_dlg"));

    // Assert
    assert_eq!(title, "Ride Setup");
}

#[test]
fn test_dialog_title_given_an_edit_setup_returns_edit_ride() {
    // Arrange
    let mut state = AppState::blank();
    state.setup_edit = Some(7);

    // Act
    let title = dialog_title(&state, dialog("ride_setup_dlg"));

    // Assert
    assert_eq!(title, "Edit Ride");
}

#[test]
fn test_tier_given_a_narrow_dialog_returns_440() {
    // Arrange: the mockup draws About at the narrow tier (`design/mockups/chrome.css`,
    // `.dialog.narrow`).
    let id = "about_dlg";

    // Act
    let width = tier(dialog(id));

    // Assert
    assert!((width - 440.0).abs() < POINT_EPSILON);
}

#[test]
fn test_tier_given_a_default_dialog_returns_760() {
    // Arrange
    let id = "settings_dlg";

    // Act
    let width = tier(dialog(id));

    // Assert
    assert!((width - 760.0).abs() < POINT_EPSILON);
}

#[test]
fn test_tier_given_a_wide_dialog_returns_980() {
    // Arrange
    let id = "rider_editor_dlg";

    // Act
    let width = tier(dialog(id));

    // Assert
    assert!((width - 980.0).abs() < POINT_EPSILON);
}

#[test]
fn test_tier_given_a_spec_outside_the_lists_returns_the_default_tier() {
    // Arrange: a spec that names no tier.
    let spec = DialogSpec {
        id: "not_a_dialog",
        title: "Not A Dialog",
        default: Button::Ok,
        cancel: Button::Cancel,
        destructive: false,
        first_field: None,
        buttons: &[],
    };

    // Act
    let width = tier(&spec);

    // Assert
    assert!((width - 760.0).abs() < POINT_EPSILON);
}

/// Return the ids of the dialogs that name a number of tiers other than exactly one.
///
/// A new dialog that names none silently takes the default; one that names two is ambiguous.
fn dialogs_off_a_tier() -> Vec<&'static str> {
    crate::ui::dialogs::spec::DIALOGS
        .iter()
        .filter(|dialog| {
            [
                NARROW.contains(&dialog.id),
                DEFAULT.contains(&dialog.id),
                WIDE.contains(&dialog.id),
            ]
            .iter()
            .filter(|named| **named)
            .count()
                != 1
        })
        .map(|dialog| dialog.id)
        .collect()
}

#[test]
fn test_tier_covers_every_dialog_exactly_once() {
    // Act
    let off = dialogs_off_a_tier();

    // Assert: every dialog in the registry names exactly one tier.
    assert_eq!(off.len(), 0, "dialogs with no tier or two: {off:?}");
}

#[test]
fn test_activation_given_no_close_returns_none() {
    // Arrange
    let dialog = dialog("ride_setup_dlg");

    // Act
    let found = activation(None, None, dialog);

    // Assert
    assert_eq!(found, None);
}

#[test]
fn test_activation_given_escape_returns_escape() {
    // Arrange
    let dialog = dialog("ride_setup_dlg");

    // Act
    let found = activation(Some(CloseReason::Escape), None, dialog);

    // Assert
    assert_eq!(found, Some(Activation::Escape));
}

#[test]
fn test_activation_given_a_close_action_returns_escape() {
    // Arrange
    let dialog = dialog("ride_setup_dlg");

    // Act
    let found = activation(Some(CloseReason::Requested), None, dialog);

    // Assert
    assert_eq!(found, Some(Activation::Escape));
}

#[test]
fn test_activation_given_an_unexpected_close_returns_escape() {
    // Arrange
    let dialog = dialog("ride_setup_dlg");

    // Act
    let found = activation(Some(CloseReason::Timeout), None, dialog);

    // Assert
    assert_eq!(found, Some(Activation::Escape));
}

#[test]
fn test_activation_given_enter_returns_the_default_button() {
    // Arrange
    let dialog = dialog("ride_setup_dlg");

    // Act
    let found = activation(Some(CloseReason::Enter), None, dialog);

    // Assert
    assert_eq!(found, Some(Activation::Button(Button::Ok)));
}

#[test]
fn test_activation_given_enter_on_a_destructive_dialog_returns_cancel() {
    // Arrange: Enter never runs Delete Ride's destructive action.
    let dialog = dialog("delete_ride_dlg");

    // Act
    let found = activation(Some(CloseReason::Enter), None, dialog);

    // Assert
    assert_eq!(found, Some(Activation::Button(Button::Cancel)));
}

#[test]
fn test_activation_given_a_picked_index_returns_that_button() {
    // Arrange: Delete Ride lists Delete first and Cancel second.
    let dialog = dialog("delete_ride_dlg");

    // Act
    let found = activation(Some(CloseReason::Activated), Some(0), dialog);

    // Assert
    assert_eq!(found, Some(Activation::Button(Button::Delete)));
}

#[test]
fn test_activation_given_a_pick_without_a_close_returns_that_button() {
    // Arrange: a button that stays open still reports its pick.
    let dialog = dialog("ride_setup_dlg");

    // Act
    let found = activation(None, Some(1), dialog);

    // Assert
    assert_eq!(found, Some(Activation::Button(Button::Cancel)));
}

#[test]
fn test_activation_given_an_out_of_range_pick_returns_none() {
    // Arrange
    let dialog = dialog("about_dlg");

    // Act
    let found = activation(Some(CloseReason::Activated), Some(9), dialog);

    // Assert
    assert_eq!(found, None);
}

// ------------------------------------------------------------------ labels

#[test]
fn test_button_label_given_the_settings_ok_returns_ok() {
    // Arrange
    let state = AppState::blank();

    // Act
    let label = button_label(&state, "settings_dlg", Button::Ok);

    // Assert
    assert_eq!(label, "OK");
}

#[test]
fn test_button_label_given_the_ride_setup_ok_returns_save() {
    // Arrange
    let state = AppState::blank();

    // Act
    let label = button_label(&state, "ride_setup_dlg", Button::Ok);

    // Assert
    assert_eq!(label, "Save");
}

#[test]
fn test_button_label_given_the_add_rider_ok_returns_save() {
    // Arrange
    let state = AppState::blank();

    // Act
    let label = button_label(&state, "add_rider_dlg", Button::Ok);

    // Assert
    assert_eq!(label, "Save");
}

// ------------------------------------------------ the feature-unavailable dialog

/// Return a fixture showing the feature-unavailable dialog with *message*, over its state.
fn unavailable_fixture(message: &'static str) -> (Rc<RefCell<AppState>>, Fixture) {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state.borrow_mut().open_unavailable(message);
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| show(ui, &mut shown.borrow_mut()));
    fixture.room(Vec2::new(900.0, 700.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    (state, fixture)
}

#[test]
fn test_button_label_given_the_unavailable_close_returns_ok() {
    // Arrange
    let state = AppState::blank();

    // Act
    let label = button_label(&state, "feature_unavailable_dlg", Button::Close);

    // Assert
    assert_eq!(label, "OK");
}

#[test]
fn test_feature_unavailable_given_a_reason_paints_it() {
    // Arrange
    let (_, fixture) = unavailable_fixture("Open a ride first");

    // Act
    let texts: Vec<&str> = fixture
        .texts()
        .iter()
        .map(|run| run.text.as_str())
        .collect();

    // Assert
    assert!(
        texts.contains(&"Open a ride first"),
        "the dialog names the reason: {texts:?}"
    );
}

#[test]
fn test_feature_unavailable_given_ok_closes_the_dialog() {
    // Arrange
    let (state, mut fixture) = unavailable_fixture("Open a ride first");
    let ok = fixture.by_label("OK").expect("the OK button");

    // Act
    fixture.click(&ok);

    // Assert
    assert_eq!(state.borrow().dialogs.top().map(|dialog| dialog.id), None);
}

#[test]
fn test_feature_unavailable_given_escape_closes_the_dialog() {
    // Arrange
    let (state, mut fixture) = unavailable_fixture("Open a ride first");

    // Act
    fixture.key(Key::Escape, Modifiers::NONE);

    // Assert
    assert_eq!(state.borrow().dialogs.top().map(|dialog| dialog.id), None);
}

#[test]
fn test_tier_given_the_shortcuts_dialog_returns_760() {
    // Arrange: the mockups draw Shortcuts, Settings and Publish at the default tier, though the
    // old two-role map called all three wide.
    let id = "shortcuts_dlg";

    // Act
    let width = tier(dialog(id));

    // Assert
    assert!((width - 760.0).abs() < POINT_EPSILON);
}

#[test]
fn test_tier_given_the_publish_dialog_returns_760() {
    // Arrange
    let id = "publish_wordpress_dlg";

    // Act
    let width = tier(dialog(id));

    // Assert
    assert!((width - 760.0).abs() < POINT_EPSILON);
}

// ------------------------------------------------------------------ controls

/// Return a fixture showing one two-member radio group in a wide room.
fn radio_fixture() -> Fixture {
    let mut fixture = Fixture::new(|ui| {
        let _ = radio_group(
            ui,
            "Entry mode",
            0,
            &[
                (0, "solo_radio", "Solo"),
                (1, "mixed_radio", "Mixed (teams)"),
            ],
        );
    });
    fixture.room(Vec2::new(600.0, 300.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    fixture
}

#[test]
fn test_radio_group_places_its_members_in_one_row() {
    // Arrange
    let fixture = radio_fixture();

    // Act
    let radios = fixture.by_role(Role::RADIO_BUTTON);

    // Assert: both members share one vertical band.
    assert_eq!(radios.len(), 2);
    let solo = radios
        .first()
        .map(|target| target.rect)
        .expect("the Solo radio");
    let mixed = radios
        .get(1)
        .map(|target| target.rect)
        .expect("the Mixed radio");
    let shared = solo.min.y < mixed.max.y && mixed.min.y < solo.max.y;
    assert!(shared, "the two radios share one row: {solo:?} {mixed:?}");
}

#[test]
fn test_radio_group_puts_the_caption_above_the_members() {
    // Arrange
    let fixture = radio_fixture();

    // Act
    let caption = fixture
        .by_role(Role::LABEL)
        .into_iter()
        .find(|target| fixture.tree().name_of(target.node) == Some("Entry mode"))
        .expect("the group caption shows");
    let solo = fixture
        .by_role(Role::RADIO_BUTTON)
        .first()
        .map(|target| target.rect)
        .expect("the Solo radio");

    // Assert: the caption's band ends before the members' begins.
    assert!(
        caption.rect.max.y <= solo.min.y,
        "the caption stands above the radios: {:?} {solo:?}",
        caption.rect
    );
}

/// Return a fixture showing three captioned columns in one grid row.
fn triple_fixture() -> Fixture {
    let mut fixture = Fixture::new(|ui| {
        triple(ui, |first, second, third| {
            field_caption(first, "One");
            field_caption(second, "Two");
            field_caption(third, "Three");
        });
    });
    fixture.room(Vec2::new(900.0, 200.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    fixture
}

#[test]
fn test_triple_puts_its_three_fields_on_one_row() {
    // Arrange
    let fixture = triple_fixture();
    let rect = |label: &str| {
        fixture
            .by_role(Role::LABEL)
            .into_iter()
            .find(|target| fixture.tree().name_of(target.node) == Some(label))
            .map(|target| target.rect)
            .expect("the column caption shows")
    };

    // Act
    let one = rect("One");
    let two = rect("Two");
    let three = rect("Three");

    // Assert: one shared band, left to right.
    assert!(
        one.min.y < two.max.y && two.min.y < one.max.y,
        "{one:?} {two:?}"
    );
    assert!(
        two.min.y < three.max.y && three.min.y < two.max.y,
        "{two:?} {three:?}"
    );
    assert!(one.max.x <= two.min.x, "{one:?} {two:?}");
    assert!(two.max.x <= three.min.x, "{two:?} {three:?}");
}

/// The two density choices the select fixture offers.
const DENSITY_CHOICES: [(&str, &str); 2] = [("Compact", "compact"), ("Comfortable", "comfortable")];

/// Return a fixture showing one select after its caption in a wide room.
fn select_fixture() -> Fixture {
    let mut fixture = Fixture::new(|ui| {
        ui.horizontal(|ui| {
            field_caption(ui, "Density");
            let _ = select_value(
                ui,
                "density_choice",
                "Density",
                "comfortable",
                &DENSITY_CHOICES,
            );
        });
    });
    fixture.room(Vec2::new(600.0, 300.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    fixture
}

#[test]
fn test_decimal_value_given_a_width_stays_inside_its_cell() {
    // Arrange: a wide room, so a field that ignores its width would grow past the cell.
    let mut fixture = Fixture::new(|ui| {
        let mut value = 12.0;
        decimal_value(
            ui,
            "avg_speed",
            "Average speed",
            &mut value,
            220.0,
            0.0..=200.0,
        );
    });
    fixture.room(Vec2::new(600.0, 300.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);

    // Act
    let field = fixture
        .by_role(Role::SPIN_BUTTON)
        .first()
        .map(|target| target.rect)
        .expect("the number field shows");

    // Assert: the fill-width leaf takes the fixed cell, not its own text width.
    assert!(
        (field.width() - 220.0).abs() <= 4.0,
        "the number field fills its 220-point cell: {field:?}"
    );
}

#[test]
fn test_select_value_stays_inside_its_row() {
    // Arrange
    let fixture = select_fixture();

    // Act
    let select = fixture
        .by_role(Role::COMBO_BOX)
        .first()
        .map(|target| target.rect)
        .expect("the select shows");

    // Assert: a content-sized select stops at its text and never overruns the row.
    assert!(
        select.width() <= 600.0,
        "the select stays inside its row: {select:?}"
    );
}

#[test]
fn test_message_spans_given_a_ride_name_make_it_strong() {
    // Arrange
    let message = "\"GORBA EPIC 2026\" is still running.";

    // Act
    let spans = message_spans(message, Some("GORBA EPIC 2026"));

    // Assert: only the ride name is the strong value.
    let strong: Vec<&str> = spans
        .iter()
        .filter(|span| span.strong)
        .map(|span| span.text.as_ref())
        .collect();
    assert_eq!(strong, ["GORBA EPIC 2026"]);
}

#[test]
fn test_message_spans_given_no_ride_name_returns_one_plain_span() {
    // Arrange
    let message = "Are you sure you want to quit?";

    // Act
    let spans = message_spans(message, None);

    // Assert
    assert_eq!(spans.len(), 1);
    assert!(!spans.first().is_some_and(|span| span.strong));
}

#[test]
fn test_message_body_given_a_ride_name_paints_it() {
    // Arrange
    let mut fixture = Fixture::new(|ui| {
        message_body(
            ui,
            Some("\"GORBA EPIC 2026\" is still running."),
            Some("GORBA EPIC 2026"),
        );
    });
    fixture.room(Vec2::new(480.0, 200.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());

    // Act
    fixture.idle(3);
    let shapes = fixture.frame_shapes();
    let galley = shapes
        .iter()
        .find_map(|shape| match shape {
            craft::egui::Shape::Text(text) => Some(&text.galley),
            _ => None,
        })
        .expect("the message paints");
    let mut faces = galley
        .job
        .sections
        .iter()
        .map(|section| &section.format.font_id);
    let body = faces.next();
    let strong = faces.any(|face| body.is_some_and(|body| face != body));

    // Assert: the ride name is painted in a face of its own, not the body's.
    assert!(
        galley.job.text.contains("GORBA EPIC 2026"),
        "{}",
        galley.job.text
    );
    assert!(strong, "the ride name reads as the emphasised value");
}

#[test]
fn test_message_spans_given_a_missing_ride_name_keeps_the_message_whole() {
    // Act
    let spans = message_spans("The ride is still open.", Some("GORBA EPIC 2026"));

    // Assert
    assert_eq!(spans.len(), 1);
    assert_eq!(
        spans.first().map(|span| span.text.as_ref()),
        Some("The ride is still open.")
    );
}

#[test]
fn test_message_spans_given_the_name_first_emits_no_empty_prefix() {
    // Act
    let spans = message_spans("GORBA EPIC 2026 is still running.", Some("GORBA EPIC 2026"));

    // Assert: the name's strong span, then the rest.
    assert_eq!(spans.len(), 2);
    assert!(spans.first().is_some_and(|span| span.strong));
}

#[test]
fn test_message_spans_given_the_name_last_emits_no_empty_suffix() {
    // Act
    let spans = message_spans("Your ride is GORBA EPIC 2026", Some("GORBA EPIC 2026"));

    // Assert
    assert_eq!(spans.len(), 2);
    assert_eq!(
        spans.first().map(|span| span.text.as_ref()),
        Some("Your ride is ")
    );
}

// ------------------------------------------------------------- the small button

/// The small button's height in the mockup (`design/mockups/chrome.css`, `.btn.small`:
/// `height: 22px`). It is restated here on purpose: the view's own constant is what this test
/// checks, so comparing the rendered height to that constant would pass on any value.
const MOCKUP_SMALL_BUTTON_HEIGHT: f32 = 22.0;

/// Return a fixture showing one small button and the flag that latches its click.
fn small_fixture(variant: Variant, enabled: bool) -> (Fixture, Rc<Cell<bool>>) {
    let clicked = Rc::new(Cell::new(false));
    let seen = Rc::clone(&clicked);
    let mut fixture = Fixture::new(move |ui| {
        let hit = small_button(ui, "Browse…", variant, enabled);
        seen.set(seen.get() || hit);
    });
    fixture.room(Vec2::new(320.0, 120.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);
    (fixture, clicked)
}

/// Return the fills of every rect the latest frame painted.
fn rect_fills(fixture: &mut Fixture) -> Vec<Color32> {
    fixture
        .frame_shapes()
        .into_iter()
        .filter_map(|shape| match shape {
            Shape::Rect(rect) => Some(rect.fill),
            _ => None,
        })
        .collect()
}

/// Return the token colour a small button's look paints, as egui holds it.
fn ink(color: craft::theme::Rgba) -> Color32 {
    Color32::from(Srgba::from(color))
}

#[test]
fn test_small_button_given_a_secondary_button_is_22_points_high() {
    // Arrange
    let (mut fixture, clicked) = small_fixture(Variant::SECONDARY, true);
    let target = fixture.by_label("Browse…").expect("the small button shows");

    // Act
    fixture.click(&target);

    // Assert: the rendered height matches the mockup's own 22, not whatever the view constant says,
    // and the click reaches the caller.
    assert!((target.rect.height() - MOCKUP_SMALL_BUTTON_HEIGHT).abs() < POINT_EPSILON);
    assert!(clicked.get(), "the enabled button reports its click");
}

#[test]
fn test_small_button_given_a_disabled_button_ignores_the_click() {
    // Arrange
    let (mut fixture, clicked) = small_fixture(Variant::SECONDARY, false);
    let target = fixture
        .by_label("Browse…")
        .expect("the disabled button still shows");

    // Act
    fixture.click(&target);

    // Assert
    assert!(!clicked.get(), "a disabled button reports no click");
}

#[test]
fn test_small_button_given_the_primary_variant_paints_the_accent_fill() {
    // Arrange
    let (mut fixture, _clicked) = small_fixture(Variant::PRIMARY, true);
    let accent = ink(Env::of_root(fixture.ctx()).tokens.color.accent.strong);

    // Act
    let fills = rect_fills(&mut fixture);

    // Assert: the primary face takes the accent fill, as `.btn.primary` does.
    assert!(
        fills.contains(&accent),
        "the primary fill shows: {fills:?} {accent:?}"
    );
}

#[test]
fn test_small_button_given_the_danger_variant_paints_the_bad_fill() {
    // Arrange
    let (mut fixture, _clicked) = small_fixture(Variant::DANGER, true);
    let bad = ink(Env::of_root(fixture.ctx()).tokens.color.status.bad.solid);

    // Act
    let fills = rect_fills(&mut fixture);

    // Assert: the danger face takes the bad token, not the accent.
    assert!(fills.contains(&bad), "the danger fill shows: {fills:?}");
}

#[test]
fn test_small_button_given_the_browse_label_keeps_the_button_role() {
    // Arrange
    let (fixture, _clicked) = small_fixture(Variant::SECONDARY, true);
    let target = fixture.by_label("Browse…").expect("the small button shows");

    // Act
    let name = fixture.tree().name_of(target.node);
    let role = fixture.tree().role_of(target.node);

    // Assert: the frozen `{role:"Button", label:"Browse…"}` selector still resolves.
    assert_eq!(name, Some("Browse…"));
    assert_eq!(role, Some(Role::BUTTON));
}

#[test]
fn test_small_button_given_focus_draws_the_ring() {
    // Arrange
    let (mut fixture, _clicked) = small_fixture(Variant::SECONDARY, true);
    let target = fixture.by_label("Browse…").expect("the small button shows");
    let focus = ink(Env::of_root(fixture.ctx()).tokens.color.line.focus);

    // Act
    fixture.access(AccessActionKind::Focus, &target);
    let shapes = fixture.frame_shapes();

    // Assert
    let ringed = shapes.iter().any(|shape| {
        matches!(shape, Shape::Rect(rect) if rect.stroke.color == focus && rect.stroke.width > 0.0)
    });
    assert!(ringed, "the focused button shows its ring");
}

#[test]
fn test_small_look_given_a_resting_secondary_button_returns_the_panel_fill() {
    // Arrange
    let (fixture, _clicked) = small_fixture(Variant::SECONDARY, true);
    let env = Env::of_root(fixture.ctx());

    // Act
    let look = small_look(
        &env.tokens,
        Variant::SECONDARY,
        SmallState {
            enabled: true,
            hovered: false,
            pressed: false,
        },
    );

    // Assert
    assert_eq!(look.fill, env.tokens.color.surface.panel);
    assert_eq!(look.edge, env.tokens.color.line.control_edge);
    assert_eq!(look.ink, env.tokens.color.text.normal);
}

#[test]
fn test_small_look_given_a_hovered_secondary_button_returns_the_hover_fill() {
    // Arrange
    let (fixture, _clicked) = small_fixture(Variant::SECONDARY, true);
    let env = Env::of_root(fixture.ctx());

    // Act
    let look = small_look(
        &env.tokens,
        Variant::SECONDARY,
        SmallState {
            enabled: true,
            hovered: true,
            pressed: false,
        },
    );

    // Assert
    assert_eq!(look.fill, env.tokens.color.state.hover);
}

#[test]
fn test_small_look_given_a_pressed_secondary_button_returns_the_pressed_fill() {
    // Arrange
    let (fixture, _clicked) = small_fixture(Variant::SECONDARY, true);
    let env = Env::of_root(fixture.ctx());

    // Act
    let look = small_look(
        &env.tokens,
        Variant::SECONDARY,
        SmallState {
            enabled: true,
            hovered: true,
            pressed: true,
        },
    );

    // Assert
    assert_eq!(look.fill, env.tokens.color.state.pressed);
}

#[test]
fn test_small_look_given_a_disabled_button_returns_the_disabled_ink() {
    // Arrange
    let (fixture, _clicked) = small_fixture(Variant::PRIMARY, false);
    let env = Env::of_root(fixture.ctx());

    // Act
    let look = small_look(
        &env.tokens,
        Variant::PRIMARY,
        SmallState {
            enabled: false,
            hovered: true,
            pressed: true,
        },
    );

    // Assert
    assert_eq!(look.fill, env.tokens.color.state.disabled_fill);
    assert_eq!(look.ink, env.tokens.color.text.disabled);
}

// --------------------------------------------------------------------- the split

/// The record pane's width in the split fixtures, in points.
const SPLIT_RECORD_WIDTH: f32 = 200.0;

/// Return the rect of the first painted run whose text is exactly *text*.
fn text_rect(fixture: &Fixture, text: &str) -> Rect {
    fixture
        .texts()
        .iter()
        .find(|run| run.text == text)
        .map(|run| run.rect)
        .expect("the run shows")
}

/// Return a fixture showing one split with *rows* list lines beside one record line, then a marker.
fn split_fixture(rows: usize, room: Vec2) -> Fixture {
    let mut fixture = Fixture::new(move |ui| {
        split(ui, SPLIT_RECORD_WIDTH, |list, record| {
            for at in 0..rows {
                list.label(format!("row {at}"));
            }
            record.label("record");
        });
        ui.push_id("after_split", |ui| {
            ui.label("after");
        });
    });
    fixture.room(room);
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

#[test]
fn test_split_puts_the_record_pane_right_of_the_list() {
    // Arrange
    let fixture = split_fixture(2, Vec2::new(600.0, 900.0));

    // Act
    let row = text_rect(&fixture, "row 0");
    let record = text_rect(&fixture, "record");

    // Assert
    assert!(
        record.min.x > row.max.x,
        "the record sits right of the list: {record:?} {row:?}"
    );
}

#[test]
fn test_split_given_fewer_rows_is_shorter() {
    // Arrange
    let few = split_fixture(1, Vec2::new(600.0, 900.0));
    let many = split_fixture(6, Vec2::new(600.0, 900.0));

    // Act
    let few_height = text_rect(&few, "after").min.y;
    let many_height = text_rect(&many, "after").min.y;

    // Assert: the row hugs its content instead of a fixed allocation.
    assert!(
        few_height < many_height,
        "fewer rows leave a shorter split: {few_height} {many_height}"
    );
}

#[test]
fn test_split_given_a_room_narrower_than_the_record_keeps_it_in_view() {
    // Arrange: 150 pt of room for a 200 pt record pane.
    let fixture = split_fixture(1, Vec2::new(150.0, 900.0));

    // Act
    let record = text_rect(&fixture, "record");

    // Assert: the pane takes the whole room rather than an inverted rect off the edge.
    assert!(
        record.min.x < 5.0,
        "the record starts at the left edge: {record:?}"
    );
    assert!(
        record.max.x <= 150.5,
        "the record stays in the room: {record:?}"
    );
}

// ------------------------------------------------------------ the mockup tiers

/// The room the tier fixtures render in, large enough for the widest dialog.
const TIER_ROOM: Vec2 = Vec2::new(1600.0, 1200.0);

/// Return a fixture that opens frozen dialog *id* over a blank state in *room*.
fn dialog_fixture(id: &'static str, room: Vec2) -> Fixture {
    let state = Rc::new(RefCell::new(AppState::blank()));
    state
        .borrow_mut()
        .dialogs
        .open(id, None)
        .expect("the frozen dialog opens");
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| show(ui, &mut shown.borrow_mut()));
    fixture.room(room);
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(3);
    fixture
}

/// Return the width the fixture rendered dialog *id*'s frame at.
fn rendered_dialog_width(fixture: &Fixture, id: &str) -> f32 {
    fixture
        .by_role(Role::DIALOG)
        .first()
        .map_or_else(|| panic!("{id} renders"), |target| target.rect.width())
}

#[rstest]
#[case::ride_setup("ride_setup_dlg")]
#[case::start_blocked("start_blocked_dlg")]
#[case::exit_running("exit_running_dlg")]
#[case::delete_ride("delete_ride_dlg")]
#[case::resume("resume_dlg")]
#[case::set_start("set_start_dlg")]
#[case::about("about_dlg")]
#[case::shortcuts("shortcuts_dlg")]
#[case::rider_editor("rider_editor_dlg")]
#[case::add_rider("add_rider_dlg")]
#[case::csv_preview("csv_preview_dlg")]
#[case::team_editor("team_editor_dlg")]
#[case::add_team("add_team_dlg")]
#[case::rider_issues("rider_issues_dlg")]
#[case::edit_crossing("edit_crossing_dlg")]
#[case::manual_deal("manual_deal_dlg")]
#[case::dnf_confirm("dnf_confirm_dlg")]
#[case::void_card_confirm("void_card_confirm_dlg")]
#[case::ride_library("ride_library_dlg")]
#[case::audit("audit_dlg")]
#[case::settings("settings_dlg")]
#[case::selftest("selftest_dlg")]
#[case::crossing_detail("crossing_detail_dlg")]
#[case::crossing_number("crossing_number_dlg")]
#[case::results("results_dlg")]
#[case::publish_wordpress("publish_wordpress_dlg")]
#[case::publish_running("publish_running_dlg")]
#[case::simulation("simulation_dlg")]
#[case::sim_running("sim_running_dlg")]
#[case::feature_unavailable("feature_unavailable_dlg")]
fn test_show_given_a_frozen_dialog_renders_its_mockup_tier(#[case] id: &'static str) {
    // Arrange
    let fixture = dialog_fixture(id, TIER_ROOM);

    // Act
    let width = rendered_dialog_width(&fixture, id);

    // Assert: the rendered dialog matches the mockup's tier within four points.
    let expected = tier(dialog(id));
    assert!(
        (width - expected).abs() <= 4.0,
        "{id} renders {width:.1} not {expected:.0}"
    );
}

#[test]
fn test_show_given_no_open_dialog_draws_nothing() {
    // Arrange: a state whose stack is empty, as at launch.
    let state = Rc::new(RefCell::new(AppState::blank()));
    let shown = Rc::clone(&state);
    let mut fixture = Fixture::new(move |ui| show(ui, &mut shown.borrow_mut()));
    fixture.room(Vec2::new(800.0, 600.0));
    UiFonts::new(&I18nScripts).install(fixture.ctx());
    fixture.idle(2);

    // Act
    let painted = fixture.texts().len();
    let dialog = fixture.by_role(Role::DIALOG).len();

    // Assert: no dialog frame and no text shows.
    assert_eq!(painted, 0);
    assert_eq!(dialog, 0);
}

#[test]
fn test_show_given_a_wide_dialog_in_a_small_room_fills_the_room_cap() {
    // Arrange: at the app's documented 1100-point window a wide dialog still renders its tier,
    // because the overlay's width cap is widened to hold it (the mockup's `min(980px, 100%)`).
    let id = "rider_editor_dlg";
    let fixture = dialog_fixture(id, Vec2::new(1100.0, 780.0));

    // Act
    let width = rendered_dialog_width(&fixture, id);

    // Assert
    assert!((width - 980.0).abs() <= 4.0, "renders {width:.1} not 980");
}

// -------------------------------------------------------- the CSV import gate

/// Return a CSV preview model that does or does not allow Import.
fn csv_model(can_import: bool) -> CsvPreviewModel {
    CsvPreviewModel {
        summary: String::new(),
        conflicts: Vec::new(),
        can_import,
    }
}

#[test]
fn test_button_enabled_given_a_csv_model_that_can_import_enables_import() {
    // Arrange
    let mut state = AppState::blank();
    state.csv_preview.model = Some(csv_model(true));

    // Act
    let enabled = button_enabled(&state, "csv_preview_dlg", Button::Ok);

    // Assert
    assert!(enabled);
}

#[test]
fn test_button_enabled_given_a_csv_model_that_cannot_import_disables_import() {
    // Arrange
    let mut state = AppState::blank();
    state.csv_preview.model = Some(csv_model(false));

    // Act
    let enabled = button_enabled(&state, "csv_preview_dlg", Button::Ok);

    // Assert
    assert!(!enabled);
}

#[test]
fn test_button_enabled_given_no_csv_model_disables_import() {
    // Arrange
    let state = AppState::blank();

    // Act
    let enabled = button_enabled(&state, "csv_preview_dlg", Button::Ok);

    // Assert
    assert!(!enabled);
}
