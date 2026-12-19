//! PDF 1.7 emission backend for `quildoc`.
//!
//! Converts an [`quildoc_ir::Document`] (through [`quildoc_layout::LayoutEngine`])
//! or a pre-computed [`quildoc_layout::LayoutTree`] into valid PDF 1.7 bytes,
//! supporting Standard 14 fonts, embedded TrueType fonts, PNG/JPEG images,
//! vector primitives, clickable URI links, and document metadata.

pub mod error;
mod image;
pub mod renderer;
mod svg;

pub use error::PdfError;
pub use quildoc_ir;
pub use quildoc_layout;
pub use renderer::PdfRenderer;
