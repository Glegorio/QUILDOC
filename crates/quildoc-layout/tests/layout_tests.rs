//! Deterministic layout and pagination tests for `quildoc-layout`.

use quildoc_ir::{
    DiagnosticCode, Document, PageSetup, Paragraph, Pt, Table, TableCell, TableRow, TextStyle,
};
use quildoc_layout::{FontRegistry, LayoutEngine, LayoutError, LayoutItem};

#[test]
fn wraps_long_paragraph_and_paginates_with_headers_and_footers() {
    let mut doc = Document::a4()
        .header_text("Relatório Oficial")
        .footer_text("Página {{PAGE}} de {{PAGES}}");

    let long_sentence = "O quildoc realiza quebra automática de linha e paginação determinística. ";
    for i in 0..45 {
        doc = doc.paragraph(format!("[{i}] {long_sentence}{long_sentence}"));
    }

    let fonts = FontRegistry::new();
    let tree = LayoutEngine::new(&fonts)
        .layout(&doc)
        .expect("layout should succeed");

    assert!(tree.pages.len() >= 2, "expected multiple pages");
    let total = u32::try_from(tree.pages.len()).unwrap();
    for (idx, page) in tree.pages.iter().enumerate() {
        assert_eq!(page.number, u32::try_from(idx + 1).unwrap());
        assert_eq!(page.total_pages, total);
        let footer_expected = format!("Página {} de {total}", idx + 1);
        assert!(
            page.items.iter().any(|item| matches!(
                item,
                LayoutItem::Text(t) if t.text.contains(&footer_expected)
            )),
            "expected footer '{footer_expected}' on page {}",
            idx + 1
        );
    }
}

#[test]
fn repeats_table_header_row_across_page_break() {
    let mut table = Table::new();
    table.push_row(TableRow::header(vec![
        TableCell::from_text("Código"),
        TableCell::from_text("Descrição"),
    ]));
    for i in 1..=60 {
        let mut row = TableRow::new();
        row.push_cell(TableCell::from_text(format!("ITEM-{i:03}")));
        row.push_cell(TableCell::from_text(format!("Produto número {i}")));
        table.push_row(row);
    }

    let doc = Document::with_page_setup(PageSetup::a4()).add_table(table);
    let fonts = FontRegistry::new();
    let tree = LayoutEngine::new(&fonts)
        .layout(&doc)
        .expect("table layout should succeed");

    assert!(tree.pages.len() >= 2, "table should span multiple pages");
    for page in &tree.pages {
        assert!(
            page.items.iter().any(|item| matches!(
                item,
                LayoutItem::Text(t) if t.text.contains("Código")
            )),
            "header row should repeat on page {}",
            page.number
        );
    }
}

#[test]
fn records_missing_font_diagnostic_and_rejects_corrupt_font_bytes() {
    let mut fonts = FontRegistry::new();
    let err = fonts
        .load_bytes("Corrupt", vec![0, 1, 2, 3])
        .expect_err("corrupt font bytes must fail");
    assert!(matches!(err, LayoutError::InvalidFont { .. }));

    let doc = Document::a4().add_paragraph(
        Paragraph::new().styled(
            "Texto com fonte ausente",
            TextStyle::new()
                .with_font_family("FonteInexistente")
                .with_font_size(Pt::new(12.0)),
        ),
    );
    let tree = LayoutEngine::new(&fonts)
        .layout(&doc)
        .expect("layout should fall back gracefully");
    assert!(
        tree.diagnostics
            .iter()
            .any(|d| d.code == DiagnosticCode::MissingFont)
    );
}
