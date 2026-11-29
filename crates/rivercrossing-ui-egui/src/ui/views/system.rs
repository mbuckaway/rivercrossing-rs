// SPDX-License-Identifier: GPL-3.0-only

//! The About box and the Keyboard Shortcuts list, generated from the action registry.

use craft::egui::Ui;
use craft::ui::buttons::Link;
use craft::ui::contract::Show as _;
use craft::ui::display::Text;

use super::dialogs::{
    NAME, SHORTCUT, TableData, TableRow, field_caption, fit_columns, table, value,
};
use crate::ui::action::spec::{ACTIONS, command_text};
use crate::ui::state::AppState;

#[cfg(test)]
mod tests;

/// The product version the About box names.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The product description line.
const DESCRIPTION: &str = "Timing & poker-hand scoring for poker-run rides.";

/// The author line.
const AUTHOR: &str = "Storytold";

/// The copyright line.
const COPYRIGHT: &str = "Copyright GORBA";

/// The licence line.
const LICENSE: &str = "GPL-3.0-only";

/// The organizer site the About box links to.
const GORBA_URL: &str = "https://gorba.example";

/// The shortcut rows' visible height before the table scrolls.
const VISIBLE_ROWS: u16 = 20;

/// Show the About box.
pub(crate) fn about(ui: &mut Ui) {
    // The design's `.stat` rows (`design/mockups/index.html`, `#s-about`): a caption over its value.
    value(ui, "version_lbl", "Version", VERSION);
    let _ = Text::new(DESCRIPTION).show(ui);
    value(ui, "author_lbl", "Author", AUTHOR);
    value(ui, "copyright_lbl", "Copyright", COPYRIGHT);
    value(ui, "license_lbl", "License", LICENSE);
    url_row(ui);
}

/// Show the organizer link as a stat row.
fn url_row(ui: &mut Ui) {
    ui.push_id("gorba_link", |ui| {
        ui.vertical(|ui| {
            field_caption(ui, "URL");
            let _ = Link::new(GORBA_URL).url(GORBA_URL).show(ui);
        });
    });
}

/// Show the shortcut table, generated from the registry.
pub(crate) fn shortcuts(ui: &mut Ui, state: &mut AppState) {
    let data = shortcut_table();
    let _ = table(
        ui,
        state,
        "shortcuts_list",
        &data,
        VISIBLE_ROWS,
        "No shortcuts",
        None,
    );
}

/// Return the two-column shortcut table: the registry's documented shortcuts, then the crossing
/// commands that no menu row carries.
fn shortcut_table() -> TableData {
    let mut rows: Vec<TableRow> = ACTIONS
        .iter()
        .filter_map(|row| {
            let shortcut = row.shortcut?;
            Some(TableRow {
                label: row.label.to_owned(),
                // The label carries the command name into its column; a NAME cell would repeat it.
                cells: vec![(SHORTCUT, shortcut.text())],
                ..TableRow::default()
            })
        })
        .collect();
    rows.extend(non_menu_shortcuts());
    TableData {
        fit: fit_columns(&[
            (NAME, "Command", 200.0, 1.0),
            (SHORTCUT, "Shortcut", 120.0, 0.0),
        ]),
        rows,
    }
}

/// Return the shortcut rows for the crossing commands the menu does not carry.
///
/// The design lists seven commands (`design/mockups/index.html`, `#s-shortcuts`); the registry
/// documents the three menu shortcuts, and these four are the console's crossing keys.
fn non_menu_shortcuts() -> Vec<TableRow> {
    let rows = [
        ("Record crossing", "Enter".to_owned()),
        ("Crossing detail", "F2".to_owned()),
        (
            "Delete selected crossing",
            format!("Delete / {}", command_text("D")),
        ),
        ("Edit plate", command_text("E")),
    ];
    rows.into_iter()
        .map(|(label, shortcut)| TableRow {
            label: label.to_owned(),
            cells: vec![(SHORTCUT, shortcut)],
            ..TableRow::default()
        })
        .collect()
}
