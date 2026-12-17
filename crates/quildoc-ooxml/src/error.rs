//! Structured error types for `quildoc-ooxml`.

use std::fmt;

use quildoc_ir::CoreError;

/// Fatal errors produced while reading or writing OOXML packages.
#[derive(Debug)]
pub enum OoxmlError {
    /// Failed to read or decode the underlying ZIP archive.
    Zip(zip::result::ZipError),
    /// Malformed XML encountered in an OOXML part.
    Xml {
        /// Package part path where the XML error occurred.
        part: String,
        /// Underlying `quick-xml` error.
        source: quick_xml::Error,
    },
    /// A configured [`crate::SecurityLimits`] threshold was exceeded.
    SecurityLimitExceeded {
        /// Which limit was breached (e.g. `max_part_bytes`, `max_entries`).
        limit: &'static str,
        /// Human-readable details.
        details: String,
    },
    /// A part path or relationship target is unsafe or malformed (e.g. path traversal).
    InvalidPath {
        /// The offending path or target string.
        path: String,
        /// Human-readable reason.
        reason: String,
    },
    /// A required OOXML part could not be found in the package.
    MissingPart {
        /// Expected part path.
        part: String,
    },
    /// A relationship target or package structure is invalid.
    InvalidPackage(String),
    /// An error from `quildoc-ir`.
    Core(CoreError),
    /// An underlying I/O error.
    Io(std::io::Error),
}

impl fmt::Display for OoxmlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(err) => write!(f, "ZIP archive error: {err}"),
            Self::Xml { part, source } => write!(f, "XML error in '{part}': {source}"),
            Self::SecurityLimitExceeded { limit, details } => {
                write!(f, "security limit '{limit}' exceeded: {details}")
            }
            Self::InvalidPath { path, reason } => {
                write!(f, "invalid OOXML path '{path}': {reason}")
            }
            Self::MissingPart { part } => write!(f, "missing required OOXML part '{part}'"),
            Self::InvalidPackage(msg) => write!(f, "invalid OOXML package: {msg}"),
            Self::Core(err) => write!(f, "core error: {err}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for OoxmlError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Zip(err) => Some(err),
            Self::Xml { source, .. } => Some(source),
            Self::Core(err) => Some(err),
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<zip::result::ZipError> for OoxmlError {
    fn from(value: zip::result::ZipError) -> Self {
        Self::Zip(value)
    }
}

impl From<CoreError> for OoxmlError {
    fn from(value: CoreError) -> Self {
        Self::Core(value)
    }
}

impl From<std::io::Error> for OoxmlError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
