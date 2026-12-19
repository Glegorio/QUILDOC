//! `quildoc` — Modular, pure-Rust library for reading, creating, templating,
//! and converting office documents (DOCX, XLSX, PDF, HTML, Markdown).
//!
//! Designed around the **5-Minute Junior Rule** (`docs/dx-rules.md`):
//! **easy to understand, easy to write, easy to debug.**
//!
//! ```rust
//! use quildoc::prelude::*;
//!
//! let mut doc = Document::a4()
//!     .title("Proposta Comercial")
//!     .watermark("RASCUNHO")
//!     .heading("Olá, {{CLIENTE}}")
//!     .table(|t| {
//!         t.header(["Serviço", "Valor"])
//!          .row(["Licença Pro", "R$ 2.400"])
//!          .header_bg("#1E293B")
//!          .striped("#F1F5F9")
//!     });
//!
//! doc.replace_text("{{CLIENTE}}", "Acme Ltda");
//! doc.validate().expect("documento válido");
//! ```

pub mod error;

pub use error::QuildocError;
pub use quildoc_ir as core;

#[cfg(any(feature = "docx", feature = "xlsx"))]
pub use quildoc_ooxml as ooxml;

#[cfg(feature = "pdf")]
pub use quildoc_layout as layout;

#[cfg(feature = "pdf")]
pub use quildoc_pdf as pdf;

/// Opens a [`quildoc_ir::Document`] from disk, automatically detecting the format
/// by file extension (`.docx`, `.json`).
///
/// # Errors
///
/// Returns [`QuildocError::UnsupportedExtension`] for unrecognized extensions,
/// [`QuildocError::FeatureDisabled`] if the required Cargo feature (`docx` or `serde`)
/// is disabled, or the underlying parse / I/O error.
pub fn open(path: impl AsRef<std::path::Path>) -> Result<quildoc_ir::Document, QuildocError> {
    let path_ref = path.as_ref();
    let ext = path_ref
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    match ext.as_str() {
        "docx" => {
            #[cfg(feature = "docx")]
            {
                Ok(read_docx(path_ref)?)
            }
            #[cfg(not(feature = "docx"))]
            {
                Err(QuildocError::FeatureDisabled {
                    feature: "docx",
                    context: path_ref.display().to_string(),
                })
            }
        }
        "json" => {
            #[cfg(feature = "serde")]
            {
                let text =
                    std::fs::read_to_string(path_ref).map_err(|source| QuildocError::Io {
                        path: path_ref.display().to_string(),
                        source,
                    })?;
                Ok(quildoc_ir::Document::from_json(&text)?)
            }
            #[cfg(not(feature = "serde"))]
            {
                Err(QuildocError::FeatureDisabled {
                    feature: "serde",
                    context: path_ref.display().to_string(),
                })
            }
        }
        _ => Err(QuildocError::UnsupportedExtension {
            path: path_ref.display().to_string(),
            extension: ext,
            hint:
                "supported extensions for open(): .docx, .json (for spreadsheets use open_xlsx())"
                    .to_owned(),
        }),
    }
}

/// Saves a [`quildoc_ir::Document`] to disk, automatically selecting the output format
/// from the file extension (`.pdf`, `.docx`, `.html`, `.md`, `.json`).
///
/// When saving `.pdf` and the `bundled-fonts` feature is enabled, bundled OFL Unicode
/// fonts (`Lato`) with automatic TrueType subsetting are used automatically.
///
/// # Errors
///
/// Returns [`QuildocError::UnsupportedExtension`] for unrecognized extensions,
/// [`QuildocError::FeatureDisabled`] if the required Cargo feature is disabled,
/// or the underlying validation, serialization, or I/O error.
pub fn save(
    document: &quildoc_ir::Document,
    path: impl AsRef<std::path::Path>,
) -> Result<(), QuildocError> {
    let path_ref = path.as_ref();
    let ext = path_ref
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    match ext.as_str() {
        "pdf" => {
            #[cfg(feature = "bundled-fonts")]
            {
                write_pdf_bundled(document, path_ref)?;
                Ok(())
            }
            #[cfg(all(feature = "pdf", not(feature = "bundled-fonts")))]
            {
                write_pdf_default(document, path_ref)?;
                Ok(())
            }
            #[cfg(not(feature = "pdf"))]
            {
                let _ = document;
                Err(QuildocError::FeatureDisabled {
                    feature: "pdf",
                    context: path_ref.display().to_string(),
                })
            }
        }
        "docx" => {
            #[cfg(feature = "docx")]
            {
                write_docx(document, path_ref)?;
                Ok(())
            }
            #[cfg(not(feature = "docx"))]
            {
                let _ = document;
                Err(QuildocError::FeatureDisabled {
                    feature: "docx",
                    context: path_ref.display().to_string(),
                })
            }
        }
        "html" | "htm" => {
            document.validate()?;
            std::fs::write(path_ref, to_html(document)).map_err(|source| QuildocError::Io {
                path: path_ref.display().to_string(),
                source,
            })?;
            Ok(())
        }
        "md" | "markdown" => {
            document.validate()?;
            std::fs::write(path_ref, to_markdown(document)).map_err(|source| QuildocError::Io {
                path: path_ref.display().to_string(),
                source,
            })?;
            Ok(())
        }
        "json" => {
            #[cfg(feature = "serde")]
            {
                document.validate()?;
                let json = document.to_json()?;
                std::fs::write(path_ref, json).map_err(|source| QuildocError::Io {
                    path: path_ref.display().to_string(),
                    source,
                })?;
                Ok(())
            }
            #[cfg(not(feature = "serde"))]
            {
                let _ = document;
                Err(QuildocError::FeatureDisabled {
                    feature: "serde",
                    context: path_ref.display().to_string(),
                })
            }
        }
        _ => Err(QuildocError::UnsupportedExtension {
            path: path_ref.display().to_string(),
            extension: ext,
            hint: "supported extensions for save(): .pdf, .docx, .html, .md, .json".to_owned(),
        }),
    }
}

/// Shorthand helper to create a spreadsheet formula cell (`"=SUM(B2:B10)"` or `"SUM(B2:B10)"`).
#[cfg(feature = "xlsx")]
pub fn formula(expr: impl Into<String>) -> quildoc_ooxml::CellInput {
    quildoc_ooxml::CellInput::formula(expr)
}

/// Shorthand helper to create a spreadsheet formula cell with a pre-computed cached value.
#[cfg(feature = "xlsx")]
pub fn formula_cached(
    expr: impl Into<String>,
    cached: impl Into<quildoc_ooxml::CellInput>,
) -> quildoc_ooxml::CellInput {
    quildoc_ooxml::CellInput::formula_with_cached(expr, cached)
}

/// Reads a `.docx` file from disk into a [`quildoc_ir::Document`].
///
/// For non-fatal diagnostics or custom [`quildoc_ooxml::SecurityLimits`], use
/// [`quildoc_ooxml::DocxReader::open`] or [`quildoc_ooxml::DocxReader::open_with_limits`].
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError`] if the file cannot be opened, the ZIP
/// or XML structure is invalid, or default security limits are exceeded.
#[cfg(feature = "docx")]
pub fn read_docx(
    path: impl AsRef<std::path::Path>,
) -> Result<quildoc_ir::Document, quildoc_ooxml::OoxmlError> {
    Ok(quildoc_ooxml::DocxReader::open(path)?.into_document())
}

/// Reads a `.docx` document directly from in-memory bytes.
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError`] if `bytes` is not a valid `.docx`
/// archive, contains malformed XML, or exceeds default security limits.
#[cfg(feature = "docx")]
pub fn read_docx_bytes(bytes: &[u8]) -> Result<quildoc_ir::Document, quildoc_ooxml::OoxmlError> {
    Ok(quildoc_ooxml::DocxReader::read_bytes(bytes)?.into_document())
}

/// Validates and saves a [`quildoc_ir::Document`] to a `.docx` file on disk.
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError::Core`] if `document` fails validation,
/// or [`quildoc_ooxml::OoxmlError::Io`] / [`quildoc_ooxml::OoxmlError::Zip`] on write failure.
#[cfg(feature = "docx")]
pub fn write_docx(
    document: &quildoc_ir::Document,
    path: impl AsRef<std::path::Path>,
) -> Result<(), quildoc_ooxml::OoxmlError> {
    quildoc_ooxml::DocxWriter::save(document, path)?;
    Ok(())
}

/// Validates and serializes a [`quildoc_ir::Document`] into `.docx` bytes in memory.
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError::Core`] if `document` fails validation,
/// or [`quildoc_ooxml::OoxmlError::Zip`] if archive serialization fails.
#[cfg(feature = "docx")]
pub fn to_docx_bytes(
    document: &quildoc_ir::Document,
) -> Result<Vec<u8>, quildoc_ooxml::OoxmlError> {
    let (bytes, _) = quildoc_ooxml::DocxWriter::write_to_bytes(document)?;
    Ok(bytes)
}

/// Opens an `.xlsx` workbook from disk for reading or incremental streaming.
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError`] if the file cannot be opened, is not
/// a valid `.xlsx` package, or exceeds default security limits.
#[cfg(feature = "xlsx")]
pub fn open_xlsx(
    path: impl AsRef<std::path::Path>,
) -> Result<quildoc_ooxml::XlsxWorkbook<std::fs::File>, quildoc_ooxml::OoxmlError> {
    quildoc_ooxml::XlsxWorkbook::open_file(path)
}

/// Opens an `.xlsx` workbook directly from in-memory bytes.
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError`] if `bytes` is not a valid `.xlsx`
/// package, contains malformed XML, or exceeds default security limits.
#[cfg(feature = "xlsx")]
pub fn open_xlsx_bytes(
    bytes: &[u8],
) -> Result<quildoc_ooxml::XlsxWorkbook<std::io::Cursor<&[u8]>>, quildoc_ooxml::OoxmlError> {
    quildoc_ooxml::XlsxWorkbook::from_bytes(bytes)
}

/// Validates and saves a [`quildoc_ooxml::Workbook`] to an `.xlsx` file on disk.
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError::InvalidPackage`] if the workbook has no
/// sheets or invalid sheet names, or [`quildoc_ooxml::OoxmlError::Io`] /
/// [`quildoc_ooxml::OoxmlError::Zip`] on write failure.
#[cfg(feature = "xlsx")]
pub fn write_xlsx(
    workbook: &quildoc_ooxml::Workbook,
    path: impl AsRef<std::path::Path>,
) -> Result<(), quildoc_ooxml::OoxmlError> {
    quildoc_ooxml::XlsxWriter::save(workbook, path)
}

/// Validates and serializes a [`quildoc_ooxml::Workbook`] into `.xlsx` bytes in memory.
///
/// # Errors
///
/// Returns [`quildoc_ooxml::OoxmlError::InvalidPackage`] if the workbook is
/// invalid, or [`quildoc_ooxml::OoxmlError::Zip`] on archive serialization failure.
#[cfg(feature = "xlsx")]
pub fn to_xlsx_bytes(
    workbook: &quildoc_ooxml::Workbook,
) -> Result<Vec<u8>, quildoc_ooxml::OoxmlError> {
    quildoc_ooxml::XlsxWriter::write_to_bytes(workbook)
}

/// Exports a [`quildoc_ir::Document`] to clean GitHub Flavored Markdown (GFM).
pub fn to_markdown(document: &quildoc_ir::Document) -> String {
    quildoc_ir::to_markdown(document)
}

/// Exports a [`quildoc_ir::Document`] to a complete, self-contained HTML5 document.
pub fn to_html(document: &quildoc_ir::Document) -> String {
    quildoc_ir::to_html(document)
}

/// Exports only the inner semantic HTML body fragment of a [`quildoc_ir::Document`].
pub fn to_html_fragment(document: &quildoc_ir::Document) -> String {
    quildoc_ir::to_html_fragment(document)
}

/// Renders a [`quildoc_ir::Document`] to PDF 1.7 bytes using a custom [`quildoc_layout::FontRegistry`].
///
/// # Errors
///
/// Returns [`quildoc_pdf::PdfError::Layout`] if document validation or layout
/// fails, or [`quildoc_pdf::PdfError::Io`] if stream compression fails.
#[cfg(feature = "pdf")]
pub fn to_pdf(
    document: &quildoc_ir::Document,
    fonts: &quildoc_layout::FontRegistry,
) -> Result<Vec<u8>, quildoc_pdf::PdfError> {
    quildoc_pdf::PdfRenderer::new(fonts).render(document)
}

/// Renders a [`quildoc_ir::Document`] to PDF 1.7 bytes using default built-in fonts (zero-config).
///
/// # Errors
///
/// Returns [`quildoc_pdf::PdfError::Layout`] if document validation or layout
/// fails, or [`quildoc_pdf::PdfError::Io`] if stream compression fails.
#[cfg(feature = "pdf")]
pub fn to_pdf_default(document: &quildoc_ir::Document) -> Result<Vec<u8>, quildoc_pdf::PdfError> {
    let fonts = quildoc_layout::FontRegistry::new();
    quildoc_pdf::PdfRenderer::new(&fonts).render(document)
}

/// Renders and saves a [`quildoc_ir::Document`] to a `.pdf` file on disk using custom fonts.
///
/// # Errors
///
/// Returns [`quildoc_pdf::PdfError::Layout`] if document validation or layout
/// fails, or [`quildoc_pdf::PdfError::Io`] if writing the file fails.
#[cfg(feature = "pdf")]
pub fn write_pdf(
    document: &quildoc_ir::Document,
    fonts: &quildoc_layout::FontRegistry,
    path: impl AsRef<std::path::Path>,
) -> Result<(), quildoc_pdf::PdfError> {
    quildoc_pdf::PdfRenderer::new(fonts).save(document, path)?;
    Ok(())
}

/// Renders and saves a [`quildoc_ir::Document`] to a `.pdf` file on disk using default built-in fonts.
///
/// # Errors
///
/// Returns [`quildoc_pdf::PdfError::Layout`] if document validation or layout
/// fails, or [`quildoc_pdf::PdfError::Io`] if writing the file fails.
#[cfg(feature = "pdf")]
pub fn write_pdf_default(
    document: &quildoc_ir::Document,
    path: impl AsRef<std::path::Path>,
) -> Result<(), quildoc_pdf::PdfError> {
    let fonts = quildoc_layout::FontRegistry::new();
    quildoc_pdf::PdfRenderer::new(&fonts).save(document, path)?;
    Ok(())
}

/// Renders a [`quildoc_ir::Document`] to PDF 1.7 bytes using the bundled OFL Unicode fonts
/// (`Lato` Regular & Bold) with automatic TrueType font subsetting.
///
/// # Errors
///
/// Returns [`quildoc_pdf::PdfError::Layout`] if document validation or layout
/// fails, or [`quildoc_pdf::PdfError::Io`] if stream compression fails.
#[cfg(feature = "bundled-fonts")]
pub fn to_pdf_bundled(document: &quildoc_ir::Document) -> Result<Vec<u8>, quildoc_pdf::PdfError> {
    let fonts = quildoc_layout::FontRegistry::with_bundled_fonts();
    quildoc_pdf::PdfRenderer::new(&fonts).render(document)
}

/// Renders and saves a [`quildoc_ir::Document`] to a `.pdf` file on disk using the bundled
/// OFL Unicode fonts (`Lato` Regular & Bold) with automatic TrueType font subsetting.
///
/// # Errors
///
/// Returns [`quildoc_pdf::PdfError::Layout`] if document validation or layout
/// fails, or [`quildoc_pdf::PdfError::Io`] if writing the file fails.
#[cfg(feature = "bundled-fonts")]
pub fn write_pdf_bundled(
    document: &quildoc_ir::Document,
    path: impl AsRef<std::path::Path>,
) -> Result<(), quildoc_pdf::PdfError> {
    let fonts = quildoc_layout::FontRegistry::with_bundled_fonts();
    quildoc_pdf::PdfRenderer::new(&fonts).save(document, path)?;
    Ok(())
}

/// Commonly used types for building, reading, writing, laying out, and exporting documents.
pub mod prelude {
    pub use crate::QuildocError;
    pub use quildoc_ir::{
        Alignment, Block, Border, Borders, Color, CoreError, Diagnostic, DiagnosticCode,
        DiagnosticLevel, Diagnostics, Document, DocumentReader, DocumentWriter, HeaderFooter,
        ImageBlock, ImageFormat, ImageResource, Inline, InlineImage, IntoColor, LineBreak, Link,
        List, ListItem, ListKind, Margins, Metadata, Orientation, PageSetup, Paragraph,
        ParagraphStyle, Pt, ReadOutput, ResolvedParagraphStyle, ResolvedTextStyle, ResourceId,
        Resources, RowBuilder, Section, Style, StyleId, Stylesheet, Table, TableBuilder, TableCell,
        TableOfContents, TableRow, TableStyle, TemplateContext, TemplateEngine, TemplateReport,
        TextRun, TextStyle, UnderlineStyle, VerticalAlignment, Watermark,
    };

    #[cfg(any(feature = "docx", feature = "xlsx"))]
    pub use quildoc_ooxml::{OoxmlError, SecurityLimits};

    #[cfg(feature = "docx")]
    pub use quildoc_ooxml::{DocxReader, DocxWriter};

    #[cfg(feature = "xlsx")]
    pub use crate::{formula, formula_cached};

    #[cfg(feature = "xlsx")]
    pub use quildoc_ooxml::{
        Cell, CellCoord, CellInput, CellValue, DateSystem, IntoRow, MergedRange, Row, Sheet,
        SheetBuilder, SheetInfo, SheetState, Workbook, XlsxDateTime, XlsxStreamReader,
        XlsxWorkbook, XlsxWriter,
    };

    #[cfg(feature = "pdf")]
    pub use quildoc_layout::{
        FontId, FontRegistry, LayoutEngine, LayoutError, LayoutTree, PositionedWatermark,
        ShapedGlyph,
    };

    #[cfg(feature = "pdf")]
    pub use quildoc_pdf::{PdfError, PdfRenderer};
}
