// SPDX-License-Identifier: GPL-3.0-only

//! The table column fitter: the widths that fill a table's room without eliding a header.
//!
//! Craft never writes a `Fixed` column's width when the user drags its edge: it reports
//! `ColumnEvent::Resized` and leaves the width to the app. So the app owns each table's widths,
//! keyed by column, and rebuilds the specs every frame from this module's fit.

use std::collections::HashMap;

use craft::behavior::{ColumnKey, ColumnWidth};
use craft::egui::{Color32, FontId, Ui};
use craft::theme::TypeRole;
use craft::ui::contract::{CollectionEvent, ColumnEvent, ColumnSpec};
use craft::ui::list::RowEvent;
use craft::ui::runtime::env::Env;

use crate::ui::state::AppState;

#[cfg(test)]
mod tests;

/// The width of each column of one table, by column key. It keeps a hidden column's width too, so
/// turning the column back on restores it.
pub(crate) type Widths = HashMap<ColumnKey, f32>;

/// The slack below this many points counts as zero.
const TOLERANCE: f32 = 0.001;

/// One column's fit input: its design width and the weight of its share of the slack.
#[derive(Clone, Debug)]
pub(crate) struct FitColumn {
    /// The column's stable key.
    pub(crate) key: ColumnKey,
    /// The header text. Its measured width is the column's floor, so the header never elides.
    pub(crate) header: &'static str,
    /// The width the design pins before any slack is shared.
    pub(crate) default: f32,
    /// The share of the slack the column takes. Zero means the column is not elastic.
    pub(crate) weight: f32,
    /// The cells are numbers: end-aligned tabular figures.
    pub(crate) numeric: bool,
}

impl FitColumn {
    /// A column with *default* points and *weight*; the cells are plain content.
    #[expect(
        clippy::too_many_arguments,
        reason = "the constructor names the key, header, design width and weight in one call"
    )]
    pub(crate) fn new(key: ColumnKey, header: &'static str, default: f32, weight: f32) -> Self {
        Self {
            key,
            header,
            default,
            weight,
            numeric: false,
        }
    }

    /// The column's cells are numbers.
    #[must_use]
    pub(crate) fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }
}

/// Return the least width a header label of *`text_width`* needs: the text and its two insets.
pub(crate) fn label_min(text_width: f32, inset: f32) -> f32 {
    text_width + 2.0 * inset
}

/// Return the least width the header *text* needs before craft elides it.
pub(crate) fn title_min(ui: &Ui, text: &str) -> f32 {
    let env = Env::of(ui);
    let size = env.tokens.typography.get(TypeRole::Label).size;
    let painter = ui.painter();
    let laid = painter.layout_no_wrap(
        text.to_owned(),
        FontId::proportional(size),
        Color32::PLACEHOLDER,
    );
    label_min(laid.size().x, env.tokens.space.gap.inline)
}

/// Return *width* raised to *min*.
pub(crate) fn clamped(width: f32, min: f32) -> f32 {
    width.max(min)
}

/// Return the minimum of *key*, or zero when the caller lists none.
pub(crate) fn min_of(mins: &[(ColumnKey, f32)], key: &ColumnKey) -> f32 {
    mins.iter()
        .find(|(held, _)| held == key)
        .map_or(0.0, |(_, min)| *min)
}

/// Return each column's width for a table *room* points wide.
///
/// A column starts at its default or its stored width, floored at its minimum. The slack fills the
/// elastic columns: by weight, or equally when every elastic column carries a stored width. When
/// the columns do not fit, the elastic columns without a stored width shrink first; if they cannot
/// give enough, every column returns to its minimum and the table scrolls sideways.
#[expect(
    clippy::too_many_arguments,
    reason = "the fit takes the room, the columns, the stored widths and the minimums"
)]
pub(crate) fn fitted_widths(
    room: f32,
    columns: &[FitColumn],
    stored: &Widths,
    mins: &[(ColumnKey, f32)],
) -> Vec<f32> {
    let floors: Vec<f32> = columns
        .iter()
        .map(|column| min_of(mins, &column.key))
        .collect();
    let mut widths: Vec<f32> = columns
        .iter()
        .zip(&floors)
        .map(|(column, floor)| match stored.get(&column.key) {
            Some(width) => clamped(*width, *floor),
            None => column.default.max(*floor),
        })
        .collect();
    let used: f32 = widths.iter().sum();
    let slack = room - used;
    if slack > TOLERANCE {
        grow(&mut widths, columns, stored, slack);
    } else if slack < -TOLERANCE && !shrink(&mut widths, columns, stored, &floors, -slack) {
        return floors;
    }
    widths
}

/// Return the table's specs and minimums for *room*, from the columns and the stored widths.
#[expect(
    clippy::too_many_arguments,
    reason = "the specs need the painter's Ui, the room, the columns and the stored widths"
)]
pub(crate) fn fitted_specs(
    ui: &Ui,
    room: f32,
    columns: &[FitColumn],
    stored: &Widths,
) -> (Vec<ColumnSpec>, Vec<(ColumnKey, f32)>) {
    let mins: Vec<(ColumnKey, f32)> = columns
        .iter()
        .map(|column| (column.key.clone(), title_min(ui, column.header)))
        .collect();
    let widths = fitted_widths(room, columns, stored, &mins);
    let specs = columns
        .iter()
        .zip(widths)
        .map(|(column, width)| {
            let spec =
                ColumnSpec::new(column.key.clone(), column.header, ColumnWidth::Fixed(width))
                    .resizable();
            if column.numeric { spec.numeric() } else { spec }
        })
        .collect();
    (specs, mins)
}

/// Store each resize event in *state* under *table*, clamped to its column's minimum.
#[expect(
    clippy::too_many_arguments,
    reason = "the store takes the state, the table id, the events and the minimums"
)]
pub(crate) fn store_resizes(
    state: &mut AppState,
    table: &'static str,
    events: &[CollectionEvent<usize, RowEvent>],
    mins: &[(ColumnKey, f32)],
) {
    for event in events {
        if let CollectionEvent::Column(ColumnEvent::Resized { key, width }) = event {
            state.resized(table, key.clone(), *width, min_of(mins, key));
        }
    }
}

/// Add *slack* to the elastic columns.
#[expect(
    clippy::too_many_arguments,
    reason = "the grow reads the widths, the columns, the stored set and the slack"
)]
fn grow(widths: &mut [f32], columns: &[FitColumn], stored: &Widths, slack: f32) {
    let mut free: Vec<usize> = Vec::new();
    let mut elastic: Vec<usize> = Vec::new();
    for (index, column) in columns.iter().enumerate() {
        if column.weight <= 0.0 {
            continue;
        }
        elastic.push(index);
        if !stored.contains_key(&column.key) {
            free.push(index);
        }
    }
    if free.is_empty() {
        share_equally(widths, &elastic, slack);
        return;
    }
    share_by_weight(widths, columns, &free, slack);
}

/// Share *slack* equally among *indices*.
fn share_equally(widths: &mut [f32], indices: &[usize], slack: f32) {
    if indices.is_empty() {
        return;
    }
    let count = u16::try_from(indices.len()).unwrap_or(u16::MAX);
    let share = slack / f32::from(count);
    for index in indices {
        if let Some(width) = widths.get_mut(*index) {
            *width += share;
        }
    }
}

/// Share *slack* among *indices* by each column's weight.
#[expect(
    clippy::too_many_arguments,
    reason = "the share reads the widths, the columns, the recipient indices and the slack"
)]
fn share_by_weight(widths: &mut [f32], columns: &[FitColumn], indices: &[usize], slack: f32) {
    let total: f32 = indices
        .iter()
        .filter_map(|index| columns.get(*index))
        .map(|column| column.weight)
        .sum();
    if total <= 0.0 {
        return;
    }
    for index in indices {
        let Some(column) = columns.get(*index) else {
            continue;
        };
        if let Some(width) = widths.get_mut(*index) {
            *width += slack * column.weight / total;
        }
    }
}

/// Remove *deficit* from the elastic columns that carry no stored width, down to their floors.
///
/// Return whether the columns took the whole deficit.
#[expect(
    clippy::too_many_arguments,
    reason = "the shrink carries the widths, the columns, the stored set, the floors and the deficit"
)]
fn shrink(
    widths: &mut [f32],
    columns: &[FitColumn],
    stored: &Widths,
    floors: &[f32],
    mut deficit: f32,
) -> bool {
    let mut active: Vec<usize> = columns
        .iter()
        .enumerate()
        .filter(|(_, column)| column.weight > 0.0 && !stored.contains_key(&column.key))
        .map(|(index, _)| index)
        .collect();
    while deficit > TOLERANCE && !active.is_empty() {
        let total: f32 = active
            .iter()
            .filter_map(|index| columns.get(*index))
            .map(|column| column.weight)
            .sum();
        if total <= 0.0 {
            return false;
        }
        let mut removed = 0.0;
        let mut remaining: Vec<usize> = Vec::new();
        for index in active {
            let Some(column) = columns.get(index) else {
                continue;
            };
            let Some(width) = widths.get_mut(index) else {
                continue;
            };
            let floor = floors.get(index).copied().unwrap_or(0.0);
            let capacity = (*width - floor).max(0.0);
            let take = (deficit * column.weight / total).min(capacity);
            *width -= take;
            removed += take;
            if capacity - take > TOLERANCE {
                remaining.push(index);
            }
        }
        if removed <= TOLERANCE {
            return false;
        }
        deficit -= removed;
        active = remaining;
    }
    deficit <= TOLERANCE
}
