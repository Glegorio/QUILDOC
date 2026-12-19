//! `quildoc-ir` — Format-independent Document IR, styling, diagnostics, and I/O contracts.
//!
//! This crate defines the semantic core shared by all `quildoc` parsers, layout
//! engines, and export backends. It has zero mandatory external dependencies
//! and forbids `unsafe` code.

pub mod builder;
pub mod diagnostic;
pub mod error;
pub mod export;
pub mod io;
pub mod ir;
pub mod ops;
pub mod resource;
pub mod style;
pub mod template;
pub mod units;

pub use builder::{RowBuilder, TableBuilder};
pub use diagnostic::{Diagnostic, DiagnosticCode, DiagnosticLevel, Diagnostics};
pub use error::CoreError;
pub use export::{to_html, to_html_fragment, to_markdown};
pub use io::{DocumentReader, DocumentWriter, ReadOutput};
pub use ir::{
    Block, Document, HeaderFooter, ImageBlock, Inline, InlineImage, LineBreak, Link, List,
    ListItem, ListKind, Margins, Metadata, Orientation, PageSetup, Paragraph, Section, Table,
    TableCell, TableOfContents, TableRow, TextRun, Watermark,
};
pub use resource::{ImageFormat, ImageResource, ResourceId, Resources};
pub use style::{
    Alignment, Border, Borders, Color, IntoColor, ParagraphStyle, ResolvedParagraphStyle,
    ResolvedTextStyle, Style, StyleId, Stylesheet, TableStyle, TextStyle, UnderlineStyle,
    VerticalAlignment,
};
pub use template::{TemplateContext, TemplateEngine, TemplateReport};
pub use units::Pt;
