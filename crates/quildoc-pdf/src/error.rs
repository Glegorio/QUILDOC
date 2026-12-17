//! Structured error types for `quildoc-pdf`.

use std::fmt;

use quildoc_layout::LayoutError;

/// Fatal errors produced during PDF emission.
#[derive(Debug)]
pub enum PdfError {
    /// Layout or document validation failed before PDF emission.
    Layout(LayoutError),
    /// An embedded image could not be decoded or exceeded safety limits.
    InvalidImage {
        /// Human-readable reason.
        reason: String,
    },
    /// Underlying I/O error (e.g. saving PDF to disk).
    Io(std::io::Error),
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout(err) => write!(f, "layout error: {err}"),
            Self::InvalidImage { reason } => write!(f, "invalid image for PDF embedding: {reason}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for PdfError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Layout(err) => Some(err),
            Self::Io(err) => Some(err),
            Self::InvalidImage { .. } => None,
        }
    }
}

impl From<LayoutError> for PdfError {
    fn from(value: LayoutError) -> Self {
        Self::Layout(value)
    }
}

impl From<std::io::Error> for PdfError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
