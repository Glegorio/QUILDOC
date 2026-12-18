//! Integration tests for `quildoc-ir` v0.2.0 features:
//! - `serde` JSON round-trip (behind `feature = "serde"`)
//! - `Document::replace_all` and `TemplateEngine` (loops, conditionals, dynamic table rows)
//! - Rich table styling (`Borders`, cell shading, `VerticalAlignment`, zebra striping)
//! - Markdown (GFM) and self-contained HTML5 export

use quildoc_ir::{
    Alignment, Block, Border, Borders, Color, Document, ImageFormat, Inline, Link, Paragraph, Pt,
    Table, TableCell, TableRow, TemplateContext, TextRun, TextStyle, VerticalAlignment,
};

#[test]
fn replace_all_replaces_multiple_placeholders() {
    let mut doc = Document::a4()
        .heading("Contrato {{NUM}}")
        .paragraph("Cliente: {{CLIENTE}} — Valor: {{VALOR}}");

    let count = doc.replace_all(&[
        ("{{NUM}}", "2026-001"),
        ("{{CLIENTE}}", "Acme Ltda"),
        ("{{VALOR}}", "R$ 12.000,00"),
    ]);

    assert_eq!(count, 3);
    let text = doc.plain_text();
    assert!(text.contains("Contrato 2026-001"));
    assert!(text.contains("Cliente: Acme Ltda — Valor: R$ 12.000,00"));
}

#[test]
fn template_engine_handles_conditionals_loops_and_dynamic_table_rows() {
    let mut table = Table::new();
    table.push_row(TableRow::header(vec![
        TableCell::from_text("Produto"),
        TableCell::from_text("Qtd"),
        TableCell::from_text("Total"),
    ]));
    table.push_row(TableRow {
        is_header: false,
        cells: vec![
            TableCell::from_text("{{#each ITENS}}{{PRODUTO}}"),
            TableCell::from_text("{{QTD}}"),
            TableCell::from_text("{{TOTAL}}{{/each}}"),
        ],
    });

    // Split placeholder across two runs to verify multi-run preservation.
    let split_para = Paragraph::new()
        .with_run(TextRun::new("Cliente: {{CLI").with_style(TextStyle::bold()))
        .with_run(TextRun::new("ENTE}}"));

    let mut doc = Document::a4()
        .add_paragraph(split_para)
        .paragraph("{{#if DESCONTO}}")
        .paragraph("Desconto especial de {{PCT}} aplicado!")
        .paragraph("{{/if}}")
        .paragraph("{{#if OCULTO}}")
        .paragraph("Este bloco deve ser removido.")
        .paragraph("{{/if}}")
        .paragraph("{{#unless PAGO}}")
        .paragraph("Status: Aguardando pagamento.")
        .paragraph("{{/unless}}")
        .paragraph("Observação: {{#if VIP}}Cliente VIP {{/if}}padrão.")
        .add_table(table)
        .paragraph("{{#each NOTAS}}")
        .paragraph("- {{TEXTO}}")
        .paragraph("{{/each}}");

    let ctx = TemplateContext::new()
        .set("CLIENTE", "Acme Corp")
        .set("PCT", "15%")
        .flag("DESCONTO", true)
        .flag("OCULTO", false)
        .flag("PAGO", false)
        .flag("VIP", true)
        .list(
            "ITENS",
            [
                [
                    ("PRODUTO", "Licença Pro"),
                    ("QTD", "2"),
                    ("TOTAL", "R$ 2.400"),
                ],
                [("PRODUTO", "Suporte"), ("QTD", "1"), ("TOTAL", "R$ 600")],
            ],
        )
        .list(
            "NOTAS",
            [
                [("TEXTO", "Validade 30 dias")],
                [("TEXTO", "Frete incluso")],
            ],
        );

    let report = doc.apply_template(&ctx);
    assert_eq!(report.rows_expanded, 2);
    assert_eq!(report.blocks_expanded, 2);
    assert_eq!(report.conditionals_evaluated, 4);
    assert!(report.variables_replaced >= 8);

    let text = doc.plain_text();
    assert!(text.contains("Cliente: Acme Corp"));
    assert!(text.contains("Desconto especial de 15% aplicado!"));
    assert!(!text.contains("Este bloco deve ser removido."));
    assert!(text.contains("Status: Aguardando pagamento."));
    assert!(text.contains("Observação: Cliente VIP padrão."));
    assert!(text.contains("Licença Pro"));
    assert!(text.contains("Suporte"));
    assert!(text.contains("- Validade 30 dias"));
    assert!(text.contains("- Frete incluso"));

    let rendered_table = doc.tables().next().expect("table exists");
    // 1 header row + 2 expanded data rows
    assert_eq!(rendered_table.rows.len(), 3);
    assert!(!text.contains("{{#each"));
    assert!(!text.contains("{{/each}}"));
}

#[test]
fn markdown_and_html_export_render_clean_output() {
    let mut table = Table::with_header(
        ["Coluna | A", "Coluna B"],
        [["Valor 1", "Valor 2"], ["Valor 3", "Valor 4"]],
    )
    .striped(Color::rgb(245, 247, 250))
    .with_header_background(Color::rgb(30, 41, 59));

    // Customize individual cell styling.
    table.rows[1].cells[0] = table.rows[1].cells[0]
        .clone()
        .with_background(Color::rgb(255, 250, 220))
        .with_vertical_alignment(VerticalAlignment::Middle)
        .with_borders(Borders::none().with_bottom(Border::new(Pt::new(1.5), Color::BLACK)));

    let mut doc = Document::a4()
        .title("Relatório <Q4>")
        .author("Equipe Quildoc")
        .language("pt-BR")
        .heading("Resumo Executivo")
        .rich_paragraph(|p| {
            p.align(Alignment::Center)
                .text("Texto com ")
                .bold("negrito")
                .text(", ")
                .italic("itálico")
                .text(" e ")
                .link("https://example.com", "link seguro")
        })
        .add_paragraph(Paragraph::new().with_inline(Inline::Link(Link::new(
            "javascript:alert(1)",
            "link bloqueado",
        ))))
        .bullet_list(["Item A", "Item B"])
        .numbered_list(["Primeiro", "Segundo"])
        .add_table(table)
        .page_break();

    // Register a tiny dummy PNG resource to test Base64 embedding in HTML.
    let img_id = doc
        .resources
        .insert_image(ImageFormat::Png, vec![137, 80, 78, 71]);
    doc.active_section_mut()
        .push_block(Block::Image(quildoc_ir::ImageBlock {
            resource_id: img_id,
            width: Some(Pt::new(100.0)),
            height: Some(Pt::new(50.0)),
            alt_text: Some("Logo".to_owned()),
            alignment: Some(Alignment::Center),
        }));

    // Markdown checks.
    let md = doc.to_markdown();
    assert!(md.contains("## Resumo Executivo"));
    assert!(md.contains("**negrito**"));
    assert!(md.contains("*itálico*"));
    assert!(md.contains("[link seguro](https://example.com)"));
    assert!(md.contains("- Item A"));
    assert!(md.contains("1. Primeiro"));
    assert!(md.contains("2. Segundo"));
    assert!(md.contains("| Coluna \\| A | Coluna B |"));
    assert!(md.contains("| --- | --- |"));
    assert!(md.contains("---"));

    // HTML checks.
    let html = doc.to_html();
    assert!(html.starts_with("<!DOCTYPE html>"));
    assert!(html.contains(r#"<html lang="pt-BR">"#));
    assert!(html.contains("<title>Relatório &lt;Q4&gt;</title>"));
    assert!(html.contains("<h2>Resumo Executivo</h2>"));
    assert!(html.contains("<strong>negrito</strong>"));
    assert!(html.contains("<em>itálico</em>"));
    assert!(html.contains(r#"<a href="https://example.com">link seguro</a>"#));
    assert!(!html.contains("javascript:alert"));
    assert!(html.contains("link bloqueado"));
    assert!(html.contains("background-color:#fffadc;"));
    assert!(html.contains("vertical-align:middle;"));
    assert!(html.contains("border-bottom:1.50pt solid #000000;"));
    assert!(html.contains("background-color:#f5f7fa;"));
    assert!(html.contains("data:image/png;base64,iVBORw=="));
}

#[cfg(feature = "serde")]
#[test]
fn serde_json_round_trips_rich_document() {
    let mut doc = Document::a4()
        .title("JSON Round-Trip")
        .author("Quildoc")
        .heading("Seção 1")
        .paragraph("Corpo do documento.")
        .add_table(
            Table::with_header(["A", "B"], [["1", "2"], ["3", "4"]])
                .striped(Color::rgb(245, 245, 245)),
        );
    doc.resources
        .insert_image(ImageFormat::Png, vec![1, 2, 3, 4]);

    let json = serde_json::to_string_pretty(&doc).expect("serialize document to JSON");
    let decoded: Document = serde_json::from_str(&json).expect("deserialize document from JSON");

    assert_eq!(doc, decoded);
    assert!(decoded.validate().is_ok());
}
