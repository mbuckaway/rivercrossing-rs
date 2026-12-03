// SPDX-License-Identifier: GPL-3.0-only

//! The results window: the Teams/Solo notebook and the stale-export infobar.

use std::borrow::Cow;

use craft::behavior::{DisplayOrder, ItemSource};
use craft::egui::Ui;
use craft::theme::variant::Tone;
use craft::ui::contract::{Show as _, ShowCollection as _};
use craft::ui::display::{Shade, Text};
use craft::ui::tabs::{Tab, TabStrip};

use super::dialogs::{TableData, notice, tab_pick, table};
use crate::ui::presenters::results;
use crate::ui::state::AppState;
use crate::ui::state::exports::{ResultsTab, ResultsTables};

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
    ensure_tables(state);
    let solo_only = state
        .ride
        .as_ref()
        .is_some_and(|ride| ride.config.entry_mode == rivercrossing_ride::EntryMode::Solo);
    if solo_only {
        let Some(tables) = state.results.tables.take() else {
            return;
        };
        standings_list(ui, state, "standings_list", &tables.solo);
        state.results.tables = Some(tables);
        return;
    }
    notebook(ui, state);
    let id = match state.results.tab {
        ResultsTab::Teams => "teams_standings_list",
        ResultsTab::Solo => "solo_standings_list",
    };
    let Some(tables) = state.results.tables.take() else {
        return;
    };
    let data = match state.results.tab {
        ResultsTab::Teams => &tables.teams,
        ResultsTab::Solo => &tables.solo,
    };
    standings_list(ui, state, id, data);
    state.results.tables = Some(tables);
}

/// Build the standings tables beside the model, when a fresh model has none.
///
/// The model is rebuilt only when the ride or the export watermark changes, so
/// the tables are rebuilt with it and reused on every repaint between changes.
fn ensure_tables(state: &mut AppState) {
    if state.results.tables.is_some() {
        return;
    }
    let Some(model) = state.results.model.as_ref() else {
        return;
    };
    let teams = results::team_standings(&model.teams);
    let solo = results::solo_standings(&model.solo);
    state.results.tables = Some(ResultsTables { teams, solo });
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
