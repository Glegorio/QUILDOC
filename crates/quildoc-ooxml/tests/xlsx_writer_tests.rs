//! Integration tests for `XlsxWriter` and `Workbook` / `SheetBuilder` round-trip.

#![cfg(feature = "xlsx")]

use quildoc_ooxml::{
    Cell, CellCoord, CellInput, CellValue, DateSystem, MergedRange, Workbook, XlsxDateTime,
    XlsxWorkbook, XlsxWriter,
};

#[test]
fn xlsx_writer_round_trips_multi_sheet_workbook() {
    let sale_date = XlsxDateTime::date(2026, 12, 18);
    let sale_ts = XlsxDateTime::new(2026, 12, 18, 14, 30, 0);

    let wb = Workbook::new()
        .sheet("Vendas", |s| {
            s.freeze_header(true)
                .header(["Produto", "Qtd", "Total", "Ativo", "Data", "Fórmula"])
                .row((
                    "Licença Enterprise",
                    2_i32,
                    2400.50_f64,
                    true,
                    sale_date,
                    CellInput::formula_with_cached("B2*1200.25", 2400.50_f64),
                ))
                .row((
                    "Suporte",
                    1_i32,
                    600.0_f64,
                    false,
                    sale_ts,
                    CellInput::formula("SUM(C2:C3)"),
                ))
                .column_width(1, 28.0)
                .merge("A4:C4")
        })
        .sheet("Resumo", |s| {
            s.header(["Métrica", "Valor"])
                .row(("Total Geral", 3000.50_f64))
        });

    let bytes = XlsxWriter::write_to_bytes(&wb).expect("serialize xlsx");
    let mut reader = XlsxWorkbook::from_bytes(&bytes).expect("re-open written xlsx");

    let names: Vec<&str> = reader.sheets().iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Vendas", "Resumo"]);
    assert_eq!(reader.date_system(), DateSystem::Epoch1900);

    let (vendas, _) = reader.read_sheet("Vendas").expect("read Vendas");
    assert_eq!(vendas.rows.len(), 3);
    assert_eq!(
        vendas.rows[0].texts(),
        vec!["Produto", "Qtd", "Total", "Ativo", "Data", "Fórmula"]
    );

    // Row 2 typed values
    let r2 = &vendas.rows[1];
    assert_eq!(r2.get(1).and_then(Cell::as_str), Some("Licença Enterprise"));
    assert_eq!(r2.get(2).and_then(Cell::as_f64), Some(2.0));
    assert_eq!(r2.get(3).and_then(Cell::as_f64), Some(2400.50));
    assert_eq!(r2.get(4).and_then(Cell::as_bool), Some(true));
    assert_eq!(r2.get(5).and_then(Cell::as_datetime), Some(sale_date));
    let f_cached = r2.get(6).expect("formula cell");
    assert_eq!(f_cached.formula.as_deref(), Some("B2*1200.25"));
    assert_eq!(f_cached.as_f64(), Some(2400.50));

    // Row 3 uncached formula + datetime with time
    let r3 = &vendas.rows[2];
    assert_eq!(r3.get(4).and_then(Cell::as_bool), Some(false));
    assert_eq!(r3.get(5).and_then(Cell::as_datetime), Some(sale_ts));
    let f_uncached = r3.get(6).expect("uncached formula cell");
    assert_eq!(
        f_uncached.value,
        CellValue::FormulaUncached("SUM(C2:C3)".to_owned())
    );

    // Merged cell range
    assert_eq!(
        vendas.merged_cells,
        vec![MergedRange {
            start: CellCoord::new(4, 1),
            end: CellCoord::new(4, 3),
        }]
    );

    // Second sheet
    let (resumo, _) = reader.read_sheet("Resumo").expect("read Resumo");
    assert_eq!(resumo.rows.len(), 2);
    assert_eq!(
        resumo.rows[1].get(1).and_then(Cell::as_str),
        Some("Total Geral")
    );
    assert_eq!(resumo.rows[1].get(2).and_then(Cell::as_f64), Some(3000.50));
}

#[test]
fn xlsx_writer_supports_epoch_1904_dates() {
    let dt = XlsxDateTime::date(2025, 6, 15);
    let wb = Workbook::new()
        .date_system(DateSystem::Epoch1904)
        .sheet("Datas", |s| s.header(["Data"]).row((dt,)));

    let bytes = XlsxWriter::write_to_bytes(&wb).expect("write 1904 xlsx");
    let mut reader = XlsxWorkbook::from_bytes(&bytes).expect("read 1904 xlsx");
    assert_eq!(reader.date_system(), DateSystem::Epoch1904);
    let (sheet, _) = reader.read_sheet("Datas").expect("read Datas");
    assert_eq!(sheet.rows[1].get(1).and_then(Cell::as_datetime), Some(dt));
}

#[test]
fn xlsx_writer_rejects_invalid_workbooks() {
    // Empty workbook
    assert!(XlsxWriter::write_to_bytes(&Workbook::new()).is_err());

    // Duplicate sheet names (case-insensitive)
    let dup = Workbook::new()
        .sheet("Vendas", |s| s.row(["A"]))
        .sheet("vendas", |s| s.row(["B"]));
    assert!(XlsxWriter::write_to_bytes(&dup).is_err());

    // Forbidden character in sheet name
    let bad_char = Workbook::new().sheet("Vendas/2026", |s| s.row(["A"]));
    assert!(XlsxWriter::write_to_bytes(&bad_char).is_err());

    // Name > 31 chars
    let long_name = Workbook::new().sheet("A".repeat(32), |s| s.row(["A"]));
    assert!(XlsxWriter::write_to_bytes(&long_name).is_err());
}
