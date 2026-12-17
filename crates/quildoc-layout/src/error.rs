//! Structured error types for `quildoc-layout`.

use std::fmt;

use quildoc_ir::CoreError;

/// Fatal errors produced during font loading or document layout.
#[derive(Debug)]
pub enum LayoutError {
    /// Document failed core structural validation or style resolution.
    Core(CoreError),
    /// Provided font bytes could not be parsed as a valid TrueType/OpenType face.
    InvalidFont {
        /// Identifier or family name supplied by the caller.
        name: String,
        /// Human-readable reason.
        reason: String,
    },
    /// Underlying I/O error (e.g. reading a font file from disk).
    Io(std::io::Error),
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core(err) => write!(f, "document core error: {err}"),
            Self::InvalidFont { name, reason } => write!(f, "invalid font '{name}': {reason}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for LayoutError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(err) => Some(err),
            Self::Io(err) => Some(err),
            Self::InvalidFont { .. } => None,
        }
    }
}

impl From<CoreError> for LayoutError {
    fn from(value: CoreError) -> Self {
        Self::Core(value)
    }
}

impl From<std::io::Error> for LayoutError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
