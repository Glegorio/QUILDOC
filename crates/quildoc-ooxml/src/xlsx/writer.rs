//! `SpreadsheetML` (`.xlsx`) writer and ergonomic [`Workbook`] / [`SheetBuilder`] API.
//!
//! Produces spec-compliant OOXML `.xlsx` packages with multiple sheets,
//! styled headers, numbers, booleans, dates (`1900`/`1904`), formulas,
//! auto-fitted or custom column widths, frozen header panes, and merged cells.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::io::{Cursor, Seek, Write};
use std::path::Path;

use quick_xml::escape::escape;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::error::OoxmlError;
use crate::xlsx::types::{CellCoord, DateSystem, MergedRange, XlsxDateTime};

/// Typed cell value accepted when building a worksheet row for [`XlsxWriter`].
#[derive(Debug, Clone, PartialEq)]
pub enum CellInput {
    /// Empty cell.
    Empty,
    /// String value (stored in `xl/sharedStrings.xml`).
    String(String),
    /// Numeric value.
    Number(f64),
    /// Boolean value.
    Bool(bool),
    /// Calendar date or date-time value.
    DateTime(XlsxDateTime),
    /// Spreadsheet formula expression (without leading `=`), with an optional cached value.
    Formula {
        /// Formula expression (e.g. `"SUM(B2:B10)"`).
        expr: String,
        /// Optional pre-computed cached value written alongside `<f>`.
        cached: Option<Box<Self>>,
    },
}

impl CellInput {
    /// Creates a formula cell (a leading `=` is stripped automatically if present).
    pub fn formula(expr: impl Into<String>) -> Self {
        let raw = expr.into();
        let cleaned = raw.strip_prefix('=').unwrap_or(&raw).to_owned();
        Self::Formula {
            expr: cleaned,
            cached: None,
        }
    }

    /// Creates a formula cell with an explicit cached value.
    pub fn formula_with_cached(expr: impl Into<String>, cached: impl Into<Self>) -> Self {
        let raw = expr.into();
        let cleaned = raw.strip_prefix('=').unwrap_or(&raw).to_owned();
        Self::Formula {
            expr: cleaned,
            cached: Some(Box::new(cached.into())),
        }
    }

    fn estimated_char_width(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::String(s) => s.chars().count(),
            Self::Number(n) => format!("{n}").len(),
            Self::Bool(_) => 5,
            Self::DateTime(dt) => {
                if dt.hour == 0 && dt.minute == 0 && dt.second == 0 {
                    10
                } else {
                    19
                }
            }
            Self::Formula { expr, cached } => cached
                .as_deref()
                .map_or_else(|| expr.len() + 1, Self::estimated_char_width),
        }
    }
}

impl From<&str> for CellInput {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for CellInput {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<f64> for CellInput {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<f32> for CellInput {
    fn from(value: f32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<i32> for CellInput {
    fn from(value: i32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<i64> for CellInput {
    fn from(value: i64) -> Self {
        #[allow(clippy::cast_precision_loss)]
        Self::Number(value as f64)
    }
}

impl From<u32> for CellInput {
    fn from(value: u32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<u64> for CellInput {
    fn from(value: u64) -> Self {
        #[allow(clippy::cast_precision_loss)]
        Self::Number(value as f64)
    }
}

impl From<usize> for CellInput {
    fn from(value: usize) -> Self {
        #[allow(clippy::cast_precision_loss)]
        Self::Number(value as f64)
    }
}

impl From<bool> for CellInput {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<XlsxDateTime> for CellInput {
    fn from(value: XlsxDateTime) -> Self {
        Self::DateTime(value)
    }
}

impl<T: Into<Self>> From<Option<T>> for CellInput {
    fn from(value: Option<T>) -> Self {
        match value {
            Some(v) => v.into(),
            None => Self::Empty,
        }
    }
}

/// Conversion trait allowing rows to be passed as arrays, slices, `Vec`s, or
/// heterogeneous Rust tuples (e.g. `("Licença", 2, 2400.0)`).
pub trait IntoRow {
    /// Converts `self` into a vector of [`CellInput`] values.
    fn into_row(self) -> Vec<CellInput>;
}

impl<T: Into<CellInput>> IntoRow for Vec<T> {
    fn into_row(self) -> Vec<CellInput> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<T: Into<CellInput>, const N: usize> IntoRow for [T; N] {
    fn into_row(self) -> Vec<CellInput> {
        self.into_iter().map(Into::into).collect()
    }
}

impl<T: Clone + Into<CellInput>> IntoRow for &[T] {
    fn into_row(self) -> Vec<CellInput> {
        self.iter().cloned().map(Into::into).collect()
    }
}

macro_rules! impl_into_row_tuple {
    ($($name:ident : $idx:tt),+ $(,)?) => {
        impl<$($name: Into<CellInput>),+> IntoRow for ($($name,)+) {
            fn into_row(self) -> Vec<CellInput> {
                vec![$(self.$idx.into()),+]
            }
        }
    };
}

impl_into_row_tuple!(T0: 0);
impl_into_row_tuple!(T0: 0, T1: 1);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9, T10: 10);
impl_into_row_tuple!(T0: 0, T1: 1, T2: 2, T3: 3, T4: 4, T5: 5, T6: 6, T7: 7, T8: 8, T9: 9, T10: 10, T11: 11);

#[derive(Debug, Clone, PartialEq)]
struct SheetRow {
    is_header: bool,
    cells: Vec<CellInput>,
}

/// Fluent builder for a single worksheet inside a [`Workbook`].
#[derive(Debug, Clone, PartialEq)]
pub struct SheetBuilder {
    name: String,
    rows: Vec<SheetRow>,
    merged_cells: Vec<MergedRange>,
    column_widths: BTreeMap<u32, f64>,
    auto_fit: bool,
    freeze_header: bool,
}

impl SheetBuilder {
    /// Creates a new empty worksheet with the given tab name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            rows: Vec::new(),
            merged_cells: Vec::new(),
            column_widths: BTreeMap::new(),
            auto_fit: true,
            freeze_header: false,
        }
    }

    /// Returns the worksheet tab name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Appends a styled header row (bold text with light header shading).
    pub fn header(mut self, cells: impl IntoRow) -> Self {
        self.rows.push(SheetRow {
            is_header: true,
            cells: cells.into_row(),
        });
        self
    }

    /// Appends a data row.
    pub fn row(mut self, cells: impl IntoRow) -> Self {
        self.rows.push(SheetRow {
            is_header: false,
            cells: cells.into_row(),
        });
        self
    }

    /// Appends a data row in place.
    pub fn push_row(&mut self, cells: impl IntoRow) -> &mut Self {
        self.rows.push(SheetRow {
            is_header: false,
            cells: cells.into_row(),
        });
        self
    }

    /// Adds a merged cell range specified in A1 notation (e.g. `"A1:C1"`).
    ///
    /// Invalid A1 strings are silently ignored; use [`SheetBuilder::merge_range`]
    /// for strongly-typed coordinates.
    pub fn merge(mut self, a1_range: &str) -> Self {
        if let Some(range) = MergedRange::parse(a1_range) {
            self.merged_cells.push(range);
        }
        self
    }

    /// Adds a strongly-typed [`MergedRange`] to this worksheet.
    pub fn merge_range(mut self, range: MergedRange) -> Self {
        self.merged_cells.push(range);
        self
    }

    /// Sets an explicit column width (in Excel character units) for a 1-based column (`1 = A`).
    pub fn column_width(mut self, col_1based: u32, width: f64) -> Self {
        if col_1based >= 1 && width.is_finite() && width > 0.0 {
            self.column_widths.insert(col_1based, width);
        }
        self
    }

    /// Enables or disables automatic column width estimation (enabled by default).
    pub const fn auto_fit(mut self, enabled: bool) -> Self {
        self.auto_fit = enabled;
        self
    }

    /// Freezes the first row (`A2` split pane) when opened in Excel or `LibreOffice`.
    pub const fn freeze_header(mut self, enabled: bool) -> Self {
        self.freeze_header = enabled;
        self
    }
}

/// In-memory workbook model used to create and serialize `.xlsx` spreadsheets.
///
/// # Example
/// ```rust
/// use quildoc_ooxml::{Workbook, XlsxWriter};
///
/// let wb = Workbook::new()
///     .sheet("Vendas", |s| {
///         s.header(["Produto", "Qtd", "Total"])
///             .row(("Licença", 2, 2400.0))
///     });
/// let bytes = XlsxWriter::write_to_bytes(&wb).expect("valid xlsx");
/// assert!(!bytes.is_empty());
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Workbook {
    date_system: DateSystem,
    sheets: Vec<SheetBuilder>,
}

impl Workbook {
    /// Creates an empty workbook using the standard `1900` Excel date system.
    pub const fn new() -> Self {
        Self {
            date_system: DateSystem::Epoch1900,
            sheets: Vec::new(),
        }
    }

    /// Configures the workbook [`DateSystem`] (`Epoch1900` or `Epoch1904`).
    pub const fn date_system(mut self, system: DateSystem) -> Self {
        self.date_system = system;
        self
    }

    /// Builds and appends a worksheet via a fluent closure.
    pub fn sheet<F>(mut self, name: impl Into<String>, build: F) -> Self
    where
        F: FnOnce(SheetBuilder) -> SheetBuilder,
    {
        let sheet = build(SheetBuilder::new(name));
        self.sheets.push(sheet);
        self
    }

    /// Appends a pre-built [`SheetBuilder`] to this workbook.
    pub fn add_sheet(&mut self, sheet: SheetBuilder) -> &mut Self {
        self.sheets.push(sheet);
        self
    }

    /// Returns all worksheets currently in this workbook.
    pub fn sheets(&self) -> &[SheetBuilder] {
        &self.sheets
    }

    /// Validates and saves this workbook directly to an `.xlsx` file on disk.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::InvalidPackage`] if the workbook has no sheets or invalid
    /// sheet names, or [`OoxmlError::Io`] / [`OoxmlError::Zip`] on write failure.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), OoxmlError> {
        XlsxWriter::save(self, path)
    }

    /// Validates and serializes this workbook to `.xlsx` bytes in memory.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::InvalidPackage`] if the workbook is invalid, or
    /// [`OoxmlError::Zip`] on archive serialization failure.
    pub fn to_bytes(&self) -> Result<Vec<u8>, OoxmlError> {
        XlsxWriter::write_to_bytes(self)
    }
}

/// Serializer that writes a [`Workbook`] into a valid OOXML `.xlsx` package.
pub struct XlsxWriter;

impl XlsxWriter {
    /// Serializes `workbook` to `.xlsx` bytes in memory.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::InvalidPackage`] if the workbook has no sheets or
    /// contains invalid/duplicate sheet names, or [`OoxmlError::Zip`] on archive errors.
    pub fn write_to_bytes(workbook: &Workbook) -> Result<Vec<u8>, OoxmlError> {
        let mut cursor = Cursor::new(Vec::new());
        Self::write_seek(workbook, &mut cursor)?;
        Ok(cursor.into_inner())
    }

    /// Serializes `workbook` directly to a seekable [`Write`] + [`Seek`] sink.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::InvalidPackage`] if the workbook is invalid, or
    /// [`OoxmlError::Zip`] / [`OoxmlError::Io`] on write failure.
    pub fn write_seek<W: Write + Seek>(workbook: &Workbook, writer: W) -> Result<(), OoxmlError> {
        validate_workbook(workbook)?;

        let mut shared_strings = SharedStringsBuilder::new();
        let mut sheet_xmls = Vec::with_capacity(workbook.sheets.len());
        for sheet in &workbook.sheets {
            let xml = render_worksheet_xml(sheet, workbook.date_system, &mut shared_strings);
            sheet_xmls.push(xml);
        }

        let mut zip = ZipWriter::new(writer);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        write_zip_entry(
            &mut zip,
            "[Content_Types].xml",
            &render_content_types(workbook.sheets.len()),
            opts,
        )?;
        write_zip_entry(&mut zip, "_rels/.rels", ROOT_RELS_XML, opts)?;
        write_zip_entry(
            &mut zip,
            "xl/workbook.xml",
            &render_workbook_xml(workbook),
            opts,
        )?;
        write_zip_entry(
            &mut zip,
            "xl/_rels/workbook.xml.rels",
            &render_workbook_rels(workbook.sheets.len()),
            opts,
        )?;
        write_zip_entry(&mut zip, "xl/styles.xml", STYLES_XML, opts)?;
        write_zip_entry(
            &mut zip,
            "xl/sharedStrings.xml",
            &shared_strings.render_xml(),
            opts,
        )?;

        for (idx, xml) in sheet_xmls.iter().enumerate() {
            let path = format!("xl/worksheets/sheet{}.xml", idx + 1);
            write_zip_entry(&mut zip, &path, xml, opts)?;
        }

        zip.finish()?;
        Ok(())
    }

    /// Serializes and saves `workbook` to a `.xlsx` file on disk.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::InvalidPackage`] if the workbook is invalid, or
    /// [`OoxmlError::Io`] / [`OoxmlError::Zip`] if creating or writing the file fails.
    pub fn save(workbook: &Workbook, path: impl AsRef<Path>) -> Result<(), OoxmlError> {
        let file = std::fs::File::create(path)?;
        Self::write_seek(workbook, file)
    }
}

fn validate_workbook(workbook: &Workbook) -> Result<(), OoxmlError> {
    if workbook.sheets.is_empty() {
        return Err(OoxmlError::InvalidPackage(
            "workbook must contain at least one worksheet".to_owned(),
        ));
    }
    let mut seen_names = std::collections::BTreeSet::new();
    for sheet in &workbook.sheets {
        if sheet.name.trim().is_empty() {
            return Err(OoxmlError::InvalidPackage(
                "worksheet name must not be empty".to_owned(),
            ));
        }
        if sheet.name.chars().count() > 31 {
            return Err(OoxmlError::InvalidPackage(format!(
                "worksheet name '{}' exceeds Excel's 31-character limit",
                sheet.name
            )));
        }
        if sheet
            .name
            .chars()
            .any(|c| matches!(c, ':' | '\\' | '/' | '?' | '*' | '[' | ']'))
        {
            return Err(OoxmlError::InvalidPackage(format!(
                "worksheet name '{}' contains forbidden Excel characters (: \\ / ? * [ ])",
                sheet.name
            )));
        }
        let lower = sheet.name.to_lowercase();
        if !seen_names.insert(lower) {
            return Err(OoxmlError::InvalidPackage(format!(
                "duplicate worksheet name '{}'",
                sheet.name
            )));
        }
    }
    Ok(())
}

fn write_zip_entry<W: Write + Seek>(
    zip: &mut ZipWriter<W>,
    name: &str,
    content: &str,
    opts: SimpleFileOptions,
) -> Result<(), OoxmlError> {
    zip.start_file(name, opts)?;
    zip.write_all(content.as_bytes())?;
    Ok(())
}

struct SharedStringsBuilder {
    index_by_str: HashMap<String, usize>,
    strings: Vec<String>,
    total_count: usize,
}

impl SharedStringsBuilder {
    fn new() -> Self {
        Self {
            index_by_str: HashMap::new(),
            strings: Vec::new(),
            total_count: 0,
        }
    }

    fn intern(&mut self, value: &str) -> usize {
        self.total_count += 1;
        if let Some(&idx) = self.index_by_str.get(value) {
            return idx;
        }
        let idx = self.strings.len();
        self.strings.push(value.to_owned());
        self.index_by_str.insert(value.to_owned(), idx);
        idx
    }

    fn render_xml(&self) -> String {
        let mut out = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="{}" uniqueCount="{}">"#,
            self.total_count,
            self.strings.len()
        );
        for s in &self.strings {
            out.push_str(r#"<si><t xml:space="preserve">"#);
            out.push_str(&escape(s));
            out.push_str("</t></si>");
        }
        out.push_str("</sst>");
        out
    }
}

fn render_content_types(sheet_count: usize) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>"#,
    );
    for idx in 1..=sheet_count {
        let _ = write!(
            out,
            r#"<Override PartName="/xl/worksheets/sheet{idx}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        );
    }
    out.push_str("</Types>");
    out
}

const ROOT_RELS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;

fn render_workbook_xml(workbook: &Workbook) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
    );
    if workbook.date_system == DateSystem::Epoch1904 {
        out.push_str(r#"<workbookPr date1904="1"/>"#);
    }
    out.push_str("<sheets>");
    for (idx, sheet) in workbook.sheets.iter().enumerate() {
        let id = idx + 1;
        let _ = write!(
            out,
            r#"<sheet name="{}" sheetId="{id}" r:id="rId{id}"/>"#,
            escape(&sheet.name)
        );
    }
    out.push_str("</sheets></workbook>");
    out
}

fn render_workbook_rels(sheet_count: usize) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    );
    for idx in 1..=sheet_count {
        let _ = write!(
            out,
            r#"<Relationship Id="rId{idx}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet{idx}.xml"/>"#
        );
    }
    let styles_rid = sheet_count + 1;
    let sst_rid = sheet_count + 2;
    let _ = write!(
        out,
        r#"<Relationship Id="rId{styles_rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId{sst_rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/></Relationships>"#
    );
    out
}

/// Minimal stylesheet with 4 `cellXfs`:
/// - `0`: default cell
/// - `1`: header cell (bold + `#EDF2F7` fill + bottom border)
/// - `2`: date (`numFmtId="14"`)
/// - `3`: date-time (`numFmtId="22"`)
const STYLES_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/></font><font><b/><sz val="11"/><name val="Calibri"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFEDF2F7"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top/><bottom style="thin"><color rgb="FFCBD5E1"/></bottom><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="4"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1"/><xf numFmtId="14" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/><xf numFmtId="22" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs></styleSheet>"#;

#[allow(clippy::too_many_lines)]
fn render_worksheet_xml(
    sheet: &SheetBuilder,
    date_system: DateSystem,
    sst: &mut SharedStringsBuilder,
) -> String {
    let mut out = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#,
    );

    let max_row = u32::try_from(sheet.rows.len()).unwrap_or(u32::MAX);
    let max_col = sheet
        .rows
        .iter()
        .map(|r| u32::try_from(r.cells.len()).unwrap_or(u32::MAX))
        .max()
        .unwrap_or(0);

    if max_row > 0 && max_col > 0 {
        let end = CellCoord::new(max_row, max_col).to_a1();
        let _ = write!(out, r#"<dimension ref="A1:{end}"/>"#);
    }

    if sheet.freeze_header {
        out.push_str(
            r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>"#,
        );
    }

    // Compute column widths (explicit overrides take precedence over auto_fit).
    let mut col_widths = BTreeMap::new();
    if sheet.auto_fit && max_col > 0 {
        for row in &sheet.rows {
            for (c_idx, cell) in row.cells.iter().enumerate() {
                let col_1based = u32::try_from(c_idx + 1).unwrap_or(u32::MAX);
                let chars = cell.estimated_char_width();
                #[allow(clippy::cast_precision_loss)]
                let width = (chars as f64 + 3.0).clamp(8.0, 60.0);
                let entry = col_widths.entry(col_1based).or_insert(8.0_f64);
                if width > *entry {
                    *entry = width;
                }
            }
        }
    }
    for (&col, &w) in &sheet.column_widths {
        col_widths.insert(col, w);
    }

    if !col_widths.is_empty() {
        out.push_str("<cols>");
        for (col, width) in col_widths {
            let _ = write!(
                out,
                r#"<col min="{col}" max="{col}" width="{width:.2}" customWidth="1"/>"#
            );
        }
        out.push_str("</cols>");
    }

    out.push_str("<sheetData>");
    for (r_idx, row) in sheet.rows.iter().enumerate() {
        let row_num = u32::try_from(r_idx + 1).unwrap_or(u32::MAX);
        let _ = write!(out, r#"<row r="{row_num}">"#);
        for (c_idx, cell) in row.cells.iter().enumerate() {
            let col_num = u32::try_from(c_idx + 1).unwrap_or(u32::MAX);
            let cell_ref = CellCoord::new(row_num, col_num).to_a1();
            render_cell_xml(&cell_ref, cell, row.is_header, date_system, sst, &mut out);
        }
        out.push_str("</row>");
    }
    out.push_str("</sheetData>");

    if !sheet.merged_cells.is_empty() {
        let _ = write!(out, r#"<mergeCells count="{}">"#, sheet.merged_cells.len());
        for range in &sheet.merged_cells {
            let _ = write!(
                out,
                r#"<mergeCell ref="{}:{}"/>"#,
                range.start.to_a1(),
                range.end.to_a1()
            );
        }
        out.push_str("</mergeCells>");
    }

    out.push_str("</worksheet>");
    out
}

fn render_cell_xml(
    cell_ref: &str,
    cell: &CellInput,
    is_header: bool,
    date_system: DateSystem,
    sst: &mut SharedStringsBuilder,
    out: &mut String,
) {
    let style_attr = if is_header { r#" s="1""# } else { "" };

    match cell {
        CellInput::Empty => {
            if is_header {
                let _ = write!(out, r#"<c r="{cell_ref}"{style_attr}/>"#);
            }
        }
        CellInput::String(s) => {
            let idx = sst.intern(s);
            let _ = write!(
                out,
                r#"<c r="{cell_ref}" t="s"{style_attr}><v>{idx}</v></c>"#
            );
        }
        CellInput::Number(n) => {
            if n.is_finite() {
                let _ = write!(out, r#"<c r="{cell_ref}"{style_attr}><v>{n}</v></c>"#);
            }
        }
        CellInput::Bool(b) => {
            let v = u8::from(*b);
            let _ = write!(out, r#"<c r="{cell_ref}" t="b"{style_attr}><v>{v}</v></c>"#);
        }
        CellInput::DateTime(dt) => {
            let serial = dt.to_excel_serial(date_system);
            let date_style = if dt.hour == 0 && dt.minute == 0 && dt.second == 0 {
                2
            } else {
                3
            };
            let _ = write!(
                out,
                r#"<c r="{cell_ref}" s="{date_style}"><v>{serial}</v></c>"#
            );
        }
        CellInput::Formula { expr, cached } => {
            let esc_expr = escape(expr);
            match cached.as_deref() {
                Some(CellInput::Number(n)) if n.is_finite() => {
                    let _ = write!(
                        out,
                        r#"<c r="{cell_ref}"{style_attr}><f>{esc_expr}</f><v>{n}</v></c>"#
                    );
                }
                Some(CellInput::String(s)) => {
                    let _ = write!(
                        out,
                        r#"<c r="{cell_ref}" t="str"{style_attr}><f>{esc_expr}</f><v>{}</v></c>"#,
                        escape(s)
                    );
                }
                Some(CellInput::Bool(b)) => {
                    let v = u8::from(*b);
                    let _ = write!(
                        out,
                        r#"<c r="{cell_ref}" t="b"{style_attr}><f>{esc_expr}</f><v>{v}</v></c>"#
                    );
                }
                _ => {
                    let _ = write!(
                        out,
                        r#"<c r="{cell_ref}"{style_attr}><f>{esc_expr}</f></c>"#
                    );
                }
            }
        }
    }
}
