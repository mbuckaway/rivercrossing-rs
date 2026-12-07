// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the dialog stack: open, close, Esc, Enter and focus return.

use std::collections::BTreeMap;

use rstest::rstest;

use super::{DialogError, DialogEvent, DialogStack, DialogTransition, Focus, Key, OpenDialog};
use crate::ui::dialogs::spec::{Button, DialogSpec};

/// Build a stack whose only dialog carries an id that the registry does not hold.
fn stack_with_an_unknown_dialog() -> DialogStack {
    DialogStack {
        open: vec![OpenDialog {
            id: "no_such_dlg",
            opener: None,
            fields: BTreeMap::new(),
            focus: Focus::Button(Button::Ok),
        }],
        transitions: Vec::new(),
    }
}

#[test]
fn test_open_sets_the_initial_focus_to_the_first_field() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    stack.open("ride_setup_dlg", Some("main_frame"))?;

    // Assert
    assert_eq!(
        stack.top().map(|dialog| dialog.focus.clone()),
        Some(Focus::Field("name_input"))
    );
    Ok(())
}

#[test]
fn test_open_without_a_field_focuses_the_primary_button() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    stack.open("resume_dlg", None)?;

    // Assert
    assert_eq!(
        stack.top().map(|dialog| dialog.focus.clone()),
        Some(Focus::Button(Button::Custom("continue_btn")))
    );
    Ok(())
}

#[test]
fn test_a_destructive_dialog_starts_on_cancel() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();

    // Act: the typed confirmation field takes the focus, and Enter still cancels.
    stack.open("delete_ride_dlg", Some("ride_library_dlg"))?;
    let event = stack.confirm()?;

    // Assert
    assert_eq!(
        event,
        DialogEvent::Confirmed {
            id: "delete_ride_dlg",
            button: Button::Cancel,
            opener: Some("ride_library_dlg"),
        }
    );
    Ok(())
}

#[test]
fn test_esc_cancels_a_non_destructive_dialog_and_reports_the_opener() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", Some("main_frame"))?;

    // Act
    let event = stack.key(Key::Escape);

    // Assert
    assert_eq!(
        event,
        Ok(Some(DialogEvent::Cancelled {
            id: "ride_setup_dlg",
            opener: Some("main_frame"),
        }))
    );
    assert_eq!(stack.top(), None);
    Ok(())
}

#[test]
fn test_enter_activates_the_default_button() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", Some("main_frame"))?;

    // Act
    let event = stack.key(Key::Enter);

    // Assert
    assert_eq!(
        event,
        Ok(Some(DialogEvent::Confirmed {
            id: "ride_setup_dlg",
            button: Button::Ok,
            opener: Some("main_frame"),
        }))
    );
    Ok(())
}

#[test]
fn test_destructive_confirm_defaults_to_cancel() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("delete_ride_dlg", Some("ride_library_dlg"))?;

    // Act
    let event = stack.confirm();

    // Assert
    assert_eq!(
        event,
        Ok(DialogEvent::Confirmed {
            id: "delete_ride_dlg",
            button: Button::Cancel,
            opener: Some("ride_library_dlg"),
        })
    );
    Ok(())
}

#[test]
fn test_focus_is_returned_to_the_opener_on_close() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("start_blocked_dlg", Some("start_btn"))?;

    // Act
    let event = stack.confirm();

    // Assert
    assert_eq!(
        event,
        Ok(DialogEvent::Confirmed {
            id: "start_blocked_dlg",
            button: Button::Ok,
            opener: Some("start_btn"),
        })
    );
    Ok(())
}

#[test]
fn test_nested_dialogs_close_in_order() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", Some("main_frame"))?;
    stack.open("set_start_dlg", Some("ride_setup_dlg"))?;

    // Act
    let event = stack.cancel();

    // Assert
    assert_eq!(
        event,
        Ok(DialogEvent::Cancelled {
            id: "set_start_dlg",
            opener: Some("ride_setup_dlg"),
        })
    );
    assert_eq!(stack.top().map(|dialog| dialog.id), Some("ride_setup_dlg"));
    Ok(())
}

#[test]
fn test_set_field_writes_and_reads_the_top_dialog() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", None)?;

    // Act
    stack.set_field("name_input", "Club poker night")?;

    // Assert
    assert_eq!(stack.field("name_input"), Some("Club poker night"));
    Ok(())
}

#[test]
fn test_set_field_writes_a_field_that_is_not_the_initial_focus() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("delete_ride_dlg", None)?;

    // Act
    stack.set_field("confirm_name_input", "Club poker night")?;

    // Assert
    assert_eq!(stack.field("confirm_name_input"), Some("Club poker night"));
    Ok(())
}

#[test]
fn test_set_field_given_an_unknown_field_errors() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", None)?;

    // Act
    let result = stack.set_field("bogus_field", "x");

    // Assert
    assert_eq!(result, Err(DialogError::UnknownField));
    Ok(())
}

#[test]
fn test_set_field_given_a_field_of_another_dialog_errors() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", None)?;

    // Act
    let result = stack.set_field("plate_input", "R1");

    // Assert
    assert_eq!(result, Err(DialogError::UnknownField));
    Ok(())
}

#[test]
fn test_set_field_given_a_control_that_is_not_settable_errors() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", None)?;

    // Act
    let result = stack.set_field("setup_infobar", "x");

    // Assert
    assert_eq!(result, Err(DialogError::UnknownField));
    Ok(())
}

#[test]
fn test_key_on_an_empty_stack_errors() {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    let result = stack.key(Key::Escape);

    // Assert
    assert_eq!(result, Err(DialogError::NotOpen));
}

#[test]
fn test_cancel_on_an_empty_stack_errors() {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    let result = stack.cancel();

    // Assert
    assert_eq!(result, Err(DialogError::NotOpen));
}

#[test]
fn test_confirm_on_an_empty_stack_errors() {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    let result = stack.confirm();

    // Assert
    assert_eq!(result, Err(DialogError::NotOpen));
}

#[test]
fn test_set_field_on_an_empty_stack_errors() {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    let result = stack.set_field("name_input", "x");

    // Assert
    assert_eq!(result, Err(DialogError::NotOpen));
}

#[test]
fn test_field_on_an_empty_stack_returns_none() {
    // Arrange
    let stack = DialogStack::default();

    // Act
    let found = stack.field("name_input");

    // Assert
    assert_eq!(found, None);
}

#[test]
fn test_field_given_an_unset_field_returns_none() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", None)?;

    // Act
    let found = stack.field("name_input");

    // Assert
    assert_eq!(found, None);
    Ok(())
}

#[test]
fn test_open_given_an_unknown_dialog_errors() {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    let result = stack.open("no_such_dlg", None);

    // Assert
    assert_eq!(result, Err(DialogError::UnknownDialog));
    assert_eq!(stack.top(), None);
}

#[test]
fn test_open_given_a_window_that_is_not_a_dialog_errors() {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    let result = stack.open("main_frame", None);

    // Assert
    assert_eq!(result, Err(DialogError::UnknownDialog));
    assert_eq!(stack.top(), None);
}

#[test]
fn test_confirm_given_a_dialog_missing_from_the_registry_errors() {
    // Arrange
    let mut stack = stack_with_an_unknown_dialog();

    // Act
    let result = stack.confirm();

    // Assert
    assert_eq!(result, Err(DialogError::UnknownDialog));
}

#[test]
fn test_is_empty_with_no_dialog_open() {
    // Arrange
    let stack = DialogStack::default();

    // Act
    let state = (stack.is_empty(), stack.top().is_none());

    // Assert
    assert_eq!(state, (true, true));
}

#[test]
fn test_is_empty_with_a_dialog_open() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("about_dlg", None)?;

    // Act
    let state = (stack.is_empty(), stack.top().is_none());

    // Assert
    assert_eq!(stack.top().map(|dialog| dialog.id), Some("about_dlg"));
    assert_eq!(state, (false, false));
    Ok(())
}

#[test]
fn test_activate_reports_the_clicked_button_not_the_default() -> Result<(), String> {
    // Arrange
    let mut stack = DialogStack::default();
    stack
        .open("resume_dlg", None)
        .map_err(|_| "the resume dialog refuses to open".to_owned())?;

    // Act
    let event = stack
        .activate(Button::Custom("library_btn"))
        .map_err(|_| "the dialog was not open".to_owned())?;

    // Assert
    assert_eq!(
        event,
        DialogEvent::Confirmed {
            id: "resume_dlg",
            button: Button::Custom("library_btn"),
            opener: None,
        }
    );
    assert!(stack.is_empty());
    Ok(())
}

#[test]
fn test_activate_given_no_dialog_errors() {
    // Arrange
    let mut stack = DialogStack::default();

    // Act
    let event = stack.activate(Button::Ok);

    // Assert
    assert_eq!(event, Err(DialogError::NotOpen));
}

#[test]
fn test_take_transitions_reports_the_open_then_drains() -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open("ride_setup_dlg", None)?;

    // Act
    let transitions = stack.take_transitions();

    // Assert
    assert_eq!(
        transitions,
        vec![DialogTransition {
            id: "ride_setup_dlg",
            opened: true,
        }]
    );
    assert_eq!(stack.take_transitions(), Vec::<DialogTransition>::new());
    Ok(())
}

/// Return the frozen contract of *id*, which every case names from the dialog registry.
fn contract(id: &'static str) -> DialogSpec {
    *crate::ui::dialogs::spec::spec(id).expect("the case names a frozen dialog")
}

/// Return the button Enter activates for *spec*: the cancel button on a destructive dialog.
fn enter_button(spec: DialogSpec) -> Button {
    if spec.destructive {
        spec.cancel
    } else {
        spec.default
    }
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
fn test_a_dialog_opens_on_its_spec_focus(#[case] id: &'static str) -> Result<(), DialogError> {
    // Arrange
    let spec = contract(id);
    let mut stack = DialogStack::default();

    // Act
    stack.open(id, Some("main_frame"))?;

    // Assert
    assert_eq!(
        stack.top().map(|dialog| dialog.focus.clone()),
        Some(
            spec.first_field
                .map_or(Focus::Button(enter_button(spec)), Focus::Field)
        )
    );
    Ok(())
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
fn test_a_dialog_esc_cancels_and_returns_focus(
    #[case] id: &'static str,
) -> Result<(), DialogError> {
    // Arrange
    let spec = contract(id);
    let mut stack = DialogStack::default();
    stack.open(id, Some("main_frame"))?;

    // Act
    let event = stack.key(Key::Escape);

    // Assert
    assert!(
        matches!(
            spec.cancel,
            Button::Cancel | Button::Close | Button::Custom("cancel_btn")
        ),
        "{id}'s Esc button {:?} is not the safe one",
        spec.cancel
    );
    assert_eq!(
        event,
        Ok(Some(DialogEvent::Cancelled {
            id,
            opener: Some("main_frame"),
        }))
    );
    assert_eq!(stack.top(), None);
    Ok(())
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
fn test_a_dialog_enter_activates_its_safe_default(
    #[case] id: &'static str,
) -> Result<(), DialogError> {
    // Arrange
    let spec = contract(id);
    let mut stack = DialogStack::default();
    stack.open(id, Some("main_frame"))?;

    // Act
    let event = stack.key(Key::Enter);

    // Assert
    assert_eq!(
        event,
        Ok(Some(DialogEvent::Confirmed {
            id,
            button: enter_button(spec),
            opener: Some("main_frame"),
        }))
    );
    assert_eq!(stack.top(), None);
    Ok(())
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
fn test_a_dialog_cancel_without_an_opener_reports_none(
    #[case] id: &'static str,
) -> Result<(), DialogError> {
    // Arrange
    let mut stack = DialogStack::default();
    stack.open(id, None)?;

    // Act
    let event = stack.cancel();

    // Assert
    assert_eq!(event, Ok(DialogEvent::Cancelled { id, opener: None }));
    Ok(())
}
