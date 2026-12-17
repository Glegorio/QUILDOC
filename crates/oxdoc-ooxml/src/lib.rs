//! Office Open XML (DOCX and XLSX) reading and writing for `oxdoc`.
//!
//! Currently implemented:
//! - Secure OPC/ZIP package layer with configurable [`SecurityLimits`] (ZIP bomb
//!   and path traversal protection, relationship and content-type resolution).
//! - DOCX reading and writing (`feature = "docx"`) via [`DocxReader`] and [`DocxWriter`].
//! - XLSX reading and incremental streaming (`feature = "xlsx"`) via [`XlsxWorkbook`]
//!   and [`XlsxStreamReader`].

pub mod error;
pub mod limits;
pub mod package;
mod xml_util;

#[cfg(feature = "docx")]
pub mod docx;

#[cfg(feature = "xlsx")]
pub mod xlsx;

pub use error::OoxmlError;
pub use limits::SecurityLimits;
pub use oxdoc_core;
pub use package::{ContentTypes, OoxmlPackage, Relationship, Relationships};

#[cfg(feature = "docx")]
pub use docx::{DocxReader, DocxWriter};

#[cfg(feature = "xlsx")]
pub use xlsx::{
    Cell, CellCoord, CellValue, DateSystem, MergedRange, Row, Sheet, SheetDimensions, SheetInfo,
    SheetState, XlsxDateTime, XlsxStreamReader, XlsxWorkbook,
};
