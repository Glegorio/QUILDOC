//! `SpreadsheetML` (`.xlsx`) reading and incremental streaming support.

mod reader;
mod types;

pub use reader::{XlsxStreamReader, XlsxWorkbook};
pub use types::{
    Cell, CellCoord, CellValue, DateSystem, MergedRange, Row, Sheet, SheetDimensions, SheetInfo,
    SheetState, XlsxDateTime,
};
