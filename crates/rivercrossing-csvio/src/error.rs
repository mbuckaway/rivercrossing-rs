// SPDX-License-Identifier: GPL-3.0-only

//! The error type of the CSV import and export crate.

use rivercrossing_roster::error::RosterError;
use rivercrossing_standings::StandingsError;

/// A CSV import or export refusal.
///
/// Each stage of the pipeline names itself, so an operator reads where the
/// import or the export stopped. A wrapped roster or standings refusal keeps
/// that crate's own sentence as the display text.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CsvIoError {
    /// A filesystem read or write failed.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// The payload is not valid `UTF-8`.
    #[error("csv data is not valid utf-8")]
    NotUtf8,
    /// A CSV file is larger than the preview reads.
    #[error("the file is {size} bytes, larger than the {limit}-byte preview limit")]
    TooLarge {
        /// The file's size in bytes.
        size: u64,
        /// The largest file the preview accepts.
        limit: u64,
    },
    /// The CSV reader rejected a record.
    #[error("{message}")]
    Malformed {
        /// The reader's sentence, prefixed with the stage.
        message: String,
    },
    /// The preview holds blocking conflicts.
    #[error("import has {count} blocking conflicts")]
    ConflictsPresent {
        /// The number of blocking conflicts.
        count: usize,
    },
    /// The committed preview no longer matches the roster.
    #[error("the preview is stale; preview the file again")]
    StalePreview,
    /// A standings export ran before the ride finished.
    #[error("the ride is not finished (status: {status})")]
    NotFinished {
        /// The ride's current status.
        status: String,
    },
    /// The standings hold no row for an entry.
    #[error("no standings row for plate '{plate}'")]
    MissingStandings {
        /// The plate that the standings do not hold.
        plate: String,
    },
    /// A committed solo entry holds no rider.
    #[error("solo entry '{plate}' has no rider")]
    RiderlessSolo {
        /// The plate of the entry that holds no rider.
        plate: String,
    },
    /// The roster refused a mutation.
    #[error(transparent)]
    Roster(#[from] RosterError),
    /// The standings refused a lookup.
    #[error(transparent)]
    Standings(#[from] StandingsError),
}

#[cfg(test)]
mod tests;
