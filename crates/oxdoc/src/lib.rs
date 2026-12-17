//! `oxdoc` — Modular Rust library for reading, manipulating, creating, and
//! converting office documents (DOCX, XLSX, PDF).
//!
//! Designed to be **easy to understand, easy to write, and easy to debug**:
//!
//! ```rust
//! use oxdoc::prelude::*;
//!
//! let mut doc = Document::a4()
//!     .title("Proposta Comercial")
//!     .heading("Olá, {{CLIENTE}}")
//!     .paragraph("Documento criado em poucas linhas com oxdoc.");
//!
//! doc.replace_text("{{CLIENTE}}", "Acme Ltda");
//! doc.validate().expect("documento válido");
//! ```

pub use oxdoc_core as core;

#[cfg(any(feature = "docx", feature = "xlsx"))]
pub use oxdoc_ooxml as ooxml;

#[cfg(feature = "pdf")]
pub use oxdoc_layout as layout;

#[cfg(feature = "pdf")]
pub use oxdoc_pdf as pdf;

/// Reads a `.docx` file from disk into a [`oxdoc_core::Document`].
///
/// For non-fatal diagnostics or custom [`oxdoc_ooxml::SecurityLimits`], use
/// [`oxdoc_ooxml::DocxReader::open`] or [`oxdoc_ooxml::DocxReader::open_with_limits`].
#[cfg(feature = "docx")]
pub fn read_docx(
    path: impl AsRef<std::path::Path>,
) -> Result<oxdoc_core::Document, oxdoc_ooxml::OoxmlError> {
    Ok(oxdoc_ooxml::DocxReader::open(path)?.into_document())
}

/// Reads a `.docx` document directly from in-memory bytes.
#[cfg(feature = "docx")]
pub fn read_docx_bytes(bytes: &[u8]) -> Result<oxdoc_core::Document, oxdoc_ooxml::OoxmlError> {
    Ok(oxdoc_ooxml::DocxReader::read_bytes(bytes)?.into_document())
}

/// Validates and saves a [`oxdoc_core::Document`] to a `.docx` file on disk.
#[cfg(feature = "docx")]
pub fn write_docx(
    document: &oxdoc_core::Document,
    path: impl AsRef<std::path::Path>,
) -> Result<(), oxdoc_ooxml::OoxmlError> {
    oxdoc_ooxml::DocxWriter::save(document, path)?;
    Ok(())
}

/// Validates and serializes a [`oxdoc_core::Document`] into `.docx` bytes in memory.
#[cfg(feature = "docx")]
pub fn to_docx_bytes(document: &oxdoc_core::Document) -> Result<Vec<u8>, oxdoc_ooxml::OoxmlError> {
    let (bytes, _) = oxdoc_ooxml::DocxWriter::write_to_bytes(document)?;
    Ok(bytes)
}

/// Opens an `.xlsx` workbook from disk for reading or incremental streaming.
#[cfg(feature = "xlsx")]
pub fn open_xlsx(
    path: impl AsRef<std::path::Path>,
) -> Result<oxdoc_ooxml::XlsxWorkbook<std::fs::File>, oxdoc_ooxml::OoxmlError> {
    oxdoc_ooxml::XlsxWorkbook::open_file(path)
}

/// Opens an `.xlsx` workbook directly from in-memory bytes.
#[cfg(feature = "xlsx")]
pub fn open_xlsx_bytes(
    bytes: &[u8],
) -> Result<oxdoc_ooxml::XlsxWorkbook<std::io::Cursor<&[u8]>>, oxdoc_ooxml::OoxmlError> {
    oxdoc_ooxml::XlsxWorkbook::from_bytes(bytes)
}

/// Renders a [`oxdoc_core::Document`] to PDF 1.7 bytes using a custom [`oxdoc_layout::FontRegistry`].
#[cfg(feature = "pdf")]
pub fn to_pdf(
    document: &oxdoc_core::Document,
    fonts: &oxdoc_layout::FontRegistry,
) -> Result<Vec<u8>, oxdoc_pdf::PdfError> {
    oxdoc_pdf::PdfRenderer::new(fonts).render(document)
}

/// Renders a [`oxdoc_core::Document`] to PDF 1.7 bytes using default built-in fonts (zero-config).
#[cfg(feature = "pdf")]
pub fn to_pdf_default(document: &oxdoc_core::Document) -> Result<Vec<u8>, oxdoc_pdf::PdfError> {
    let fonts = oxdoc_layout::FontRegistry::new();
    oxdoc_pdf::PdfRenderer::new(&fonts).render(document)
}

/// Renders and saves a [`oxdoc_core::Document`] to a `.pdf` file on disk using custom fonts.
#[cfg(feature = "pdf")]
pub fn write_pdf(
    document: &oxdoc_core::Document,
    fonts: &oxdoc_layout::FontRegistry,
    path: impl AsRef<std::path::Path>,
) -> Result<(), oxdoc_pdf::PdfError> {
    oxdoc_pdf::PdfRenderer::new(fonts).save(document, path)?;
    Ok(())
}

/// Renders and saves a [`oxdoc_core::Document`] to a `.pdf` file on disk using default built-in fonts.
#[cfg(feature = "pdf")]
pub fn write_pdf_default(
    document: &oxdoc_core::Document,
    path: impl AsRef<std::path::Path>,
) -> Result<(), oxdoc_pdf::PdfError> {
    let fonts = oxdoc_layout::FontRegistry::new();
    oxdoc_pdf::PdfRenderer::new(&fonts).save(document, path)?;
    Ok(())
}

/// Commonly used types for building, reading, writing, laying out, and exporting documents.
pub mod prelude {
    pub use oxdoc_core::{
        Alignment, Block, Border, Borders, Color, CoreError, Diagnostic, DiagnosticCode,
        DiagnosticLevel, Diagnostics, Document, DocumentReader, DocumentWriter, HeaderFooter,
        ImageBlock, ImageFormat, ImageResource, Inline, InlineImage, LineBreak, Link, List,
        ListItem, ListKind, Margins, Metadata, Orientation, PageSetup, Paragraph, ParagraphStyle,
        Pt, ReadOutput, ResolvedParagraphStyle, ResolvedTextStyle, ResourceId, Resources, Section,
        Style, StyleId, Stylesheet, Table, TableCell, TableRow, TableStyle, TextRun, TextStyle,
        UnderlineStyle,
    };

    #[cfg(any(feature = "docx", feature = "xlsx"))]
    pub use oxdoc_ooxml::{OoxmlError, SecurityLimits};

    #[cfg(feature = "docx")]
    pub use oxdoc_ooxml::{DocxReader, DocxWriter};

    #[cfg(feature = "xlsx")]
    pub use oxdoc_ooxml::{
        Cell, CellCoord, CellValue, DateSystem, MergedRange, Row, Sheet, SheetInfo, SheetState,
        XlsxDateTime, XlsxStreamReader, XlsxWorkbook,
    };

    #[cfg(feature = "pdf")]
    pub use oxdoc_layout::{FontId, FontRegistry, LayoutEngine, LayoutError, LayoutTree};

    #[cfg(feature = "pdf")]
    pub use oxdoc_pdf::{PdfError, PdfRenderer};
}
