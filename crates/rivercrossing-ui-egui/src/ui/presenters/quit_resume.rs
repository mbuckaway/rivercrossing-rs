// SPDX-License-Identifier: GPL-3.0-only

//! The quit-confirm and resume-dialog decision cores, with no rendering.
//!
//! The rules and the copy follow the Python oracle's `ui/quit_flow.py`,
//! `ui/resume_flow.py` and the launch flow in `ui/app.py`: quitting a RUNNING
//! ride asks through the wall-clock dialog, every other status asks through the
//! plain confirm, and a session that left a ride running opens the resume
//! dialog at the next launch.

use rivercrossing_ride::Timestamp;
use rivercrossing_store::{PreviousSession, SessionState};

#[cfg(test)]
mod tests;

/// The launch prompt that the previous session warrants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LaunchChoice {
    /// Show no prompt; the console stands as it is.
    Nothing,
    /// Show the resume dialog for the ride that was running.
    Resume,
    /// Open the ride library.
    Library,
}

/// Return the running quit dialog's message, which names the ride.
#[must_use]
pub(crate) fn running_exit_message(ride_name: &str) -> String {
    format!(
        "{ride_name} is still running. Quitting won't stop the ride — \
         it keeps timing on the wall clock, and you'll be asked to continue when you reopen."
    )
}

/// Return the launch prompt that *session* warrants.
///
/// A session that left a ride running resumes it: [`SessionState::RunningAtExit`]
/// always, and a crash only when it recorded a ride. Otherwise a store that
/// holds rides opens the library, and an empty store shows nothing.
#[must_use]
pub(crate) fn launch_choice(session: &PreviousSession, has_rides: bool) -> LaunchChoice {
    let running_at_exit = session.state == SessionState::RunningAtExit;
    let crashed_with_ride = session.state == SessionState::Crashed && session.ride_id.is_some();
    if running_at_exit || crashed_with_ride {
        return LaunchChoice::Resume;
    }
    if has_rides {
        return LaunchChoice::Library;
    }
    LaunchChoice::Nothing
}

/// Return the resume dialog's message for *`ride_name`*.
///
/// A clean quit has no running ride to resume, so wording one is a caller bug
/// and returns the refusal.
///
/// # Errors
///
/// Return the refusal when *state* is [`SessionState::CleanQuit`].
pub(crate) fn continue_message(
    ride_name: &str,
    state: SessionState,
    at: Timestamp,
) -> Result<String, String> {
    let time_text = format!("{:02}:{:02}", at.hour(), at.minute());
    match state {
        SessionState::RunningAtExit => Ok(format!(
            "\"{ride_name}\" is still running. You quit at {time_text} — \
             the ride kept running on the wall clock."
        )),
        SessionState::Crashed => Ok(format!(
            "\"{ride_name}\" is still running. The app closed unexpectedly at {time_text} — \
             the ride kept running on the wall clock."
        )),
        SessionState::CleanQuit => Err(format!("no resume copy for {}", state.as_str())),
    }
}
