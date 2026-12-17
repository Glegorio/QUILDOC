//! `WordprocessingML` (`.docx`) reading and writing support.

mod reader;
mod styles;
mod writer;

pub use reader::DocxReader;
pub use writer::DocxWriter;
