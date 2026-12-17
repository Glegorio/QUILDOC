//! Integration tests for `quildoc-ooxml` XLSX reading and incremental streaming.

use std::fmt::Write as _;
use std::io::{Cursor, Write};

use quildoc_ir::DiagnosticCode;
use quildoc_ooxml::{
    CellCoord, CellValue, DateSystem, MergedRange, SheetState, XlsxDateTime, XlsxWorkbook,
};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for &(name, data) in entries {
            writer.start_file(name, options).expect("start zip entry");
            writer.write_all(data).expect("write zip entry");
        }
        writer.finish().expect("finish zip");
    }
    cursor.into_inner()
}

fn sample_xlsx(date_1904: bool) -> Vec<u8> {
    let root_rels = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let wb_pr = if date_1904 {
        r#"<workbookPr date1904="1"/>"#
    } else {
        "<workbookPr/>"
    };
    let workbook_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"
          xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  {wb_pr}
  <sheets>
    <sheet name="Vendas" sheetId="1" r:id="rId1"/>
    <sheet name="Oculta" sheetId="2" state="hidden" r:id="rId2"/>
  </sheets>
</workbook>"#
    );

    let wb_rels = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet2.xml"/>
  <Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>
  <Relationship Id="rId4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

    let shared_strings = r#"<?xml version="1.0" encoding="UTF-8"?>
<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="2" uniqueCount="2">
  <si><t>Produto</t></si>
  <si><r><t>Café </t></r><r><t>Especial</t></r></si>
</sst>"#
        .as_bytes();

    let styles_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <numFmts count="1">
    <numFmt numFmtId="164" formatCode="yyyy-mm-dd hh:mm"/>
  </numFmts>
  <cellXfs count="3">
    <xf numFmtId="0"/>
    <xf numFmtId="14"/>
    <xf numFmtId="164"/>
  </cellXfs>
</styleSheet>"#;

    // 45658 in 1900 epoch = 2025-01-01; 0 in 1904 epoch = 1904-01-01.
    let date_serial = if date_1904 { "0.5" } else { "45658.5" };
    let sheet1_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <dimension ref="A1:G2"/>
  <sheetData>
    <row r="1">
      <c r="A1" t="s"><v>0</v></c>
      <c r="B1" t="inlineStr"><is><t>Qtd</t></is></c>
    </row>
    <row r="2">
      <c r="A2" t="s"><v>1</v></c>
      <c r="B2"><v>42.5</v></c>
      <c r="C2" t="b"><v>1</v></c>
      <c r="D2" s="2"><v>{date_serial}</v></c>
      <c r="E2" t="e"><v>#DIV/0!</v></c>
      <c r="F2"><f>SUM(B2:B2)</f><v>42.5</v></c>
      <c r="G2"><f>A2&amp;"!"</f></c>
    </row>
  </sheetData>
  <mergeCells count="1">
    <mergeCell ref="A1:A1"/>
  </mergeCells>
</worksheet>"#
    );

    let sheet2_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
    <row r="1"><c r="A1" t="inlineStr"><is><t>Secret</t></is></c></row>
  </sheetData>
</worksheet>"#;

    build_zip(&[
        ("_rels/.rels", root_rels),
        ("xl/workbook.xml", workbook_xml.as_bytes()),
        ("xl/_rels/workbook.xml.rels", wb_rels),
        ("xl/sharedStrings.xml", shared_strings),
        ("xl/styles.xml", styles_xml),
        ("xl/worksheets/sheet1.xml", sheet1_xml.as_bytes()),
        ("xl/worksheets/sheet2.xml", sheet2_xml),
    ])
}

#[test]
fn parses_cell_coordinates_and_ranges() {
    assert_eq!(CellCoord::parse_a1("A1"), Some(CellCoord::new(1, 1)));
    assert_eq!(CellCoord::parse_a1("Z10"), Some(CellCoord::new(10, 26)));
    assert_eq!(CellCoord::parse_a1("AA2"), Some(CellCoord::new(2, 27)));
    assert_eq!(CellCoord::new(2, 27).to_a1(), "AA2");
    assert_eq!(CellCoord::parse_a1("A0"), None);
    assert_eq!(CellCoord::parse_a1("123"), None);

    let range = MergedRange::parse("B2:D5").expect("valid range");
    assert_eq!(range.start, CellCoord::new(2, 2));
    assert_eq!(range.end, CellCoord::new(5, 4));
}

#[test]
fn reads_xlsx_types_dates_1900_formulas_and_merged_cells() {
    let bytes = sample_xlsx(false);
    let mut wb = XlsxWorkbook::from_bytes(&bytes).expect("workbook opens");

    assert_eq!(wb.date_system(), DateSystem::Epoch1900);
    assert_eq!(wb.sheets().len(), 2);
    assert_eq!(wb.sheets()[0].name, "Vendas");
    assert_eq!(wb.sheets()[0].state, SheetState::Visible);
    assert_eq!(wb.sheets()[1].state, SheetState::Hidden);

    let (sheet, diags) = wb.read_sheet("Vendas").expect("sheet reads");
    assert_eq!(sheet.dimensions.actual_rows, 2);
    assert_eq!(sheet.dimensions.actual_cols, 7);
    assert_eq!(sheet.merged_cells.len(), 1);
    assert_eq!(sheet.rows.len(), 2);

    let r1 = &sheet.rows[0];
    assert_eq!(r1.cells[0].value, CellValue::String("Produto".into()));
    assert_eq!(r1.cells[1].value, CellValue::String("Qtd".into()));

    let r2 = &sheet.rows[1];
    assert_eq!(r2.cells[0].value, CellValue::String("Café Especial".into()));
    assert_eq!(r2.cells[1].value, CellValue::Number(42.5));
    assert_eq!(r2.cells[2].value, CellValue::Bool(true));
    assert_eq!(
        r2.cells[3].value,
        CellValue::DateTime(XlsxDateTime {
            year: 2025,
            month: 1,
            day: 1,
            hour: 12,
            minute: 0,
            second: 0,
        })
    );
    assert_eq!(r2.cells[4].value, CellValue::Error("#DIV/0!".into()));
    assert_eq!(r2.cells[5].value, CellValue::Number(42.5));
    assert_eq!(r2.cells[5].formula.as_deref(), Some("SUM(B2:B2)"));
    assert_eq!(
        r2.cells[6].value,
        CellValue::FormulaUncached("A2&\"!\"".into())
    );

    assert!(diags.has_warnings());
    assert!(
        diags
            .iter()
            .any(|d| d.code == DiagnosticCode::UncachedFormula)
    );
}

#[test]
fn respects_1904_date_system() {
    let bytes = sample_xlsx(true);
    let mut wb = XlsxWorkbook::from_bytes(&bytes).expect("1904 workbook opens");
    assert_eq!(wb.date_system(), DateSystem::Epoch1904);

    let (sheet, _) = wb.read_sheet("Vendas").expect("sheet reads");
    assert_eq!(
        sheet.rows[1].cells[3].value,
        CellValue::DateTime(XlsxDateTime {
            year: 1904,
            month: 1,
            day: 1,
            hour: 12,
            minute: 0,
            second: 0,
        })
    );
}

#[test]
fn stream_reader_supports_incremental_iteration_and_early_stop() {
    let mut rows_xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#,
    );
    for i in 1..=500u32 {
        let _ = write!(rows_xml, r#"<row r="{i}"><c r="A{i}"><v>{i}</v></c></row>"#);
    }
    rows_xml.push_str("</sheetData></worksheet>");

    let root_rels = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;
    let wb_xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets><sheet name="Big" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;
    let wb_rels = br#"<?xml version="1.0" encoding="UTF-8"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"#;

    let bytes = build_zip(&[
        ("_rels/.rels", root_rels),
        ("xl/workbook.xml", wb_xml),
        ("xl/_rels/workbook.xml.rels", wb_rels),
        ("xl/worksheets/sheet1.xml", rows_xml.as_bytes()),
    ]);

    let mut wb = XlsxWorkbook::from_bytes(&bytes).expect("open workbook");
    let mut stream = wb.stream_sheet("Big").expect("open stream");

    // Read only the first 5 rows and stop early!
    let mut collected = Vec::new();
    for row_res in stream.by_ref().take(5) {
        let row = row_res.expect("valid row");
        collected.push(row.index);
    }
    assert_eq!(collected, vec![1, 2, 3, 4, 5]);
    assert_eq!(stream.dimensions().actual_rows, 5);
}
