// SPDX-License-Identifier: GPL-3.0-only

//! The results window: the Teams/Solo notebook and the stale-export infobar.

use std::borrow::Cow;

use craft::behavior::{DisplayOrder, ItemSource};
use craft::egui::Ui;
use craft::theme::variant::Tone;
use craft::ui::contract::{Show as _, ShowCollection as _};
use craft::ui::display::{Shade, Text};
use craft::ui::tabs::{Tab, TabStrip};

use super::dialogs::{
    BEST5, DRAW, HAND, KIND, LAP, NAME, PLACE, PLATE, TOTAL, TableData, TableRow, notice, tab_pick,
    table,
};
use crate::ui::presenters::results::StandingsRowModel;
use crate::ui::state::AppState;
use crate::ui::state::exports::ResultsTab;
use crate::ui::table_fit::FitColumn;

#[cfg(test)]
mod tests;

/// The standings rows' visible height before the table scrolls.
const VISIBLE_ROWS: u16 = 8;

/// The results window's empty state while no ride is open.
const NO_STANDINGS_NO_RIDE: &str = "No standings yet — open a ride.";

/// The empty state of either standings pane.
const NO_STANDINGS: &str = "No standings yet";

/// The warning a correction after the last export raises.
const STALE_NOTE: &str = "A correction landed after the last export; export again.";

/// Show the standings notebook.
pub(crate) fn body(ui: &mut Ui, state: &mut AppState) {
    if let Some(error) = state.results.error.clone() {
        notice(ui, "results_error", Tone::Bad, error);
    }
    if state.ride.is_none() {
        let _ = Text::new(NO_STANDINGS_NO_RIDE).shade(Shade::Muted).show(ui);
        return;
    }
    let is_stale = match state.results.model.as_ref() {
        Some(model) => model.stale,
        None => return,
    };
    if is_stale {
        // The design puts the notice above the notebook (`design/mockups/index.html`, `#s-results`).
        notice(ui, "stale_infobar", Tone::Warn, STALE_NOTE);
    }
    let solo_only = state
        .ride
        .as_ref()
        .is_some_and(|ride| ride.config.entry_mode == rivercrossing_ride::EntryMode::Solo);
    if solo_only {
        let Some(data) = solo_table(state) else {
            return;
        };
        standings_list(ui, state, "standings_list", &data);
        return;
    }
    notebook(ui, state);
    let Some(data) = standings_table(state) else {
        return;
    };
    let id = match state.results.tab {
        ResultsTab::Teams => "teams_standings_list",
        ResultsTab::Solo => "solo_standings_list",
    };
    standings_list(ui, state, id, &data);
}

/// Return the Solo pane's table, built under the model's borrow so the table call keeps the state.
fn solo_table(state: &AppState) -> Option<TableData> {
    state
        .results
        .model
        .as_ref()
        .map(|model| solo_standings(&model.solo))
}

/// Return the table of the tab the notebook shows, built under the model's borrow.
fn standings_table(state: &AppState) -> Option<TableData> {
    state
        .results
        .model
        .as_ref()
        .map(|model| match state.results.tab {
            ResultsTab::Teams => team_standings(&model.teams),
            ResultsTab::Solo => solo_standings(&model.solo),
        })
}

/// Show one standings table under its frozen id.
#[expect(
    clippy::too_many_arguments,
    reason = "a view helper takes the `Ui`, the state and the frozen ids it paints; a parameter struct would separate the values from the widget order"
)]
fn standings_list(ui: &mut Ui, state: &mut AppState, id: &'static str, data: &TableData) {
    let _ = table(ui, state, id, data, VISIBLE_ROWS, NO_STANDINGS, None);
}

/// Show the Teams/Solo notebook under its frozen id.
fn notebook(ui: &mut Ui, state: &mut AppState) {
    let shown = tab_index(state.results.tab);
    let out = ui
        .push_id("results_notebook", |ui| {
            TabStrip::new("Standings notebook")
                .shown(shown)
                .show_items(ui, &TABS, &mut |key, _| {
                    Tab::new(tab_title(*key)).closable(false)
                })
        })
        .inner;
    if let Some(picked) = tab_pick(&out.response.events, out.picked) {
        state.results.tab = tab_of(picked);
    }
}

/// Return the tab key the displayed tab shows.
fn tab_index(tab: ResultsTab) -> u8 {
    match tab {
        ResultsTab::Teams => 0,
        ResultsTab::Solo => 1,
    }
}

/// Return the tab for a picked key.
fn tab_of(key: u8) -> ResultsTab {
    if key == 0 {
        ResultsTab::Teams
    } else {
        ResultsTab::Solo
    }
}

/// Return a tab's title.
fn tab_title(key: u8) -> &'static str {
    if key == 0 { "Teams" } else { "Solo" }
}

/// The results notebook's two tabs as a keyed collection source.
#[derive(Clone, Copy, Debug, Default)]
struct Tabs;

impl DisplayOrder<u8> for Tabs {
    fn len(&self) -> usize {
        2
    }

    fn key(&self, at: usize) -> u8 {
        u8::from(at != 0)
    }

    fn index_of(&self, key: &u8) -> Option<usize> {
        match key {
            0 => Some(0),
            1 => Some(1),
            _ => None,
        }
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(tab_title(u8::from(at != 0))))
    }
}

impl ItemSource<u8> for Tabs {}

/// The shared results notebook source.
const TABS: Tabs = Tabs;

/// Return the Teams pane's rows as a table, keeping the window's existing columns.
fn team_standings(rows: &[StandingsRowModel]) -> TableData {
    TableData {
        fit: vec![
            FitColumn::new(PLACE, "Place", 60.0),
            FitColumn::new(PLATE, "Plate", 50.0),
            FitColumn::new(NAME, "Entry", 160.0).weight(1.0),
            FitColumn::new(KIND, "Type", 60.0),
            FitColumn::new(LAP, "Laps", 50.0),
            FitColumn::new(HAND, "Hand", 210.0),
            FitColumn::new(BEST5, "Best 5", 160.0),
            FitColumn::new(TOTAL, "Total", 80.0),
        ],
        rows: rows.iter().map(team_row).collect(),
    }
}

/// Return one Teams row.
fn team_row(row: &StandingsRowModel) -> TableRow {
    TableRow {
        label: row.name.clone(),
        // The label carries the entry's name into its column.
        cells: vec![
            (PLACE, place_text(row)),
            (PLATE, row.plate.clone()),
            (KIND, kind_text(row).to_owned()),
            (LAP, row.laps.to_string()),
            (HAND, row.hand.clone()),
            (BEST5, row.best5.clone()),
            (TOTAL, duration_text(row.total_time)),
        ],
        ..TableRow::default()
    }
}

/// Return the Solo pane's rows as a table: its own columns, without the Teams pane's constant Type
/// and with the tie-break Draw beside the hand.
fn solo_standings(rows: &[StandingsRowModel]) -> TableData {
    TableData {
        fit: vec![
            FitColumn::new(PLACE, "Place", 60.0),
            FitColumn::new(PLATE, "Plate", 50.0),
            FitColumn::new(NAME, "Entry", 160.0).weight(1.0),
            FitColumn::new(LAP, "Laps", 50.0),
            FitColumn::new(HAND, "Hand", 210.0),
            FitColumn::new(BEST5, "Best 5", 160.0),
            FitColumn::new(DRAW, "Draw", 60.0),
            FitColumn::new(TOTAL, "Total", 80.0),
        ],
        rows: rows
            .iter()
            .map(|row| TableRow {
                label: row.name.clone(),
                cells: vec![
                    (PLACE, place_text(row)),
                    (PLATE, row.plate.clone()),
                    (LAP, row.laps.to_string()),
                    (HAND, row.hand.clone()),
                    (BEST5, row.best5.clone()),
                    (DRAW, row.draw.clone()),
                    (TOTAL, duration_text(row.total_time)),
                ],
                ..TableRow::default()
            })
            .collect(),
    }
}

/// Return the Place cell: the number, or the DNS marker.
fn place_text(row: &StandingsRowModel) -> String {
    row.place
        .map_or_else(|| "DNS".to_owned(), |place| place.to_string())
}

/// Return the Type cell.
fn kind_text(row: &StandingsRowModel) -> &'static str {
    match row.kind {
        rivercrossing_ride::SnapshotKind::Team => "Team",
        rivercrossing_ride::SnapshotKind::Solo => "Solo",
    }
}

/// Return *seconds* as `H:MM:SS`, zero when no crossing credited a time.
fn duration_text(seconds: f64) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the board shows whole seconds of a non-negative ride clock"
    )]
    let whole = seconds.max(0.0) as u64;
    format!(
        "{}:{:02}:{:02}",
        whole / 3600,
        whole % 3600 / 60,
        whole % 60
    )
}
