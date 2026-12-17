//! Format-agnostic I/O contracts for reading and writing [`Document`] instances.
//!
//! These traits intentionally depend only on [`std::io::Read`] and
//! [`std::io::Write`]. Parsers or writers that require random access (`Seek`)
//! expose that requirement on their concrete APIs rather than imposing it
//! universally.

use std::io::{Read, Write};

use crate::diagnostic::Diagnostics;
use crate::ir::Document;

/// Output of a document read operation paired with non-fatal [`Diagnostics`].
#[derive(Debug, Clone, PartialEq)]
pub struct ReadOutput {
    /// The parsed [`Document`].
    pub document: Document,
    /// Non-fatal diagnostics collected during reading.
    pub diagnostics: Diagnostics,
}

impl ReadOutput {
    /// Consumes this output and returns the parsed [`Document`].
    pub fn into_document(self) -> Document {
        self.document
    }

    /// Consumes this output and returns `(document, diagnostics)`.
    pub fn into_parts(self) -> (Document, Diagnostics) {
        (self.document, self.diagnostics)
    }
}

/// Contract for sequential document readers.
pub trait DocumentReader {
    /// Concrete error type returned when reading fails fatally.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Reads a [`Document`] from a sequential byte stream.
    ///
    /// # Errors
    ///
    /// Returns [`Self::Error`] if the underlying stream fails to read, the
    /// input format is malformed, or a configured security limit is exceeded.
    fn read<R: Read>(reader: R) -> Result<ReadOutput, Self::Error>;
}

/// Contract for sequential document writers.
pub trait DocumentWriter {
    /// Concrete error type returned when writing fails fatally.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Serializes a [`Document`] into a sequential byte stream, returning any
    /// non-fatal [`Diagnostics`] emitted during export.
    ///
    /// # Errors
    ///
    /// Returns [`Self::Error`] if the document fails structural validation or
    /// writing to `writer` fails.
    fn write<W: Write>(document: &Document, writer: W) -> Result<Diagnostics, Self::Error>;
}
