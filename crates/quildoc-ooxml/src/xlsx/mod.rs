//! `SpreadsheetML` (`.xlsx`) reading, writing, and incremental streaming support.

mod reader;
mod types;
mod writer;

pub use reader::{XlsxStreamReader, XlsxWorkbook};
pub use types::{
    Cell, CellCoord, CellValue, DateSystem, MergedRange, Row, Sheet, SheetDimensions, SheetInfo,
    SheetState, XlsxDateTime,
};
pub use writer::{CellInput, IntoRow, SheetBuilder, Workbook, XlsxWriter};
