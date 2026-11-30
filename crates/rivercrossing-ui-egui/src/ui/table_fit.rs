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
    /// A column with *default* points; its cells are plain content and it takes no slack until
    /// [`FitColumn::weight`] names a share.
    pub(crate) fn new(key: ColumnKey, header: &'static str, default: f32) -> Self {
        Self {
            key,
            header,
            default,
            weight: 0.0,
            numeric: false,
        }
    }

    /// The column takes *weight*'s share of the slack. Zero means the column is not elastic.
    #[must_use]
    pub(crate) fn weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// The column's cells are numbers.
    #[must_use]
    pub(crate) fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }
}

/// The inputs of one table's fit: the room, the columns, the stored widths and the column minimums.
pub(crate) struct FitRequest<'a> {
    /// The table's room, in points.
    pub(crate) room: f32,
    /// The table's columns.
    pub(crate) columns: &'a [FitColumn],
    /// The widths the user dragged, keyed by column; `None` before any drag.
    pub(crate) stored: Option<&'a Widths>,
    /// The column minimums, by key.
    pub(crate) mins: &'a [(ColumnKey, f32)],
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

/// Return the stored width of *key*, or `None` when the user has not dragged it.
fn stored_width(stored: Option<&Widths>, key: &ColumnKey) -> Option<f32> {
    stored.and_then(|widths| widths.get(key)).copied()
}

/// Return each column's width for the request's room.
///
/// A column starts at its default or its stored width, floored at its minimum. The slack fills the
/// elastic columns: by weight, or equally when every elastic column carries a stored width. When
/// the columns do not fit, the elastic columns without a stored width shrink first; if they cannot
/// give enough, every column returns to its minimum and the table scrolls sideways.
pub(crate) fn fitted_widths(request: &FitRequest<'_>) -> Vec<f32> {
    let floors: Vec<f32> = request
        .columns
        .iter()
        .map(|column| min_of(request.mins, &column.key))
        .collect();
    let mut widths: Vec<f32> = request
        .columns
        .iter()
        .zip(&floors)
        .map(
            |(column, floor)| match stored_width(request.stored, &column.key) {
                Some(width) => clamped(width, *floor),
                None => column.default.max(*floor),
            },
        )
        .collect();
    let used: f32 = widths.iter().sum();
    let slack = request.room - used;
    {
        let mut share = Share {
            widths: &mut widths,
            columns: request.columns,
            stored: request.stored,
        };
        if slack > TOLERANCE {
            grow(&mut share, slack);
        } else if slack < -TOLERANCE && !shrink(&mut share, &floors, -slack) {
            return floors;
        }
    }
    widths
}

/// Return the table's specs and minimums for the room at *ui*'s call site.
pub(crate) fn fitted_specs(
    ui: &Ui,
    columns: &[FitColumn],
    stored: Option<&Widths>,
) -> (Vec<ColumnSpec>, Vec<(ColumnKey, f32)>) {
    let mins: Vec<(ColumnKey, f32)> = columns
        .iter()
        .map(|column| (column.key.clone(), title_min(ui, column.header)))
        .collect();
    let widths = fitted_widths(&FitRequest {
        room: ui.available_width(),
        columns,
        stored,
        mins: &mins,
    });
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

/// One table's fit at its call site: its id, its columns and how it builds its table from the
/// specs.
pub(crate) struct TableFit<'a, F> {
    /// The table's id, the key its stored widths are filed under.
    pub(crate) table: &'static str,
    /// The table's columns.
    pub(crate) columns: &'a [FitColumn],
    /// Build the table from *ui* and its specs, and return its resize events.
    pub(crate) show: F,
}

/// Fit *fit*'s columns to the call site's room, show the table, then store the resize events.
pub(crate) fn fitted_table<F>(ui: &mut Ui, state: &mut AppState, fit: TableFit<'_, F>)
where
    F: FnOnce(&mut Ui, Vec<ColumnSpec>) -> Vec<CollectionEvent<usize, RowEvent>>,
{
    let (specs, mins) = fitted_specs(ui, fit.columns, state.column_widths.get(fit.table));
    let events = (fit.show)(ui, specs);
    store_resizes(
        state,
        &Resizes {
            table: fit.table,
            mins: &mins,
            events: &events,
        },
    );
}

/// The resize events a table reported, with the table id and the column minimums that clamp them.
pub(crate) struct Resizes<'a> {
    /// The table the events belong to.
    pub(crate) table: &'static str,
    /// The column minimums, by key.
    pub(crate) mins: &'a [(ColumnKey, f32)],
    /// The table's collection events.
    pub(crate) events: &'a [CollectionEvent<usize, RowEvent>],
}

/// Store each resize event under its table, clamped to its column's minimum.
pub(crate) fn store_resizes(state: &mut AppState, resizes: &Resizes<'_>) {
    for event in resizes.events {
        if let CollectionEvent::Column(ColumnEvent::Resized { key, width }) = event {
            state.resized(
                resizes.table,
                key.clone(),
                *width,
                min_of(resizes.mins, key),
            );
        }
    }
}

/// The widths being shared out, with the columns and stored set that decide each one's share.
struct Share<'a, 'w> {
    widths: &'w mut [f32],
    columns: &'a [FitColumn],
    stored: Option<&'a Widths>,
}

/// Add *slack* to *share*'s elastic columns.
fn grow(share: &mut Share<'_, '_>, slack: f32) {
    let mut free: Vec<usize> = Vec::new();
    let mut elastic: Vec<usize> = Vec::new();
    for (index, column) in share.columns.iter().enumerate() {
        if column.weight <= 0.0 {
            continue;
        }
        elastic.push(index);
        if stored_width(share.stored, &column.key).is_none() {
            free.push(index);
        }
    }
    if free.is_empty() {
        share_equally(share, &elastic, slack);
        return;
    }
    share_by_weight(share, &free, slack);
}

/// Share *slack* equally among *share*'s *indices*.
fn share_equally(share: &mut Share<'_, '_>, indices: &[usize], slack: f32) {
    if indices.is_empty() {
        return;
    }
    // A table cannot hold 65536 columns; the clamp keeps the divisor at one rather than inventing
    // a 65535 placeholder.
    let count = f32::from(u16::try_from(indices.len()).unwrap_or_default()).max(1.0);
    let portion = slack / count;
    for index in indices {
        if let Some(width) = share.widths.get_mut(*index) {
            *width += portion;
        }
    }
}

/// Share *slack* among *share*'s *indices* by each column's weight.
fn share_by_weight(share: &mut Share<'_, '_>, indices: &[usize], slack: f32) {
    let total: f32 = indices
        .iter()
        .filter_map(|index| share.columns.get(*index))
        .map(|column| column.weight)
        .sum();
    if total <= 0.0 {
        return;
    }
    for index in indices {
        let Some(column) = share.columns.get(*index) else {
            continue;
        };
        if let Some(width) = share.widths.get_mut(*index) {
            *width += slack * column.weight / total;
        }
    }
}

/// Remove *deficit* from *share*'s elastic columns that carry no stored width, down to their floors.
///
/// Return whether the columns took the whole deficit.
fn shrink(share: &mut Share<'_, '_>, floors: &[f32], mut deficit: f32) -> bool {
    let stored = share.stored;
    let mut active: Vec<usize> = share
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| column.weight > 0.0 && stored_width(stored, &column.key).is_none())
        .map(|(index, _)| index)
        .collect();
    while deficit > TOLERANCE && !active.is_empty() {
        let total: f32 = active
            .iter()
            .filter_map(|index| share.columns.get(*index))
            .map(|column| column.weight)
            .sum();
        if total <= 0.0 {
            return false;
        }
        let mut removed = 0.0;
        let mut remaining: Vec<usize> = Vec::new();
        for index in active {
            let Some(column) = share.columns.get(index) else {
                continue;
            };
            let Some(width) = share.widths.get_mut(index) else {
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
