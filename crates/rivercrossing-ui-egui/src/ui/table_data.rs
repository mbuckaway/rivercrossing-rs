// SPDX-License-Identifier: GPL-3.0-only

//! The plain table model that the dialog and view tables render.
//!
//! A view builds its [`TableData`] once when the underlying rows change, then
//! keeps it beside the model; the table host reads the rows from it each frame.

use craft::behavior::ColumnKey;
use craft::theme::variant::Tone;

use crate::ui::table_fit::FitColumn;

/// The name column, shared by the tables whose first column names a row.
pub(crate) const NAME: ColumnKey = ColumnKey::new("name");
/// The plate column.
pub(crate) const PLATE: ColumnKey = ColumnKey::new("plate");
/// The team column.
pub(crate) const TEAM: ColumnKey = ColumnKey::new("team");
/// The sex column.
pub(crate) const SEX: ColumnKey = ColumnKey::new("sex");
/// The lap column.
pub(crate) const LAP: ColumnKey = ColumnKey::new("lap");
/// The time column.
pub(crate) const TIME: ColumnKey = ColumnKey::new("time");
/// The date column.
pub(crate) const DATE: ColumnKey = ColumnKey::new("date");
/// The kind column.
pub(crate) const KIND: ColumnKey = ColumnKey::new("kind");
/// The count column.
pub(crate) const COUNT: ColumnKey = ColumnKey::new("count");
/// The status column.
pub(crate) const STATUS: ColumnKey = ColumnKey::new("status");
/// The issue column.
pub(crate) const ISSUE: ColumnKey = ColumnKey::new("issue");
/// The action column.
pub(crate) const ACTION: ColumnKey = ColumnKey::new("action");
/// The entry column.
pub(crate) const ENTRY: ColumnKey = ColumnKey::new("entry");
/// The reason column.
pub(crate) const REASON: ColumnKey = ColumnKey::new("reason");
/// The shortcut column.
pub(crate) const SHORTCUT: ColumnKey = ColumnKey::new("shortcut");
/// The place column.
pub(crate) const PLACE: ColumnKey = ColumnKey::new("place");
/// The best-hand column.
pub(crate) const HAND: ColumnKey = ColumnKey::new("hand");
/// The best-five-cards column.
pub(crate) const BEST5: ColumnKey = ColumnKey::new("best5");
/// The total-time column.
pub(crate) const TOTAL: ColumnKey = ColumnKey::new("total");
/// The draw column.
pub(crate) const DRAW: ColumnKey = ColumnKey::new("draw");

/// One row of a dialog table: its accessible label and its cells.
#[derive(Clone, Debug, Default)]
pub(crate) struct TableRow {
    /// The row's label, which also names it to assistive technology.
    pub(crate) label: String,
    /// The row's cells, by column.
    pub(crate) cells: Vec<(ColumnKey, String)>,
    /// The row's cells drawn as a badge, by column.
    pub(crate) badges: Vec<(ColumnKey, BadgeCell)>,
}

/// One cell drawn as a badge in a tone, over its column's text.
#[derive(Clone, Debug)]
pub(crate) struct BadgeCell {
    /// The badge's text.
    pub(crate) text: String,
    /// The badge's tone.
    pub(crate) tone: Tone,
}

/// A table's columns and rows.
#[derive(Clone, Debug, Default)]
pub(crate) struct TableData {
    /// The table's columns: their design widths and weights.
    pub(crate) fit: Vec<FitColumn>,
    /// The table's rows.
    pub(crate) rows: Vec<TableRow>,
}
