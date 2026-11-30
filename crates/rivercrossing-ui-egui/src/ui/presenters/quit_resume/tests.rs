// SPDX-License-Identifier: GPL-3.0-only

//! Unit tests for the quit-confirm and resume-dialog decision cores.

use pretty_assertions::assert_eq;
use rivercrossing_ride::Timestamp;
use rivercrossing_store::{PreviousSession, SessionState};
use rstest::rstest;
use time::{Date, Month, OffsetDateTime, Time};

use super::{LaunchChoice, continue_message, launch_choice, running_exit_message};

// ------------------------------------------------------------- fixtures

/// Return the fixture instant at *hour*:*minute* on the event date.
fn instant(hour: u8, minute: u8) -> Result<Timestamp, String> {
    let date =
        Date::from_calendar_date(2026, Month::September, 20).map_err(|error| error.to_string())?;
    let time = Time::from_hms(hour, minute, 0).map_err(|error| error.to_string())?;
    Ok(OffsetDateTime::new_utc(date, time))
}

/// Build one previous-session record.
fn session(state: SessionState, ride_id: Option<i64>) -> Result<PreviousSession, String> {
    Ok(PreviousSession {
        state,
        ride_id,
        ended_at: Some(instant(12, 41)?),
    })
}

// ------------------------------------------------------------- messages

#[test]
fn test_quit_running_exit_message_names_the_ride_and_the_wall_clock() {
    // Arrange, Act
    let message = running_exit_message("GORBA EPIC 2026");

    // Assert
    assert_eq!(
        message,
        "GORBA EPIC 2026 is still running. Quitting won't stop the ride — \
         it keeps timing on the wall clock, and you'll be asked to continue when you reopen."
    );
}

#[test]
fn test_quit_running_exit_message_given_two_rides_differs_per_ride() {
    // Arrange, Act
    let first = running_exit_message("GORBA EPIC 2026");
    let second = running_exit_message("Club poker night");

    // Assert
    assert_ne!(first, second);
    assert_eq!(second.starts_with("Club poker night"), true);
    assert_eq!(second.contains("GORBA EPIC 2026"), false);
}

// ---------------------------------------------------- continue_message

#[test]
fn test_quit_continue_message_given_running_at_exit_names_the_ride_and_quit_time()
-> Result<(), String> {
    // Arrange
    let at = instant(12, 41)?;

    // Act
    let message = continue_message("GORBA EPIC 2026", SessionState::RunningAtExit, at);

    // Assert
    assert_eq!(
        message,
        Ok("\"GORBA EPIC 2026\" is still running. You quit at 12:41 — \
             the ride kept running on the wall clock."
            .to_owned())
    );
    Ok(())
}

#[test]
fn test_quit_continue_message_given_crashed_names_the_closed_unexpectedly_time()
-> Result<(), String> {
    // Arrange
    let at = instant(12, 41)?;

    // Act
    let message = continue_message("GORBA EPIC 2026", SessionState::Crashed, at);

    // Assert
    assert_eq!(
        message,
        Ok(
            "\"GORBA EPIC 2026\" is still running. The app closed unexpectedly at 12:41 — \
             the ride kept running on the wall clock."
                .to_owned()
        )
    );
    Ok(())
}

#[test]
fn test_quit_continue_message_given_a_single_digit_hour_zero_pads_the_time() -> Result<(), String> {
    // Arrange
    let at = instant(9, 5)?;

    // Act
    let message = continue_message("Ride", SessionState::RunningAtExit, at);

    // Assert
    assert_eq!(
        message,
        Ok("\"Ride\" is still running. You quit at 09:05 — \
             the ride kept running on the wall clock."
            .to_owned())
    );
    Ok(())
}

#[test]
fn test_quit_continue_message_given_clean_quit_refuses_with_its_state() -> Result<(), String> {
    // Arrange
    let at = instant(12, 41)?;

    // Act
    let message = continue_message("Ride", SessionState::CleanQuit, at);

    // Assert
    assert_eq!(message, Err("no resume copy for clean_quit".to_owned()));
    Ok(())
}

#[test]
fn test_quit_continue_message_given_quit_and_crash_renders_different_copy() -> Result<(), String> {
    // Arrange
    let at = instant(12, 41)?;

    // Act
    let quit = continue_message("Ride", SessionState::RunningAtExit, at);
    let crash = continue_message("Ride", SessionState::Crashed, at);

    // Assert
    assert_ne!(quit, crash);
    assert_eq!(
        quit.map(|text| text.contains("You quit at 12:41")),
        Ok(true)
    );
    assert_eq!(
        crash.map(|text| text.contains("closed unexpectedly at 12:41")),
        Ok(true)
    );
    Ok(())
}

// -------------------------------------------------------- launch_choice

#[rstest]
#[case((SessionState::RunningAtExit, Some(7), true), LaunchChoice::Resume)]
#[case((SessionState::RunningAtExit, Some(7), false), LaunchChoice::Resume)]
#[case((SessionState::RunningAtExit, None, true), LaunchChoice::Resume)]
#[case((SessionState::Crashed, Some(7), true), LaunchChoice::Resume)]
#[case((SessionState::Crashed, Some(7), false), LaunchChoice::Resume)]
#[case((SessionState::Crashed, None, true), LaunchChoice::Library)]
#[case((SessionState::Crashed, None, false), LaunchChoice::Nothing)]
#[case((SessionState::CleanQuit, Some(7), true), LaunchChoice::Library)]
#[case((SessionState::CleanQuit, None, true), LaunchChoice::Library)]
#[case((SessionState::CleanQuit, None, false), LaunchChoice::Nothing)]
fn test_quit_launch_choice_given_a_session_and_rides_returns_the_prompt(
    #[case] input: (SessionState, Option<i64>, bool),
    #[case] expected: LaunchChoice,
) -> Result<(), String> {
    // Arrange
    let (state, ride_id, has_rides) = input;
    let previous = session(state, ride_id)?;

    // Act
    let choice = launch_choice(&previous, has_rides);

    // Assert
    assert_eq!(choice, expected);
    Ok(())
}
