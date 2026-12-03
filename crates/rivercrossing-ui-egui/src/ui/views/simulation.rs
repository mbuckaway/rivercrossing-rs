// SPDX-License-Identifier: GPL-3.0-only

//! The simulator form and its progress window.

use craft::egui::Ui;
use craft::theme::variant::Tone;
use craft::ui::contract::{Props as _, Show as _};
use craft::ui::display::{Progress, Text};

use super::dialogs::{notice, pair, select_owned, stack_whole_field};
use crate::ui::presenters::simulator::{INTERVAL_MAX_MINUTES, INTERVAL_MIN_MINUTES};
use crate::ui::state::AppState;
use crate::ui::state::exports::count_value;

#[cfg(test)]
mod tests;

/// The highest count a behaviour choice offers.
const MAX_CHOICE: i64 = 9;

/// Show the simulator form as the mockup's two-column grid of four rows
/// (`design/mockups/index.html`, `#s-sim`).
pub(crate) fn form_body(ui: &mut Ui, state: &mut AppState) {
    pair(ui, |left, right| {
        stack_whole_field(
            left,
            state,
            "riders_spin",
            "Number of riders",
            1.0,
            1.0..=2_000.0,
        );
        stack_whole_field(
            right,
            state,
            "teams_spin",
            "Number of teams",
            0.0,
            0.0..=200.0,
        );
    });
    pair(ui, |left, right| {
        stack_whole_field(left, state, "solo_spin", "Solo riders", 0.0, 0.0..=2_000.0);
        stack_whole_field(right, state, "laps_spin", "Laps", 1.0, 1.0..=20.0);
    });
    pair(ui, |left, right| {
        let interval = interval_range();
        stack_whole_field(
            left,
            state,
            "interval_spin",
            "Interval (minutes)",
            *interval.start(),
            interval,
        );
        choices(right, state, "short_lap_choice", "Short-lap riders");
    });
    pair(ui, |left, right| {
        choices(left, state, "lapped_choice", "Lapped riders");
        choices(right, state, "team_stop_choice", "Team riders who stop");
    });
    if let Some(message) = state.sim_message.clone() {
        notice(ui, "sim_infobar", Tone::Bad, message);
    }
}

/// Return the interval spinner's bounds: the simulator's own accepted window.
fn interval_range() -> std::ops::RangeInclusive<f64> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "the simulator's interval bounds are whole minutes far below 2^53"
    )]
    let (low, high) = (INTERVAL_MIN_MINUTES as f64, INTERVAL_MAX_MINUTES as f64);
    low..=high
}

/// Show one count choice bound to a dialog field.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn choices(ui: &mut Ui, state: &mut AppState, id: &'static str, label: &'static str) {
    let stored = state.dialogs.field(id).unwrap_or("0").to_owned();
    let selected = count_value(&stored).to_string();
    let options: Vec<(String, String)> = (0..=MAX_CHOICE)
        .map(|value| (value.to_string(), value.to_string()))
        .collect();
    crate::ui::views::dialogs::field_caption(ui, label);
    if let Some(picked) = select_owned(ui, id, label, &selected, &options) {
        let _ = state.dialogs.set_field(id, picked);
    }
}

/// Show the simulation progress window: a determinate bar and its status line.
pub(crate) fn running_body(ui: &mut Ui, state: &AppState) {
    ui.push_id("sim_status_lbl", |ui| {
        let _ = Text::new(state.sim_status.clone()).show(ui);
    });
    ui.push_id("progress_gauge", |ui| {
        let _ = Progress::new(state.sim_progress)
            .label("Simulation progress")
            .show(ui);
    });
}
