//! Non-fatal diagnostics reported during reading, manipulation, layout, and export.
//!
//! Fatal errors are returned via `Result<_, E>`, whereas unsupported features,
//! font fallbacks, or partially preserved elements are recorded in [`Diagnostics`].

use std::fmt;

/// Severity level of a non-fatal diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum DiagnosticLevel {
    /// Informational notice (e.g. a benign normalization).
    Info,
    /// Warning about a limitation, fallback, or unsupported feature.
    Warning,
}

/// Categorized diagnostic codes covering common document processing limitations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum DiagnosticCode {
    /// An OOXML element is outside the supported subset.
    UnsupportedOoxmlElement,
    /// A requested font family or style could not be found.
    MissingFont,
    /// A fallback font was substituted for a missing font.
    FontSubstituted,
    /// An image format or feature is not supported.
    UnsupportedImage,
    /// A style property was ignored.
    IgnoredStyleProperty,
    /// A spreadsheet formula has no cached value available.
    UncachedFormula,
    /// Content was only partially preserved.
    PartiallyPreservedContent,
    /// A document feature cannot be represented in the PDF backend.
    UnsupportedPdfFeature,
}

/// A single non-fatal diagnostic entry.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Diagnostic {
    /// Severity level.
    pub level: DiagnosticLevel,
    /// Machine-readable diagnostic category.
    pub code: DiagnosticCode,
    /// Human-readable description of the issue.
    pub message: String,
    /// Optional location within the document or source package.
    pub location: Option<String>,
}

impl Diagnostic {
    /// Creates a warning diagnostic.
    pub fn warning(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            level: DiagnosticLevel::Warning,
            code,
            message: message.into(),
            location: None,
        }
    }

    /// Creates an informational diagnostic.
    pub fn info(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            level: DiagnosticLevel::Info,
            code,
            message: message.into(),
            location: None,
        }
    }

    /// Attaches a location context to this diagnostic.
    pub fn with_location(mut self, location: impl Into<String>) -> Self {
        self.location = Some(location.into());
        self
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level = match self.level {
            DiagnosticLevel::Info => "info",
            DiagnosticLevel::Warning => "warning",
        };
        if let Some(location) = &self.location {
            write!(
                f,
                "[{level}][{:?}] ({location}): {}",
                self.code, self.message
            )
        } else {
            write!(f, "[{level}][{:?}]: {}", self.code, self.message)
        }
    }
}

/// Ordered collection of non-fatal [`Diagnostic`] entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Diagnostics {
    entries: Vec<Diagnostic>,
}

impl Diagnostics {
    /// Creates an empty diagnostics collector.
    pub const fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Appends a diagnostic entry.
    pub fn push(&mut self, diagnostic: Diagnostic) {
        self.entries.push(diagnostic);
    }

    /// Appends a warning diagnostic.
    pub fn warn(&mut self, code: DiagnosticCode, message: impl Into<String>) {
        self.entries.push(Diagnostic::warning(code, message));
    }

    /// Appends an informational diagnostic.
    pub fn info(&mut self, code: DiagnosticCode, message: impl Into<String>) {
        self.entries.push(Diagnostic::info(code, message));
    }

    /// Merges all entries from another [`Diagnostics`] collector.
    pub fn extend(&mut self, other: Self) {
        self.entries.extend(other.entries);
    }

    /// Returns all recorded diagnostics as a slice.
    pub fn as_slice(&self) -> &[Diagnostic] {
        &self.entries
    }

    /// Returns an iterator over recorded diagnostics.
    pub fn iter(&self) -> std::slice::Iter<'_, Diagnostic> {
        self.entries.iter()
    }

    /// Returns `true` if no diagnostics were recorded.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the number of recorded diagnostics.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if at least one warning diagnostic was recorded.
    pub fn has_warnings(&self) -> bool {
        self.entries
            .iter()
            .any(|d| d.level == DiagnosticLevel::Warning)
    }
}

impl IntoIterator for Diagnostics {
    type Item = Diagnostic;
    type IntoIter = std::vec::IntoIter<Diagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.entries.into_iter()
    }
}

impl<'a> IntoIterator for &'a Diagnostics {
    type Item = &'a Diagnostic;
    type IntoIter = std::slice::Iter<'a, Diagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
