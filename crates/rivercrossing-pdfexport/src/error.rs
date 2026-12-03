// SPDX-License-Identifier: GPL-3.0-only

//! The PDF exporter's error type.

use rivercrossing_htmlexport::error::ExportError;
use thiserror::Error;

/// One failure the PDF exporter reports.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum PdfError {
    /// The organizer logo is not a PNG.
    #[error("logo: {0}")]
    Logo(String),
    /// The payload stage refused the export input.
    ///
    /// The variant keeps the exporter's own error, so a caller can tell a
    /// non-numeric plate from an unnameable hand or a template failure.
    #[error(transparent)]
    Export(#[from] ExportError),
    /// The page model cannot place the content.
    #[error("layout: {0}")]
    Layout(String),
    /// The document's creation year is not representable.
    #[error("metadata: {0}")]
    Metadata(String),
    /// The document could not be written.
    #[error("write: {0}")]
    Write(String),
    /// A filesystem operation failed.
    ///
    /// The cause is rendered through `Display`, so `source()` is `None` and a
    /// chain walker never prints the io message twice.
    #[error("io: {0}")]
    Io(std::io::Error),
}

impl From<std::io::Error> for PdfError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(test)]
mod tests;
