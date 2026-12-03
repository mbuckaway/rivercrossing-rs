// SPDX-License-Identifier: GPL-3.0-only

//! The CSV wire layer: read bytes into records and write records to bytes.
//!
//! The reader and the writer reproduce the Python `csv` module's `excel`
//! dialect: CRLF terminators on write, the formula guard on every cell, and no
//! automatic type conversion.

use std::borrow::Cow;

use crate::error::CsvIoError;

/// The `UTF-8` byte-order mark that a spreadsheet may put before the header.
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";

/// The largest field, in bytes, that the reader accepts.
pub(crate) const MAX_FIELD_BYTES: usize = 131_072;

/// The refusal of an oversized field.
const FIELD_TOO_LARGE: &str = "malformed CSV data: field too large";

/// The characters that a spreadsheet reads as the start of a formula.
const FORMULA_LEADERS: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

/// One CSV record and the one-based file line where it starts.
///
/// A quoted cell may hold a newline, so the line is the record's own start
/// line and not its record index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WireRecord {
    /// The one-based file line where the record starts.
    pub(crate) line: usize,
    /// The record's fields, in column order.
    pub(crate) fields: csv::StringRecord,
}

/// Read every record of a CSV payload.
///
/// A leading `UTF-8` byte-order mark is removed first. A blank line carries no
/// record, so the reader drops it, which matches the import's skip of a
/// name-less row.
///
/// # Errors
///
/// Return [`CsvIoError::NotUtf8`] when the payload is not valid `UTF-8`, and
/// [`CsvIoError::Malformed`] when a field holds more than [`MAX_FIELD_BYTES`]
/// bytes or the reader reports a failure.
pub(crate) fn read_records(bytes: &[u8]) -> Result<Vec<WireRecord>, CsvIoError> {
    let payload = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
    std::str::from_utf8(payload).map_err(|_| CsvIoError::NotUtf8)?;
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(payload);
    let mut scanner = LineScanner::new(payload);
    let mut records = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record.map_err(|error| malformed(&error))?;
        ensure_fields_fit(&record)?;
        records.push(WireRecord {
            line: scanner.line_for(record.position(), index),
            fields: record,
        });
    }
    Ok(records)
}

/// Counts a payload's line breaks once while the reader walks its records.
///
/// The scanner resumes where the previous record stopped, so a whole payload
/// is counted once rather than once per record. The byte range it counts is
/// the same inclusive prefix that a prefix scan would count, so a record's
/// reported line is unchanged.
#[derive(Debug)]
struct LineScanner<'a> {
    /// The payload whose line breaks are counted.
    payload: &'a [u8],
    /// The payload offset just past the last scanned byte.
    scanned: usize,
    /// The line breaks counted before [`Self::scanned`].
    breaks: usize,
}

impl<'a> LineScanner<'a> {
    /// Build a scanner for *payload*.
    fn new(payload: &'a [u8]) -> Self {
        Self {
            payload,
            scanned: 0,
            breaks: 0,
        }
    }

    /// Return the one-based file line where the record at *position* starts.
    ///
    /// A record that reports no position, a position behind the scanned
    /// cursor, or a position past the payload falls back to its one-based
    /// index.
    fn line_for(&mut self, position: Option<&csv::Position>, index: usize) -> usize {
        let Some(end) = position
            .and_then(|position| usize::try_from(position.byte()).ok())
            .filter(|end| *end >= self.scanned)
        else {
            return index.saturating_add(1);
        };
        let Some(slice) = self.payload.get(self.scanned..=end) else {
            return index.saturating_add(1);
        };
        self.breaks = self.breaks.saturating_add(count_line_breaks(slice));
        self.scanned = end.saturating_add(1);
        self.breaks.saturating_add(1)
    }
}

/// Return the number of line breaks in *bytes*.
///
/// A `\n` counts once, including the `\n` of a CRLF pair. A lone `\r` counts
/// once too, because a prefix can end between the two bytes of a CRLF pair.
fn count_line_breaks(bytes: &[u8]) -> usize {
    let mut breaks = 0;
    for (index, byte) in bytes.iter().enumerate() {
        match byte {
            b'\n' => breaks += 1,
            b'\r' if bytes.get(index.saturating_add(1)) != Some(&b'\n') => breaks += 1,
            _ => {}
        }
    }
    breaks
}

/// Write records as CRLF-terminated CSV bytes.
///
/// Every cell passes the formula guard, including a header cell, so a
/// spreadsheet never runs a cell that starts with a formula leader. A record
/// whose cells all pass the guard is written straight from the caller's
/// strings, so an unguarded export copies no cell.
///
/// # Errors
///
/// Return [`CsvIoError::Malformed`] when the writer refuses a record.
pub(crate) fn write_records(records: &[Vec<String>]) -> Result<Vec<u8>, CsvIoError> {
    let mut writer = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .quote_style(csv::QuoteStyle::Necessary)
        .from_writer(Vec::new());
    for record in records {
        if record.iter().any(|cell| needs_formula_guard(cell)) {
            let guarded: Vec<Cow<'_, str>> =
                record.iter().map(|cell| neutralise_formula(cell)).collect();
            writer
                .write_record(guarded.iter().map(|cell| &**cell))
                .map_err(|error| malformed(&error))?;
        } else {
            writer
                .write_record(record)
                .map_err(|error| malformed(&error))?;
        }
    }
    writer.into_inner().map_err(|error| CsvIoError::Malformed {
        message: format!("malformed CSV data: {}", error.error()),
    })
}

/// Return *cell* with the formula guard applied.
///
/// A cell that starts with a formula leader gets a leading apostrophe, so a
/// spreadsheet reads it as text. A cell without a leader is returned borrowed,
/// so the guard copies only the cells it changes. A leading space is not
/// neutralised, because the guard prefixes and never strips.
#[must_use]
pub(crate) fn neutralise_formula(cell: &str) -> Cow<'_, str> {
    if needs_formula_guard(cell) {
        return Cow::Owned(format!("'{cell}"));
    }
    Cow::Borrowed(cell)
}

/// Return whether *cell* starts with a formula leader.
fn needs_formula_guard(cell: &str) -> bool {
    cell.starts_with(FORMULA_LEADERS)
}

/// Return the malformed-payload error for a CSV reader or writer failure.
fn malformed(error: &csv::Error) -> CsvIoError {
    CsvIoError::Malformed {
        message: format!("malformed CSV data: {error}"),
    }
}

/// Return an error when any field of *record* is too large.
fn ensure_fields_fit(record: &csv::StringRecord) -> Result<(), CsvIoError> {
    if record.iter().any(|field| field.len() > MAX_FIELD_BYTES) {
        return Err(CsvIoError::Malformed {
            message: FIELD_TOO_LARGE.to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
