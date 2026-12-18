//! End-to-end integration tests for `quildoc` v0.2.0 across DOCX, XLSX, Layout, PDF,
//! Markdown/HTML export, and rich table styling.

#![cfg(all(feature = "docx", feature = "xlsx", feature = "pdf"))]

use quildoc::layout::{FontRegistry, LayoutEngine, LayoutItem};
use quildoc::prelude::*;

#[test]
fn rich_table_styling_round_trips_docx_and_renders_pdf() {
    let mut table = Table::with_header(
        ["Item", "Status", "Valor"],
        [
            ["Servidor", "OK", "R$ 1.200"],
            ["Banco de Dados", "OK", "R$ 800"],
            ["CDN", "Ativo", "R$ 300"],
        ],
    )
    .with_header_background(Color::rgb(30, 41, 59))
    .striped(Color::rgb(241, 245, 249))
    .with_borders(
        Borders::none()
            .with_top(Border::new(Pt::new(1.0), Color::rgb(100, 116, 139)))
            .with_bottom(Border::new(Pt::new(1.0), Color::rgb(100, 116, 139))),
    );

    // Tall multi-line first cell in row 1 so Middle / Bottom alignment produce distinct Y coordinates.
    table.rows[1].cells[0] = TableCell::new()
        .with_background(Color::rgb(254, 243, 199))
        .with_vertical_alignment(VerticalAlignment::Top);
    table.rows[1].cells[0]
        .blocks
        .push(Block::Paragraph(Paragraph::from_text("Linha 1")));
    table.rows[1].cells[0]
        .blocks
        .push(Block::Paragraph(Paragraph::from_text("Linha 2")));
    table.rows[1].cells[0]
        .blocks
        .push(Block::Paragraph(Paragraph::from_text("Linha 3")));

    table.rows[1].cells[1] = TableCell::from_text("Meio")
        .with_vertical_alignment(VerticalAlignment::Middle)
        .with_borders(Borders::all(Border::new(
            Pt::new(1.5),
            Color::rgb(220, 38, 38),
        )));
    table.rows[1].cells[2] =
        TableCell::from_text("Base").with_vertical_alignment(VerticalAlignment::Bottom);

    let doc = Document::a4()
        .title("Tabela Estilizada v0.2.0")
        .add_table(table);

    // 1. DOCX round-trip preserves cell shading, per-side borders, and vertical alignment.
    let docx_bytes = quildoc::to_docx_bytes(&doc).expect("write docx");
    let reloaded = quildoc::read_docx_bytes(&docx_bytes).expect("read docx");
    let reloaded_table = reloaded.tables().next().expect("reloaded table");

    assert_eq!(
        reloaded_table.rows[0].cells[0].background,
        Some(Color::rgb(30, 41, 59))
    );
    assert_eq!(
        reloaded_table.rows[1].cells[0].background,
        Some(Color::rgb(254, 243, 199))
    );
    assert_eq!(
        reloaded_table.rows[1].cells[1].vertical_alignment,
        Some(VerticalAlignment::Middle)
    );
    assert_eq!(
        reloaded_table.rows[1].cells[2].vertical_alignment,
        Some(VerticalAlignment::Bottom)
    );
    assert!(reloaded_table.rows[1].cells[1].borders.is_some());
    // Zebra stripe on row index 2 (2nd body row, 0-based body_row_idx == 1)
    assert_eq!(
        reloaded_table.rows[2].cells[0].background,
        Some(Color::rgb(241, 245, 249))
    );

    // 2. Layout verifies vertical alignment offsets (Bottom > Middle > Top) and background fills.
    let fonts = FontRegistry::new();
    let tree = LayoutEngine::new(&fonts).layout(&doc).expect("layout doc");
    let items = &tree.pages[0].items;

    let find_text_y = |needle: &str| -> f32 {
        items
            .iter()
            .find_map(|item| match item {
                LayoutItem::Text(t) if t.text.contains(needle) => Some(t.y.get()),
                _ => None,
            })
            .expect("text found in layout")
    };
    let y_top = find_text_y("Linha 1");
    let y_mid = find_text_y("Meio");
    let y_bot = find_text_y("Base");
    assert!(
        y_mid > y_top,
        "Middle ({y_mid}) should be below Top ({y_top})"
    );
    assert!(
        y_bot > y_mid,
        "Bottom ({y_bot}) should be below Middle ({y_mid})"
    );

    let has_stripe_rect = items.iter().any(|item| {
        matches!(
            item,
            LayoutItem::Rect(r) if r.fill == Some(Color::rgb(241, 245, 249))
        )
    });
    assert!(has_stripe_rect, "zebra stripe fill rect should be emitted");

    // 3. PDF renders cleanly.
    let pdf = quildoc::to_pdf_default(&doc).expect("render pdf");
    assert!(pdf.starts_with(b"%PDF-1.7"));
}

#[test]
fn facade_xlsx_and_export_helpers_work_end_to_end() {
    let wb = Workbook::new().sheet("Vendas", |s| {
        s.header(["Produto", "Qtd", "Total"])
            .row(("Licença", 2_i32, 2400.0_f64))
    });
    let xlsx_bytes = quildoc::to_xlsx_bytes(&wb).expect("to_xlsx_bytes");
    let mut opened = quildoc::open_xlsx_bytes(&xlsx_bytes).expect("open_xlsx_bytes");
    let (sheet, _) = opened.read_sheet("Vendas").expect("read Vendas");
    assert_eq!(sheet.rows.len(), 2);
    assert_eq!(sheet.rows[1].get(1).and_then(Cell::as_str), Some("Licença"));

    let doc = Document::a4()
        .heading("Relatório")
        .paragraph("Conteúdo de teste.");
    assert!(quildoc::to_markdown(&doc).contains("## Relatório"));
    assert!(quildoc::to_html(&doc).contains("<h2>Relatório</h2>"));
    assert!(quildoc::to_html_fragment(&doc).contains("<p>Conteúdo de teste.</p>"));
}
