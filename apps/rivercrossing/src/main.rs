// SPDX-License-Identifier: GPL-3.0-only

//! The `RiverCrossing` desktop binary: open the shell window and run it until it closes.

// The release build opens no console window on Windows; the debug build keeps it for diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rivercrossing_ui_egui::ui::automation::ControlConfig;

#[cfg(debug_assertions)]
use craft::automation::args::{ControlOptions, EnvNames, FlagNames};

/// Open the `RiverCrossing` window and run the app until the window closes.
fn main() -> eframe::Result {
    rivercrossing_ui_egui::run(smoke_quit_after(), control_launch())
}

/// Return the debug-only self-quit delay from `RIVERCROSSING_SMOKE_QUIT_AFTER_MS`.
///
/// This is the launch-path smoke seam. The functional test sets the variable, so the window
/// closes by itself and the test never has to signal the process. Only a debug build reads it:
/// a release build ignores the variable, because a shipped app must not quit on environment
/// input. A malformed value is reported on stderr and read as no delay, so a typo becomes a
/// warning rather than a window that never quits by itself.
#[cfg(debug_assertions)]
fn smoke_quit_after() -> Option<std::time::Duration> {
    use rivercrossing::control_args;

    let raw = std::env::var("RIVERCROSSING_SMOKE_QUIT_AFTER_MS").ok();
    match control_args::smoke_quit_delay(raw.as_deref()) {
        Ok(delay) => delay,
        Err(report) => {
            use std::io::Write;

            writeln!(std::io::stderr(), "warning: {report}").ok();
            None
        }
    }
}

/// Return no self-quit delay: a release build never quits on environment input.
#[cfg(not(debug_assertions))]
fn smoke_quit_after() -> Option<std::time::Duration> {
    None
}

/// Parse the debug-only control flags and resolve their environment fallbacks.
///
/// The whole acquisition is debug-only: a release build returns `None` and ignores both the flags
/// and the `RIVERCROSSING_CONTROL_*` variables.
#[cfg(debug_assertions)]
fn control_launch() -> Option<ControlConfig> {
    use rivercrossing::control_args::{self, ControlOutcome};

    let names = EnvNames::for_app("RIVERCROSSING");
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = match control_args::parse_control_flags(&arguments) {
        Ok(ControlOutcome::Help) => control_args::help_exit(),
        Ok(ControlOutcome::Options(options)) => options,
        Err(error) => control_args::usage_exit(error),
    };
    let options = ControlOptions::resolve(options, &names)
        .unwrap_or_else(|error| control_args::usage_exit(error));
    options
        .check(&FlagNames::default(), &names)
        .unwrap_or_else(|error| control_args::usage_exit(error));
    options.port?;
    let token = options
        .server_token()
        .unwrap_or_else(|error| control_args::usage_exit(error));
    control_args::notice(&options, &token);
    Some(ControlConfig { options, token })
}

/// Return no control configuration: a release build ignores the flags and the environment.
#[cfg(not(debug_assertions))]
fn control_launch() -> Option<ControlConfig> {
    None
}
