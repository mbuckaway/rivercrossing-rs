// SPDX-License-Identifier: GPL-3.0-only

//! The correction forms and the Crossing Detail dialog.

use craft::egui::Ui;
use craft::theme::Variant;
use craft::theme::variant::Tone;
use craft::ui::buttons::Button;
use craft::ui::contract::{Bind, Props as _, Show as _, ShowContainer as _, Sizing};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::text::TextField;

use super::dialogs::{
    field_caption, iso_date_field_filled, notice, stack_narrow_field, stack_text_field_filled,
    value,
};
use crate::ui::state::AppState;

#[cfg(test)]
mod tests;

/// Show the edit-crossing form (edit and add modes share it).
///
/// Edit mode also carries the contract's `void_btn`, which opens the void-card flow for the
/// crossing the operator selected (`design/docs-md/control-mapping.md`, `edit_crossing_dlg`).
pub(crate) fn edit_crossing(ui: &mut Ui, state: &mut AppState) {
    stack_text_field_filled(ui, state, "plate_input", "Plate");
    stack_text_field_filled(ui, state, "time_picker", "Time (H:MM:SS)");
    stack_text_field_filled(ui, state, "reason_input", "Reason");
    void_action(ui, state);
}

/// Show the dialog's "Void card…" action when a selected crossing holds a credited card.
fn void_action(ui: &mut Ui, state: &mut AppState) {
    let can_void = !state.correction.add
        && state
            .crossing_detail
            .as_ref()
            .is_some_and(|detail| detail.card.is_some());
    if !can_void {
        return;
    }
    ui.push_id("void_btn", |ui| {
        let clicked = Button::new("Void card…")
            .variant(Variant::DANGER)
            .show(ui)
            .clicked();
        if clicked {
            state.open_void_card();
        }
    });
}

/// Show the manual-deal form.
pub(crate) fn manual_deal(ui: &mut Ui, state: &mut AppState) {
    stack_text_field_filled(ui, state, "plate_input", "Plate");
    stack_text_field_filled(ui, state, "reason_input", "Reason");
}

/// Show the DNF form: the plate or the entry the operator types names the target.
pub(crate) fn dnf(ui: &mut Ui, state: &mut AppState) {
    stack_text_field_filled(ui, state, "plate_input", "Plate");
    entry_field(ui, state);
    stack_text_field_filled(ui, state, "reason_input", "Reason");
}

/// Show the Entry field: a rider or team name, a plate, or a team key.
fn entry_field(ui: &mut Ui, state: &mut AppState) {
    ui.push_id("entry_lbl", |ui| {
        field_caption(ui, "Entry");
        let _ = TextField::new("Entry", Bind::bound(&mut state.correction_entry))
            .placeholder("Plate or entry")
            .sizing(Sizing::FillWidth)
            .show(ui);
    });
}

/// Show the void-card form.
pub(crate) fn void_card(ui: &mut Ui, state: &mut AppState) {
    let card = state
        .crossing_detail
        .as_ref()
        .map_or_else(String::new, |detail| detail.model.card.clone());
    value(ui, "card_lbl", "Card", card);
    let entry = state
        .crossing_detail
        .as_ref()
        .map_or_else(String::new, |detail| detail.model.rider.clone());
    value(ui, "entry_lbl", "Entry", entry);
    stack_text_field_filled(ui, state, "reason_input", "Reason");
}

/// Show the plate prompt.
pub(crate) fn crossing_number(ui: &mut Ui, state: &mut AppState) {
    stack_narrow_field(ui, state, "number_input", "Plate");
}

/// Show the set-start form.
pub(crate) fn set_start(ui: &mut Ui, state: &mut AppState) {
    iso_date_field_filled(ui, state, "start_date_picker", "Start date");
    stack_text_field_filled(ui, state, "start_time_picker", "Start time (H:MM:SS)");
}

/// Show the Crossing Detail's eight read-only values in the design's two equal columns, then the held
/// card's status as a notice (`design/mockups/index.html`, `#s-crossing-detail`).
pub(crate) fn detail(ui: &mut Ui, state: &mut AppState) {
    let Some(detail) = state.crossing_detail.clone() else {
        return;
    };
    let model = &detail.model;
    // The grid sizes to its content; the row then fills the dialog body and its two cells the row, so
    // the columns never ask for the whole dialog room (`design/mockups/index.html`, `.grid2`).
    let _ = Stack::new()
        .id_salt("crossing_detail_grid")
        .fill_width()
        .show(ui, |ui, _| {
            let _ = Row::new()
                .id_salt("crossing_detail_columns")
                .fill_width()
                .show(ui, |ui, _| {
                    detail_column(
                        ui,
                        [
                            ("crossing_rider_lbl", "Rider", model.rider.as_str()),
                            ("crossing_plate_lbl", "Plate", model.plate.as_str()),
                            ("crossing_time_lbl", "Time", model.time.as_str()),
                            ("crossing_total_lbl", "Total", model.total.as_str()),
                        ],
                    );
                    detail_column(
                        ui,
                        [
                            ("crossing_team_lbl", "Team", model.team.as_str()),
                            ("crossing_lap_lbl", "Lap", model.lap.as_str()),
                            ("crossing_lap_time_lbl", "Lap time", model.lap_time.as_str()),
                            ("crossing_card_lbl", "Card", model.card.as_str()),
                        ],
                    );
                });
        });
    let held = format!("Held card: {}", model.held);
    notice(ui, "crossing_held_lbl", Tone::Info, held);
}

/// Show four label-and-value pairs stacked in one cell of the detail's two-column grid.
fn detail_column(ui: &mut Ui, cells: [(&'static str, &'static str, &str); 4]) {
    let _ = Stack::new().fill_width().show(ui, |ui, _| {
        for (id, caption, text) in cells {
            value(ui, id, caption, text);
        }
    });
}
