//! Unified, didactic error type for the top-level `quildoc` facade (`open`, `save`).

use std::fmt;

/// Unified error returned by high-level `quildoc` facade helpers such as
/// [`crate::open`] and [`crate::save`].
///
/// Every variant reports *what* failed, *where*, and *how to fix it*.
#[derive(Debug)]
pub enum QuildocError {
    /// Error originating from `quildoc-ir` (validation, template data, JSON, images).
    Core(quildoc_ir::CoreError),
    /// Error originating from `quildoc-ooxml` (DOCX or XLSX reading/writing).
    #[cfg(any(feature = "docx", feature = "xlsx"))]
    Ooxml(quildoc_ooxml::OoxmlError),
    /// Error originating from `quildoc-layout`.
    #[cfg(feature = "pdf")]
    Layout(quildoc_layout::LayoutError),
    /// Error originating from `quildoc-pdf`.
    #[cfg(feature = "pdf")]
    Pdf(quildoc_pdf::PdfError),
    /// Underlying filesystem I/O error with the target path for easier debugging.
    Io {
        /// File path involved in the operation.
        path: String,
        /// Underlying OS error.
        source: std::io::Error,
    },
    /// File extension is missing or unsupported by [`crate::open`] / [`crate::save`].
    UnsupportedExtension {
        /// Target file path.
        path: String,
        /// Observed extension (empty if none).
        extension: String,
        /// Actionable guidance listing supported formats.
        hint: String,
    },
    /// Operation requires a Cargo feature flag that is not enabled in `Cargo.toml`.
    FeatureDisabled {
        /// Cargo feature name required (e.g. `"docx"`, `"pdf"`, `"serde"`).
        feature: &'static str,
        /// Target file path or operation.
        context: String,
    },
}

impl fmt::Display for QuildocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Core(err) => write!(f, "{err}"),
            #[cfg(any(feature = "docx", feature = "xlsx"))]
            Self::Ooxml(err) => write!(f, "{err}"),
            #[cfg(feature = "pdf")]
            Self::Layout(err) => write!(f, "{err}"),
            #[cfg(feature = "pdf")]
            Self::Pdf(err) => write!(f, "{err}"),
            Self::Io { path, source } => write!(f, "I/O error on '{path}': {source}"),
            Self::UnsupportedExtension {
                path,
                extension,
                hint,
            } => {
                if extension.is_empty() {
                    write!(f, "file '{path}' has no extension; {hint}")
                } else {
                    write!(
                        f,
                        "unsupported extension '.{extension}' on '{path}'; {hint}"
                    )
                }
            }
            Self::FeatureDisabled { feature, context } => write!(
                f,
                "cannot handle '{context}' because Cargo feature '{feature}' is disabled; \
                 enable it in Cargo.toml: quildoc = {{ features = [\"{feature}\"] }}"
            ),
        }
    }
}

impl std::error::Error for QuildocError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Core(err) => Some(err),
            #[cfg(any(feature = "docx", feature = "xlsx"))]
            Self::Ooxml(err) => Some(err),
            #[cfg(feature = "pdf")]
            Self::Layout(err) => Some(err),
            #[cfg(feature = "pdf")]
            Self::Pdf(err) => Some(err),
            Self::Io { source, .. } => Some(source),
            Self::UnsupportedExtension { .. } | Self::FeatureDisabled { .. } => None,
        }
    }
}

impl From<quildoc_ir::CoreError> for QuildocError {
    fn from(value: quildoc_ir::CoreError) -> Self {
        Self::Core(value)
    }
}

#[cfg(any(feature = "docx", feature = "xlsx"))]
impl From<quildoc_ooxml::OoxmlError> for QuildocError {
    fn from(value: quildoc_ooxml::OoxmlError) -> Self {
        Self::Ooxml(value)
    }
}

#[cfg(feature = "pdf")]
impl From<quildoc_layout::LayoutError> for QuildocError {
    fn from(value: quildoc_layout::LayoutError) -> Self {
        Self::Layout(value)
    }
}

#[cfg(feature = "pdf")]
impl From<quildoc_pdf::PdfError> for QuildocError {
    fn from(value: quildoc_pdf::PdfError) -> Self {
        Self::Pdf(value)
    }
}

impl From<std::io::Error> for QuildocError {
    fn from(value: std::io::Error) -> Self {
        Self::Io {
            path: String::new(),
            source: value,
        }
    }
}
