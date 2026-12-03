// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the menu rows' check and radio marks.

use rivercrossing_store::AppSettings;
use rstest::rstest;

use super::{check_value, rows};
use crate::ui::action::id::{MI_DUPLICATE_RIDE, MI_EDIT_RIDE, MI_OPEN_LIBRARY, MI_START_RIDE};
use crate::ui::action::spec::CheckKind;
use crate::ui::state::AppState;

/// Return settings with every checkable option off.
fn all_checks_off() -> AppSettings {
    AppSettings {
        publish_show_times: false,
        publish_laps_board: false,
        publish_time_board: false,
        publish_full_field: false,
        publish_all_cards: false,
        show_dns_riders: false,
        show_total_times: false,
        show_lap_time: false,
        ..AppSettings::default()
    }
}

/// Return settings with every checkable option off but *check*'s own field on.
fn only_on(check: CheckKind) -> AppSettings {
    let mut settings = all_checks_off();
    match check {
        CheckKind::PublishShowTimes => settings.publish_show_times = true,
        CheckKind::LapsBoard => settings.publish_laps_board = true,
        CheckKind::TimeBoard => settings.publish_time_board = true,
        CheckKind::FullField => settings.publish_full_field = true,
        CheckKind::AllCards => settings.publish_all_cards = true,
        CheckKind::ShowDnsRiders => settings.show_dns_riders = true,
        CheckKind::ShowTotalTimes => settings.show_total_times = true,
        CheckKind::ShowLapTime => settings.show_lap_time = true,
    }
    settings
}

#[rstest]
#[case(CheckKind::PublishShowTimes)]
#[case(CheckKind::LapsBoard)]
#[case(CheckKind::TimeBoard)]
#[case(CheckKind::FullField)]
#[case(CheckKind::AllCards)]
#[case(CheckKind::ShowDnsRiders)]
#[case(CheckKind::ShowTotalTimes)]
#[case(CheckKind::ShowLapTime)]
fn test_check_value_given_its_setting_on_reads_true(#[case] check: CheckKind) {
    // Arrange
    let mut state = AppState::blank();
    state.settings = only_on(check);

    // Act
    let value = check_value(&state, check);

    // Assert
    assert!(value, "{check:?} reads its own saved setting");
}

#[rstest]
#[case(CheckKind::PublishShowTimes)]
#[case(CheckKind::LapsBoard)]
#[case(CheckKind::TimeBoard)]
#[case(CheckKind::FullField)]
#[case(CheckKind::AllCards)]
#[case(CheckKind::ShowDnsRiders)]
#[case(CheckKind::ShowTotalTimes)]
#[case(CheckKind::ShowLapTime)]
fn test_check_value_given_its_setting_off_reads_false(#[case] check: CheckKind) {
    // Arrange
    let mut state = AppState::blank();
    state.settings = all_checks_off();

    // Act
    let value = check_value(&state, check);

    // Assert
    assert!(!value, "{check:?} reads its own saved setting");
}

#[rstest]
#[case(MI_OPEN_LIBRARY)]
#[case(MI_START_RIDE)]
#[case(MI_EDIT_RIDE)]
#[case(MI_DUPLICATE_RIDE)]
fn test_rows_given_a_row_without_a_mark_keeps_both_marks_none(
    #[case] id: crate::ui::action::id::ActionId,
) {
    // Arrange
    let state = AppState::blank();

    // Act
    let rows = rows(&state);
    let row = rows
        .iter()
        .find(|row| row.id == id)
        .expect("the registry carries the row");

    // Assert
    assert_eq!((row.checked, row.radio), (None, None));
}
