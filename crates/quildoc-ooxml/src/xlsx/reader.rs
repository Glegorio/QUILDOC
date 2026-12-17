//! XLSX workbook reader and incremental streaming row iterator (`XlsxStreamReader`).
//!
//! # Memory model (RF-005)
//!
//! [`XlsxWorkbook`] loads global workbook metadata (`xl/workbook.xml`,
//! `xl/styles.xml`, and `xl/sharedStrings.xml`) once when opening the archive.
//! Therefore, baseline memory is proportional to the shared-strings table and
//! workbook styles.
//!
//! [`XlsxStreamReader`] streams rows directly from the worksheet XML entry
//! without materializing all rows in memory, making it suitable for large
//! spreadsheets when iterating row-by-row or stopping early.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufReader, Cursor, Read, Seek, Take};

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use quildoc_ir::{Diagnostic, DiagnosticCode, Diagnostics};
use zip::read::ZipFile;

use crate::error::OoxmlError;
use crate::limits::SecurityLimits;
use crate::package::{OoxmlPackage, resolve_target};
use crate::xlsx::types::{
    Cell, CellCoord, CellValue, DateSystem, MergedRange, Row, Sheet, SheetDimensions, SheetInfo,
    SheetState, XlsxDateTime,
};
use crate::xml_util::{attr_value, local_name, push_depth};

const REL_WORKBOOK: &str = "/officeDocument";
const REL_SHARED_STRINGS: &str = "/sharedStrings";
const REL_STYLES: &str = "/styles";

/// High-level reader for `SpreadsheetML` (`.xlsx`) workbooks.
pub struct XlsxWorkbook<R: Read + Seek> {
    pkg: OoxmlPackage<R>,
    sheets: Vec<SheetInfo>,
    date_system: DateSystem,
    shared_strings: Vec<String>,
    date_style_indices: BTreeSet<u32>,
}

impl XlsxWorkbook<std::fs::File> {
    /// Opens an `.xlsx` workbook directly from a filesystem path using default [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Io`] if the file cannot be opened, or another
    /// [`OoxmlError`] if the workbook is malformed or exceeds default limits.
    pub fn open_file(path: impl AsRef<std::path::Path>) -> Result<Self, OoxmlError> {
        Self::open_file_with_limits(path, SecurityLimits::default())
    }

    /// Opens an `.xlsx` workbook directly from a filesystem path with custom [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::Io`] on filesystem error, [`OoxmlError::SecurityLimitExceeded`]
    /// if `limits` are breached, or [`OoxmlError::Zip`] / [`OoxmlError::Xml`] on invalid content.
    pub fn open_file_with_limits(
        path: impl AsRef<std::path::Path>,
        limits: SecurityLimits,
    ) -> Result<Self, OoxmlError> {
        let file = std::fs::File::open(path)?;
        Self::open_with_limits(file, limits)
    }
}

impl<'a> XlsxWorkbook<Cursor<&'a [u8]>> {
    /// Opens an XLSX workbook from an in-memory byte slice using default [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError`] if `bytes` is not a valid `.xlsx` package or
    /// exceeds default security limits.
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, OoxmlError> {
        Self::from_bytes_with_limits(bytes, SecurityLimits::default())
    }

    /// Opens an XLSX workbook from an in-memory byte slice with custom [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::SecurityLimitExceeded`] if `limits` are breached,
    /// or [`OoxmlError::Zip`] / [`OoxmlError::Xml`] / [`OoxmlError::InvalidPath`] on invalid input.
    pub fn from_bytes_with_limits(
        bytes: &'a [u8],
        limits: SecurityLimits,
    ) -> Result<Self, OoxmlError> {
        let pkg = OoxmlPackage::from_bytes(bytes, limits)?;
        Self::from_package(pkg)
    }
}

impl<R: Read + Seek> XlsxWorkbook<R> {
    /// Opens an XLSX workbook from a seekable reader using default [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError`] if the archive is malformed, missing `xl/workbook.xml`,
    /// or exceeds default security limits.
    pub fn open(reader: R) -> Result<Self, OoxmlError> {
        Self::open_with_limits(reader, SecurityLimits::default())
    }

    /// Opens an XLSX workbook from a seekable reader with custom [`SecurityLimits`].
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::SecurityLimitExceeded`] if `limits` are breached,
    /// or [`OoxmlError::Zip`] / [`OoxmlError::Xml`] / [`OoxmlError::MissingPart`] on failure.
    pub fn open_with_limits(reader: R, limits: SecurityLimits) -> Result<Self, OoxmlError> {
        let pkg = OoxmlPackage::open(reader, limits)?;
        Self::from_package(pkg)
    }

    fn from_package(mut pkg: OoxmlPackage<R>) -> Result<Self, OoxmlError> {
        let max_depth = pkg.limits().max_xml_depth;
        let root_rels = pkg.root_relationships()?;

        let wb_part = root_rels
            .find_by_type_suffix(REL_WORKBOOK)
            .map(|rel| resolve_target("", &rel.target))
            .transpose()?
            .unwrap_or_else(|| "xl/workbook.xml".to_owned());

        let wb_bytes = pkg.read_part(&wb_part)?;
        let wb_rels = pkg.part_relationships(&wb_part)?;

        let (sheets, date_system) = parse_workbook_xml(&wb_bytes, &wb_part, &wb_rels, max_depth)?;

        // Load shared strings if present (global table required to resolve `t="s"` cells).
        let shared_strings = if let Some(ss_rel) = wb_rels.find_by_type_suffix(REL_SHARED_STRINGS)
            && !ss_rel.is_external
        {
            let ss_path = resolve_target(&wb_part, &ss_rel.target)?;
            if let Some(ss_bytes) = pkg.read_part_optional(&ss_path)? {
                parse_shared_strings(&ss_bytes, &ss_path, max_depth)?
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        // Load styles.xml to identify which `cellXfs` indices use date/time number formats.
        let date_style_indices = if let Some(st_rel) = wb_rels.find_by_type_suffix(REL_STYLES)
            && !st_rel.is_external
        {
            let st_path = resolve_target(&wb_part, &st_rel.target)?;
            if let Some(st_bytes) = pkg.read_part_optional(&st_path)? {
                parse_date_style_indices(&st_bytes, &st_path, max_depth)?
            } else {
                BTreeSet::new()
            }
        } else {
            BTreeSet::new()
        };

        Ok(Self {
            pkg,
            sheets,
            date_system,
            shared_strings,
            date_style_indices,
        })
    }

    /// Returns metadata for all worksheets in workbook order.
    pub fn sheets(&self) -> &[SheetInfo] {
        &self.sheets
    }

    /// Returns the workbook's [`DateSystem`] (`Epoch1900` or `Epoch1904`).
    pub const fn date_system(&self) -> DateSystem {
        self.date_system
    }

    /// Returns the number of entries loaded from `sharedStrings.xml`.
    pub fn shared_strings_len(&self) -> usize {
        self.shared_strings.len()
    }

    /// Materializes a worksheet by name into a [`Sheet`].
    ///
    /// For very large worksheets, prefer [`XlsxWorkbook::stream_sheet`] to
    /// process rows incrementally without holding all rows in memory.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::MissingPart`] if no sheet named `name` exists,
    /// [`OoxmlError::SecurityLimitExceeded`] if worksheet size or XML depth
    /// limits are exceeded, or [`OoxmlError::Xml`] on malformed worksheet XML.
    pub fn read_sheet(&mut self, name: &str) -> Result<(Sheet, Diagnostics), OoxmlError> {
        let info = self
            .sheets
            .iter()
            .find(|s| s.name == name)
            .cloned()
            .ok_or_else(|| OoxmlError::MissingPart {
                part: format!("sheet:{name}"),
            })?;

        let mut rows = Vec::new();
        let (dimensions, merged_cells, diagnostics) = {
            let mut stream = self.stream_sheet(name)?;
            while let Some(row_res) = stream.next_row() {
                rows.push(row_res?);
            }
            (
                stream.dimensions(),
                stream.merged_cells().to_vec(),
                stream.into_diagnostics(),
            )
        };

        Ok((
            Sheet {
                info,
                dimensions,
                merged_cells,
                rows,
            },
            diagnostics,
        ))
    }

    /// Opens an incremental row reader ([`XlsxStreamReader`]) for a single worksheet by name.
    ///
    /// # Errors
    ///
    /// Returns [`OoxmlError::MissingPart`] if no sheet named `name` exists or
    /// its target XML part is missing, or [`OoxmlError::SecurityLimitExceeded`]
    /// if the worksheet entry exceeds configured size or ratio limits.
    pub fn stream_sheet(&mut self, name: &str) -> Result<XlsxStreamReader<'_, R>, OoxmlError> {
        let sheet_path = self
            .sheets
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.path.clone())
            .ok_or_else(|| OoxmlError::MissingPart {
                part: format!("sheet:{name}"),
            })?;

        let max_depth = self.pkg.limits().max_xml_depth;
        let max_part_bytes = self.pkg.limits().max_part_bytes;
        let stream = self.pkg.open_part_stream(&sheet_path)?;
        let reader = Reader::from_reader(BufReader::new(stream));

        Ok(XlsxStreamReader {
            part: sheet_path,
            reader,
            buf: Vec::new(),
            depth: 0,
            max_depth,
            max_part_bytes,
            date_system: self.date_system,
            shared_strings: &self.shared_strings,
            date_style_indices: &self.date_style_indices,
            dimensions: SheetDimensions::default(),
            merged_cells: Vec::new(),
            diagnostics: Diagnostics::new(),
            finished: false,
            last_row_index: 0,
        })
    }
}

/// Incremental streaming row reader for a single XLSX worksheet (RF-005).
///
/// Rows are parsed lazily from the underlying ZIP deflate stream one at a time.
/// Dropping the reader stops parsing immediately without reading the rest of the sheet.
pub struct XlsxStreamReader<'a, R: Read> {
    part: String,
    reader: Reader<BufReader<Take<ZipFile<'a, R>>>>,
    buf: Vec<u8>,
    depth: usize,
    max_depth: usize,
    max_part_bytes: u64,
    date_system: DateSystem,
    shared_strings: &'a [String],
    date_style_indices: &'a BTreeSet<u32>,
    dimensions: SheetDimensions,
    merged_cells: Vec<MergedRange>,
    diagnostics: Diagnostics,
    finished: bool,
    last_row_index: u32,
}

impl<R: Read> XlsxStreamReader<'_, R> {
    /// Reads and returns the next [`Row`] from the worksheet, or `None` at EOF.
    ///
    /// Parsing errors are propagated as `Some(Err(OoxmlError))` and stop further iteration.
    pub fn next_row(&mut self) -> Option<Result<Row, OoxmlError>> {
        if self.finished {
            return None;
        }
        match self.read_next_row_inner() {
            Ok(Some(row)) => Some(Ok(row)),
            Ok(None) => {
                self.finished = true;
                None
            }
            Err(err) => {
                self.finished = true;
                Some(Err(err))
            }
        }
    }

    /// Returns declared and observed dimensions parsed so far.
    pub const fn dimensions(&self) -> SheetDimensions {
        self.dimensions
    }

    /// Returns merged cell ranges parsed so far (in OOXML, `<mergeCells>` usually
    /// appears after `<sheetData>`, so this is populated once EOF is reached).
    pub fn merged_cells(&self) -> &[MergedRange] {
        &self.merged_cells
    }

    /// Returns non-fatal diagnostics collected while streaming.
    pub const fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }

    /// Consumes the stream reader and returns its collected [`Diagnostics`].
    pub fn into_diagnostics(self) -> Diagnostics {
        self.diagnostics
    }

    fn read_next_row_inner(&mut self) -> Result<Option<Row>, OoxmlError> {
        loop {
            self.buf.clear();
            let event = self
                .reader
                .read_event_into(&mut self.buf)
                .map_err(|source| OoxmlError::Xml {
                    part: self.part.clone(),
                    source,
                })?;

            // Check if the byte-limited Take reader exceeded max_part_bytes.
            if self.reader.buffer_position() > self.max_part_bytes {
                return Err(OoxmlError::SecurityLimitExceeded {
                    limit: "max_part_bytes",
                    details: format!(
                        "worksheet '{}' exceeded limit of {} bytes",
                        self.part, self.max_part_bytes
                    ),
                });
            }

            match event {
                Event::Start(e) => {
                    push_depth(&mut self.depth, self.max_depth, &self.part)?;
                    let qname = e.name();
                    let local = local_name(qname.as_ref());
                    match local {
                        b"dimension" => {
                            if let Some(r) = attr_value(&e, b"ref", &self.part)? {
                                self.dimensions.declared = MergedRange::parse(&r);
                            }
                        }
                        b"mergeCell" => {
                            if let Some(r) = attr_value(&e, b"ref", &self.part)?
                                && let Some(range) = MergedRange::parse(&r)
                            {
                                self.merged_cells.push(range);
                            }
                        }
                        b"row" => {
                            let row_idx = attr_value(&e, b"r", &self.part)?
                                .and_then(|v| v.parse::<u32>().ok())
                                .unwrap_or(self.last_row_index + 1);
                            self.last_row_index = row_idx;
                            let row = self.parse_row(row_idx)?;
                            self.dimensions.actual_rows =
                                self.dimensions.actual_rows.max(row.index);
                            for cell in &row.cells {
                                self.dimensions.actual_cols =
                                    self.dimensions.actual_cols.max(cell.coord.col);
                            }
                            return Ok(Some(row));
                        }
                        _ => {}
                    }
                }
                Event::Empty(e) => {
                    let qname = e.name();
                    match local_name(qname.as_ref()) {
                        b"dimension" => {
                            if let Some(r) = attr_value(&e, b"ref", &self.part)? {
                                self.dimensions.declared = MergedRange::parse(&r);
                            }
                        }
                        b"mergeCell" => {
                            if let Some(r) = attr_value(&e, b"ref", &self.part)?
                                && let Some(range) = MergedRange::parse(&r)
                            {
                                self.merged_cells.push(range);
                            }
                        }
                        b"row" => {
                            let row_idx = attr_value(&e, b"r", &self.part)?
                                .and_then(|v| v.parse::<u32>().ok())
                                .unwrap_or(self.last_row_index + 1);
                            self.last_row_index = row_idx;
                            self.dimensions.actual_rows = self.dimensions.actual_rows.max(row_idx);
                            return Ok(Some(Row {
                                index: row_idx,
                                cells: Vec::new(),
                            }));
                        }
                        _ => {}
                    }
                }
                Event::End(_) => {
                    self.depth = self.depth.saturating_sub(1);
                }
                Event::Eof => return Ok(None),
                _ => {}
            }
        }
    }

    #[allow(clippy::too_many_lines)]
    fn parse_row(&mut self, row_index: u32) -> Result<Row, OoxmlError> {
        let mut cells = Vec::new();
        let mut next_col = 1u32;

        // Current cell state.
        let mut in_cell = false;
        let mut cell_coord = CellCoord::new(row_index, 1);
        let mut cell_type: Option<String> = None;
        let mut cell_style: Option<u32> = None;
        let mut raw_value: Option<String> = None;
        let mut inline_str = String::new();
        let mut formula: Option<String> = None;
        let mut in_value = false;
        let mut in_formula = false;
        let mut in_inline_text = false;

        loop {
            self.buf.clear();
            let event = self
                .reader
                .read_event_into(&mut self.buf)
                .map_err(|source| OoxmlError::Xml {
                    part: self.part.clone(),
                    source,
                })?;

            if self.reader.buffer_position() > self.max_part_bytes {
                return Err(OoxmlError::SecurityLimitExceeded {
                    limit: "max_part_bytes",
                    details: format!(
                        "worksheet '{}' exceeded limit of {} bytes",
                        self.part, self.max_part_bytes
                    ),
                });
            }

            match event {
                Event::Start(e) => {
                    push_depth(&mut self.depth, self.max_depth, &self.part)?;
                    let qname = e.name();
                    match local_name(qname.as_ref()) {
                        b"c" => {
                            in_cell = true;
                            cell_coord = attr_value(&e, b"r", &self.part)?
                                .and_then(|r| CellCoord::parse_a1(&r))
                                .unwrap_or(CellCoord::new(row_index, next_col));
                            next_col = cell_coord.col + 1;
                            cell_type = attr_value(&e, b"t", &self.part)?;
                            cell_style = attr_value(&e, b"s", &self.part)?
                                .and_then(|v| v.parse::<u32>().ok());
                            raw_value = None;
                            inline_str.clear();
                            formula = None;
                        }
                        b"v" if in_cell => {
                            in_value = true;
                            raw_value = Some(String::new());
                        }
                        b"f" if in_cell => {
                            in_formula = true;
                            formula = Some(String::new());
                        }
                        b"t" if in_cell => {
                            in_inline_text = true;
                        }
                        _ => {}
                    }
                }
                Event::Empty(e) => {
                    let qname = e.name();
                    match local_name(qname.as_ref()) {
                        b"c" => {
                            let coord = attr_value(&e, b"r", &self.part)?
                                .and_then(|r| CellCoord::parse_a1(&r))
                                .unwrap_or(CellCoord::new(row_index, next_col));
                            next_col = coord.col + 1;
                            let style_index = attr_value(&e, b"s", &self.part)?
                                .and_then(|v| v.parse::<u32>().ok());
                            cells.push(Cell {
                                coord,
                                value: CellValue::Empty,
                                formula: None,
                                style_index,
                            });
                        }
                        b"f" if in_cell => {
                            formula = Some(String::new());
                        }
                        _ => {}
                    }
                }
                Event::Text(e) => {
                    if in_value || in_formula || in_inline_text {
                        let text = e.unescape().map_err(|source| OoxmlError::Xml {
                            part: self.part.clone(),
                            source,
                        })?;
                        if in_value {
                            if let Some(val) = raw_value.as_mut() {
                                val.push_str(&text);
                            }
                        } else if in_formula {
                            if let Some(f) = formula.as_mut() {
                                f.push_str(&text);
                            }
                        } else if in_inline_text {
                            inline_str.push_str(&text);
                        }
                    }
                }
                Event::End(e) => {
                    self.depth = self.depth.saturating_sub(1);
                    let qname = e.name();
                    match local_name(qname.as_ref()) {
                        b"v" => in_value = false,
                        b"f" => in_formula = false,
                        b"t" => in_inline_text = false,
                        b"c" if in_cell => {
                            let value = decode_cell_value(
                                cell_type.as_deref(),
                                raw_value.as_deref(),
                                &inline_str,
                                formula.as_deref(),
                                cell_style,
                                self.shared_strings,
                                self.date_style_indices,
                                self.date_system,
                                cell_coord,
                                &self.part,
                                &mut self.diagnostics,
                            );
                            cells.push(Cell {
                                coord: cell_coord,
                                value,
                                formula: formula.take(),
                                style_index: cell_style,
                            });
                            in_cell = false;
                        }
                        b"row" => {
                            return Ok(Row {
                                index: row_index,
                                cells,
                            });
                        }
                        _ => {}
                    }
                }
                Event::Eof => {
                    return Ok(Row {
                        index: row_index,
                        cells,
                    });
                }
                _ => {}
            }
        }
    }
}

impl<R: Read> Iterator for XlsxStreamReader<'_, R> {
    type Item = Result<Row, OoxmlError>;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_row()
    }
}

#[allow(clippy::too_many_arguments)]
fn decode_cell_value(
    cell_type: Option<&str>,
    raw_value: Option<&str>,
    inline_str: &str,
    formula: Option<&str>,
    style_index: Option<u32>,
    shared_strings: &[String],
    date_style_indices: &BTreeSet<u32>,
    date_system: DateSystem,
    coord: CellCoord,
    part: &str,
    diagnostics: &mut Diagnostics,
) -> CellValue {
    match cell_type {
        Some("s") => {
            if let Some(idx_str) = raw_value
                && let Ok(idx) = idx_str.trim().parse::<usize>()
                && let Some(s) = shared_strings.get(idx)
            {
                return CellValue::String(s.clone());
            }
            CellValue::Empty
        }
        Some("inlineStr") => CellValue::String(inline_str.to_owned()),
        Some("str") => match raw_value {
            Some(v) => CellValue::String(v.to_owned()),
            None => handle_missing_value(formula, coord, part, diagnostics),
        },
        Some("b") => match raw_value.map(str::trim) {
            Some("1" | "true" | "TRUE") => CellValue::Bool(true),
            Some("0" | "false" | "FALSE") => CellValue::Bool(false),
            _ => handle_missing_value(formula, coord, part, diagnostics),
        },
        Some("e") => CellValue::Error(raw_value.unwrap_or("#ERROR!").to_owned()),
        _ => {
            if let Some(raw) = raw_value
                && let Ok(num) = raw.trim().parse::<f64>()
            {
                if let Some(s_idx) = style_index
                    && date_style_indices.contains(&s_idx)
                    && let Some(dt) = XlsxDateTime::from_excel_serial(num, date_system)
                {
                    return CellValue::DateTime(dt);
                }
                return CellValue::Number(num);
            }
            handle_missing_value(formula, coord, part, diagnostics)
        }
    }
}

fn handle_missing_value(
    formula: Option<&str>,
    coord: CellCoord,
    part: &str,
    diagnostics: &mut Diagnostics,
) -> CellValue {
    if let Some(expr) = formula {
        diagnostics.push(
            Diagnostic::warning(
                DiagnosticCode::UncachedFormula,
                format!("formula at {coord} has no cached value"),
            )
            .with_location(part),
        );
        CellValue::FormulaUncached(expr.to_owned())
    } else {
        CellValue::Empty
    }
}

fn parse_workbook_xml(
    bytes: &[u8],
    wb_part: &str,
    wb_rels: &crate::package::Relationships,
    max_depth: usize,
) -> Result<(Vec<SheetInfo>, DateSystem), OoxmlError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut sheets = Vec::new();
    let mut date_system = DateSystem::Epoch1900;

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, wb_part)?;
                handle_workbook_tag(&e, wb_part, wb_rels, &mut sheets, &mut date_system)?;
            }
            Ok(Event::Empty(e)) => {
                handle_workbook_tag(&e, wb_part, wb_rels, &mut sheets, &mut date_system)?;
            }
            Ok(Event::End(_)) => {
                depth = depth.saturating_sub(1);
            }
            Ok(Event::Eof) => break,
            Err(source) => {
                return Err(OoxmlError::Xml {
                    part: wb_part.to_owned(),
                    source,
                });
            }
            _ => {}
        }
    }

    Ok((sheets, date_system))
}

fn handle_workbook_tag(
    e: &BytesStart<'_>,
    wb_part: &str,
    wb_rels: &crate::package::Relationships,
    sheets: &mut Vec<SheetInfo>,
    date_system: &mut DateSystem,
) -> Result<(), OoxmlError> {
    let qname = e.name();
    match local_name(qname.as_ref()) {
        b"workbookPr" => {
            if let Some(d1904) = attr_value(e, b"date1904", wb_part)?
                && (d1904 == "1" || d1904.eq_ignore_ascii_case("true"))
            {
                *date_system = DateSystem::Epoch1904;
            }
        }
        b"sheet" => {
            let name = attr_value(e, b"name", wb_part)?.unwrap_or_default();
            let sheet_id = attr_value(e, b"sheetId", wb_part)?
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let rel_id = attr_value(e, b"id", wb_part)?.unwrap_or_default();
            let state = match attr_value(e, b"state", wb_part)?.as_deref() {
                Some("hidden") => SheetState::Hidden,
                Some("veryHidden") => SheetState::VeryHidden,
                _ => SheetState::Visible,
            };

            if let Some(rel) = wb_rels.get(&rel_id)
                && !rel.is_external
            {
                let path = resolve_target(wb_part, &rel.target)?;
                sheets.push(SheetInfo {
                    name,
                    sheet_id,
                    rel_id,
                    path,
                    state,
                });
            }
        }
        _ => {}
    }
    Ok(())
}

fn parse_shared_strings(
    bytes: &[u8],
    part: &str,
    max_depth: usize,
) -> Result<Vec<String>, OoxmlError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut strings = Vec::new();

    let mut in_si = false;
    let mut in_t = false;
    let mut in_rph = false;
    let mut current = String::new();

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, part)?;
                let qname = e.name();
                match local_name(qname.as_ref()) {
                    b"si" => {
                        in_si = true;
                        current.clear();
                    }
                    b"rPh" => in_rph = true,
                    b"t" if in_si && !in_rph => in_t = true,
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                if local_name(e.name().as_ref()) == b"si" {
                    strings.push(String::new());
                }
            }
            Ok(Event::Text(e)) => {
                if in_t {
                    let decoded = e.unescape().map_err(|source| OoxmlError::Xml {
                        part: part.to_owned(),
                        source,
                    })?;
                    current.push_str(&decoded);
                }
            }
            Ok(Event::End(e)) => {
                depth = depth.saturating_sub(1);
                let qname = e.name();
                match local_name(qname.as_ref()) {
                    b"t" => in_t = false,
                    b"rPh" => in_rph = false,
                    b"si" if in_si => {
                        strings.push(std::mem::take(&mut current));
                        in_si = false;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(source) => {
                return Err(OoxmlError::Xml {
                    part: part.to_owned(),
                    source,
                });
            }
            _ => {}
        }
    }

    Ok(strings)
}

/// Parses `xl/styles.xml` and returns the set of 0-based `cellXfs` indices
/// whose `numFmtId` corresponds to a built-in or custom date/time format.
fn parse_date_style_indices(
    bytes: &[u8],
    part: &str,
    max_depth: usize,
) -> Result<BTreeSet<u32>, OoxmlError> {
    let mut reader = Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut depth = 0usize;

    let mut custom_formats: BTreeMap<u32, String> = BTreeMap::new();
    let mut cell_xfs_num_fmts: Vec<u32> = Vec::new();
    let mut in_cell_xfs = false;

    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                push_depth(&mut depth, max_depth, part)?;
                let qname = e.name();
                match local_name(qname.as_ref()) {
                    b"cellXfs" => in_cell_xfs = true,
                    b"numFmt" => record_num_fmt(&e, part, &mut custom_formats)?,
                    b"xf" if in_cell_xfs => record_xf(&e, part, &mut cell_xfs_num_fmts)?,
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let qname = e.name();
                match local_name(qname.as_ref()) {
                    b"numFmt" => record_num_fmt(&e, part, &mut custom_formats)?,
                    b"xf" if in_cell_xfs => record_xf(&e, part, &mut cell_xfs_num_fmts)?,
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                depth = depth.saturating_sub(1);
                if local_name(e.name().as_ref()) == b"cellXfs" {
                    in_cell_xfs = false;
                }
            }
            Ok(Event::Eof) => break,
            Err(source) => {
                return Err(OoxmlError::Xml {
                    part: part.to_owned(),
                    source,
                });
            }
            _ => {}
        }
    }

    let mut date_indices = BTreeSet::new();
    for (idx, num_fmt_id) in cell_xfs_num_fmts.into_iter().enumerate() {
        let is_date = is_builtin_date_num_fmt(num_fmt_id)
            || custom_formats
                .get(&num_fmt_id)
                .is_some_and(|code| is_custom_date_format(code));
        if is_date && let Ok(idx_u32) = u32::try_from(idx) {
            date_indices.insert(idx_u32);
        }
    }

    Ok(date_indices)
}

fn record_num_fmt(
    e: &BytesStart<'_>,
    part: &str,
    custom_formats: &mut BTreeMap<u32, String>,
) -> Result<(), OoxmlError> {
    if let (Some(id_str), Some(code)) = (
        attr_value(e, b"numFmtId", part)?,
        attr_value(e, b"formatCode", part)?,
    ) && let Ok(id) = id_str.parse::<u32>()
    {
        custom_formats.insert(id, code);
    }
    Ok(())
}

fn record_xf(
    e: &BytesStart<'_>,
    part: &str,
    cell_xfs_num_fmts: &mut Vec<u32>,
) -> Result<(), OoxmlError> {
    let fmt_id = attr_value(e, b"numFmtId", part)?
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0);
    cell_xfs_num_fmts.push(fmt_id);
    Ok(())
}

/// Built-in OOXML date/time `numFmtId` values (`14..=22` and `45..=47`).
const fn is_builtin_date_num_fmt(id: u32) -> bool {
    matches!(id, 14..=22 | 45..=47)
}

/// Heuristic check for custom Excel date/time format strings (ignoring quoted literals and `[...]` tokens).
fn is_custom_date_format(code: &str) -> bool {
    let mut in_quotes = false;
    let mut in_brackets = false;
    let mut escaped = false;

    for ch in code.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => in_quotes = !in_quotes,
            '[' if !in_quotes => in_brackets = true,
            ']' if !in_quotes => in_brackets = false,
            c if !in_quotes && !in_brackets => {
                if matches!(c, 'y' | 'Y' | 'd' | 'D' | 'h' | 'H' | 's' | 'S') {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
