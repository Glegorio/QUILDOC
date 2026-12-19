//! Structured error types for `quildoc-ir`.

use std::fmt;

use crate::resource::ResourceId;
use crate::style::StyleId;

/// Fatal errors produced by `quildoc-ir` operations and structural validation.
#[derive(Debug)]
pub enum CoreError {
    /// A page setup has non-positive dimensions or margins that exceed page bounds.
    InvalidPageSetup {
        /// Zero-based section index.
        section_index: usize,
        /// Human-readable reason.
        reason: String,
    },
    /// A block or inline element references a [`ResourceId`] not present in [`crate::Resources`].
    MissingResource {
        /// The missing resource identifier.
        resource_id: ResourceId,
        /// Location description within the document.
        location: String,
    },
    /// A block, run, or style references a [`StyleId`] not present in [`crate::Stylesheet`].
    MissingStyle {
        /// The missing style identifier.
        style_id: StyleId,
        /// Location description within the document.
        location: String,
    },
    /// Style inheritance (`based_on`) forms a cycle.
    StyleInheritanceCycle {
        /// The style identifier where the cycle was detected.
        style_id: StyleId,
    },
    /// A table has invalid spans (`0`) or inconsistent structure.
    InvalidTableStructure {
        /// Location description within the document.
        location: String,
        /// Human-readable reason.
        reason: String,
    },
    /// A numeric dimension (such as width, height, or font size) is invalid.
    InvalidDimension {
        /// Location description within the document.
        location: String,
        /// Human-readable reason.
        reason: String,
    },
    /// A color string could not be parsed as hex (`#RGB`, `#RRGGBB`, `#RRGGBBAA`) or CSS name.
    InvalidColor(String),
    /// An image could not be identified as a supported format (`PNG`, `JPEG`, `WebP`, or `SVG`).
    UnsupportedImageFormat(String),
    /// Template rendering data could not be converted into a [`crate::TemplateContext`].
    TemplateData(String),
    /// JSON serialization or deserialization failed.
    Serialization(String),
    /// An underlying I/O error occurred.
    Io(std::io::Error),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPageSetup {
                section_index,
                reason,
            } => write!(f, "invalid page setup in section {section_index}: {reason}"),
            Self::MissingResource {
                resource_id,
                location,
            } => write!(f, "missing resource {resource_id} referenced at {location}"),
            Self::MissingStyle { style_id, location } => {
                write!(f, "missing style '{style_id}' referenced at {location}")
            }
            Self::StyleInheritanceCycle { style_id } => {
                write!(f, "style inheritance cycle detected at '{style_id}'")
            }
            Self::InvalidTableStructure { location, reason } => {
                write!(f, "invalid table structure at {location}: {reason}")
            }
            Self::InvalidDimension { location, reason } => {
                write!(f, "invalid dimension at {location}: {reason}")
            }
            Self::InvalidColor(raw) => write!(
                f,
                "invalid color '{raw}': expected hex (#RGB, #RRGGBB, #RRGGBBAA) or a CSS color name"
            ),
            Self::UnsupportedImageFormat(reason) => write!(
                f,
                "unsupported image format ({reason}); supported formats: PNG, JPEG, WebP, SVG"
            ),
            Self::TemplateData(reason) => write!(f, "invalid template data: {reason}"),
            Self::Serialization(reason) => write!(f, "serialization error: {reason}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for CoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for CoreError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
