//! Data model for `SpreadsheetML` (`.xlsx`) workbooks, sheets, rows, cells, and dates.

use std::fmt;

/// Date epoch system configured in an XLSX workbook (`workbookPr/@date1904`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DateSystem {
    /// Standard Windows Excel 1900 date system (includes the historical 1900 leap-year offset).
    #[default]
    Epoch1900,
    /// macOS Excel 1904 date system (`0 = 1904-01-01`).
    Epoch1904,
}

/// Visibility state of a worksheet tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SheetState {
    /// Normal visible tab.
    #[default]
    Visible,
    /// Hidden tab (can be unhidden by user).
    Hidden,
    /// Very hidden tab (hidden via VBA/XML).
    VeryHidden,
}

/// Metadata for a single worksheet listed in `xl/workbook.xml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetInfo {
    /// Tab name.
    pub name: String,
    /// Numeric sheet ID from `workbook.xml`.
    pub sheet_id: u32,
    /// Relationship ID (`r:id`).
    pub rel_id: String,
    /// Resolved internal package path (e.g. `xl/worksheets/sheet1.xml`).
    pub path: String,
    /// Tab visibility state.
    pub state: SheetState,
}

/// 1-based row and column coordinate of a spreadsheet cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CellCoord {
    /// 1-based row index.
    pub row: u32,
    /// 1-based column index (`1 = A`, `2 = B`, ..., `27 = AA`).
    pub col: u32,
}

impl CellCoord {
    /// Creates a new 1-based [`CellCoord`].
    pub const fn new(row: u32, col: u32) -> Self {
        Self { row, col }
    }

    /// Parses an A1-style cell reference (e.g. `"A1"`, `"BC42"`).
    pub fn parse_a1(reference: &str) -> Option<Self> {
        let bytes = reference.as_bytes();
        let mut idx = 0usize;
        let mut col = 0u32;

        while idx < bytes.len() && bytes[idx].is_ascii_alphabetic() {
            let letter = bytes[idx].to_ascii_uppercase();
            let digit = u32::from(letter - b'A') + 1;
            col = col.checked_mul(26)?.checked_add(digit)?;
            idx += 1;
        }
        if col == 0 || idx >= bytes.len() {
            return None;
        }
        let row: u32 = reference[idx..].parse().ok()?;
        if row == 0 {
            return None;
        }
        Some(Self { row, col })
    }

    /// Formats this coordinate as an A1-style reference (e.g. `"B12"`).
    pub fn to_a1(self) -> String {
        let mut col_str = Vec::new();
        let mut c = self.col;
        while c > 0 {
            let rem = ((c - 1) % 26) as u8;
            col_str.push((b'A' + rem) as char);
            c = (c - 1) / 26;
        }
        col_str.reverse();
        let col_part: String = col_str.into_iter().collect();
        format!("{col_part}{}", self.row)
    }
}

impl fmt::Display for CellCoord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_a1())
    }
}

/// Rectangular cell range (`start..=end`), used for merged cells and declared dimensions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergedRange {
    /// Top-left cell coordinate.
    pub start: CellCoord,
    /// Bottom-right cell coordinate.
    pub end: CellCoord,
}

impl MergedRange {
    /// Parses an A1 range such as `"A1:C5"` or a single cell `"A1"`.
    pub fn parse(range: &str) -> Option<Self> {
        if let Some((a, b)) = range.split_once(':') {
            Some(Self {
                start: CellCoord::parse_a1(a)?,
                end: CellCoord::parse_a1(b)?,
            })
        } else {
            let single = CellCoord::parse_a1(range)?;
            Some(Self {
                start: single,
                end: single,
            })
        }
    }
}

/// Calendar date and time decoded from an Excel serial number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XlsxDateTime {
    /// Gregorian year (e.g. `2026`).
    pub year: i32,
    /// Month (`1..=12`).
    pub month: u8,
    /// Day of month (`1..=31`).
    pub day: u8,
    /// Hour (`0..=23`).
    pub hour: u8,
    /// Minute (`0..=59`).
    pub minute: u8,
    /// Second (`0..=59`).
    pub second: u8,
}

impl XlsxDateTime {
    /// Creates a new [`XlsxDateTime`] with explicit date and time components.
    pub const fn new(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> Self {
        Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        }
    }

    /// Creates a date-only [`XlsxDateTime`] at `00:00:00`.
    pub const fn date(year: i32, month: u8, day: u8) -> Self {
        Self::new(year, month, day, 0, 0, 0)
    }

    /// Converts this date/time to an Excel serial number under the given [`DateSystem`].
    pub fn to_excel_serial(self, system: DateSystem) -> f64 {
        let unix_days = days_from_civil(self.year, self.month, self.day);
        let serial_days = match system {
            DateSystem::Epoch1900 => {
                // Reverse of the 1900 leap-year bug offset:
                // 1900-03-01 is unix_days = -25508 -> serial 61 (unix_days + 25569).
                let raw = unix_days + 25_569;
                if raw <= 60 { raw - 1 } else { raw }
            }
            DateSystem::Epoch1904 => unix_days + 24_107,
        };
        let secs =
            f64::from(self.hour) * 3600.0 + f64::from(self.minute) * 60.0 + f64::from(self.second);
        #[allow(clippy::cast_precision_loss)]
        {
            serial_days as f64 + (secs / 86_400.0)
        }
    }

    /// Converts an Excel serial date/time number into [`XlsxDateTime`] using
    /// the workbook's [`DateSystem`] (`1900` or `1904`).
    ///
    /// Returns `None` if `serial` is non-finite, negative, or exceeds Excel's
    /// maximum supported date (`9999-12-31`, serial `2_958_465.999999`).
    pub fn from_excel_serial(serial: f64, system: DateSystem) -> Option<Self> {
        const MAX_EXCEL_SERIAL: f64 = 2_958_466.0;
        if !serial.is_finite() || serial < 0.0 || serial >= MAX_EXCEL_SERIAL {
            return None;
        }

        #[allow(clippy::cast_possible_truncation)]
        let whole_days = serial.floor() as i64;
        let frac = serial - serial.floor();

        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let total_seconds = (frac * 86_400.0).round() as u32;
        let (extra_days, day_secs) = if total_seconds >= 86_400 {
            (1i64, total_seconds - 86_400)
        } else {
            (0i64, total_seconds)
        };

        #[allow(clippy::cast_possible_truncation)]
        let hour = (day_secs / 3600) as u8;
        #[allow(clippy::cast_possible_truncation)]
        let minute = ((day_secs % 3600) / 60) as u8;
        #[allow(clippy::cast_possible_truncation)]
        let second = (day_secs % 60) as u8;

        // Days since 1970-01-01 (Unix epoch):
        // - Epoch1900: Excel serial 1 = 1900-01-01, serial 60 = fictitious 1900-02-29,
        //   serial 61 = 1900-03-01, serial 25569 = 1970-01-01.
        // - Epoch1904: Excel serial 0 = 1904-01-01, serial 24107 = 1970-01-01.
        let days_since_unix = match system {
            DateSystem::Epoch1900 => {
                let adjusted = if whole_days >= 60 {
                    whole_days - 25_569
                } else {
                    whole_days - 25_568
                };
                adjusted + extra_days
            }
            DateSystem::Epoch1904 => whole_days - 24_107 + extra_days,
        };

        let (year, month, day) = civil_from_days(days_since_unix);
        Some(Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
        })
    }
}

impl fmt::Display for XlsxDateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}

/// Howard Hinnant's civil-from-days algorithm converting days since `1970-01-01`
/// to Gregorian `(year, month, day)`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]
fn civil_from_days(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year as i32, m as u8, d as u8)
}

/// Howard Hinnant's days-from-civil algorithm converting Gregorian `(year, month, day)`
/// to days since `1970-01-01`.
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Typed value of a spreadsheet cell.
#[derive(Debug, Clone, PartialEq)]
pub enum CellValue {
    /// Empty cell (no value).
    Empty,
    /// String value (from shared strings, inline string, or formula string cache).
    String(String),
    /// Numeric IEEE-754 floating-point value.
    Number(f64),
    /// Boolean value.
    Bool(bool),
    /// Date/time decoded from a numeric cell whose number format is date/time.
    DateTime(XlsxDateTime),
    /// Spreadsheet error value (e.g. `#DIV/0!`, `#N/A`, `#REF!`).
    Error(String),
    /// Formula present with no cached value available (the library does not recalculate formulas).
    FormulaUncached(String),
}

/// A single cell within a worksheet [`Row`].
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// 1-based coordinate of this cell.
    pub coord: CellCoord,
    /// Decoded value.
    pub value: CellValue,
    /// Raw formula expression, if this cell contains a formula.
    pub formula: Option<String>,
    /// Optional 0-based style index (`s` attribute referencing `cellXfs`).
    pub style_index: Option<u32>,
}

impl Cell {
    /// Returns `true` if the cell value is [`CellValue::Empty`].
    pub const fn is_empty(&self) -> bool {
        matches!(self.value, CellValue::Empty)
    }

    /// Returns the string slice if this cell holds [`CellValue::String`].
    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            CellValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns the numeric value if this cell holds [`CellValue::Number`].
    pub const fn as_f64(&self) -> Option<f64> {
        match self.value {
            CellValue::Number(n) => Some(n),
            _ => None,
        }
    }

    /// Returns the boolean value if this cell holds [`CellValue::Bool`].
    pub const fn as_bool(&self) -> Option<bool> {
        match self.value {
            CellValue::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// Returns the date/time if this cell holds [`CellValue::DateTime`].
    pub const fn as_datetime(&self) -> Option<XlsxDateTime> {
        match self.value {
            CellValue::DateTime(dt) => Some(dt),
            _ => None,
        }
    }

    /// Formats the cell value into a human-readable string (useful for display and debugging).
    pub fn to_display_string(&self) -> String {
        match &self.value {
            CellValue::Empty => String::new(),
            CellValue::String(s) | CellValue::Error(s) => s.clone(),
            CellValue::Number(n) => n.to_string(),
            CellValue::Bool(b) => b.to_string(),
            CellValue::DateTime(dt) => dt.to_string(),
            CellValue::FormulaUncached(expr) => format!("={expr}"),
        }
    }
}

/// A single worksheet row yielded by [`crate::xlsx::XlsxWorkbook::read_sheet`]
/// or incrementally by [`crate::xlsx::XlsxStreamReader`].
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// 1-based row index.
    pub index: u32,
    /// Cells present in this row, in document order.
    pub cells: Vec<Cell>,
}

impl Row {
    /// Looks up a cell by its 1-based column index (`1 = A`, `2 = B`, ...).
    pub fn get(&self, col_1based: u32) -> Option<&Cell> {
        self.cells.iter().find(|c| c.coord.col == col_1based)
    }

    /// Returns all cell values formatted as display strings in document order.
    pub fn texts(&self) -> Vec<String> {
        self.cells.iter().map(Cell::to_display_string).collect()
    }
}

/// Declared and actual dimensions of a worksheet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SheetDimensions {
    /// Range declared by `<dimension ref="..."/>`, if present.
    pub declared: Option<MergedRange>,
    /// Highest 1-based row index actually observed.
    pub actual_rows: u32,
    /// Highest 1-based column index actually observed.
    pub actual_cols: u32,
}

/// Materialized worksheet returned by [`crate::xlsx::XlsxWorkbook::read_sheet`].
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    /// Worksheet tab metadata.
    pub info: SheetInfo,
    /// Declared and observed dimensions.
    pub dimensions: SheetDimensions,
    /// Merged cell ranges in this sheet.
    pub merged_cells: Vec<MergedRange>,
    /// Materialized rows.
    pub rows: Vec<Row>,
}
