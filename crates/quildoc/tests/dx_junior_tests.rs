//! DX regression suite verifying the 5-Minute Junior Rule (`docs/dx-rules.md`)
//! and all 6 phases of `docs/dx-simplification-plan.md` using only `quildoc::prelude::*`.

use quildoc::prelude::*;

#[test]
fn phase1_into_pt_and_into_color_work_seamlessly() {
    let from_float: Pt = 14.5_f32.into();
    let from_int: Pt = 12_u16.into();
    assert!((from_float.get() - 14.5).abs() < 0.001);
    assert!((from_int.get() - 12.0).abs() < 0.001);

    assert_eq!("#FFF".into_color(), Color::WHITE);
    assert_eq!("#7C3AED".into_color(), Color::rgb(124, 58, 237));
    assert_eq!("slate".into_color(), Color::rgb(30, 41, 59));
    assert_eq!((10_u8, 20_u8, 30_u8).into_color(), Color::rgb(10, 20, 30));
    assert!(Color::try_from("not-a-color").is_err());

    let border = Border::new(1.5, "#CBD5E1");
    assert!((border.width.get() - 1.5).abs() < 0.001);
    assert_eq!(border.color, Color::rgb(203, 213, 225));

    let ts = TextStyle::bold().font("Lato").size(16.0).color("#7C3AED");
    assert_eq!(ts.font_family.as_deref(), Some("Lato"));
    assert_eq!(ts.font_size, Some(Pt::new(16.0)));
    assert_eq!(ts.color, Some(Color::rgb(124, 58, 237)));

    let wm = Watermark::new("RASCUNHO")
        .size(48.0)
        .color("slate")
        .opacity(0.18)
        .angle(30.0);
    assert_eq!(wm.font_size, Pt::new(48.0));
    assert_eq!(wm.color, Color::rgb(30, 41, 59));
}

#[test]
fn phase2_fluent_table_builder_and_row_builder() {
    let doc = Document::a4()
        .toc("Sumário")
        .first_header("Capa")
        .header("Página {{PAGE}}")
        .footer("Rodapé")
        .justified("Parágrafo justificado em 1 linha.")
        .centered("Parágrafo centralizado.")
        .table(|t| {
            t.header(["Serviço", "Qtd", "Valor"])
                .row(["Licença Pro", "2", "R$ 4.800"])
                .styled_row(|r| {
                    r.cell("Total")
                        .bold()
                        .bg("#FEF3C7")
                        .valign(VerticalAlignment::Middle)
                        .cell("R$ 4.800")
                        .col_span(2)
                        .align(Alignment::Right)
                        .color("#1E293B")
                })
                .header_bg("#1E293B")
                .striped("#F1F5F9")
                .padding(6.0)
                .borders(0.5, "#CBD5E1")
                .column_widths([200.0, 80.0, 120.0])
        });

    assert!(doc.validate().is_ok());
    let table = doc.tables().next().expect("table exists");
    assert_eq!(table.rows.len(), 3);
    assert_eq!(table.style.header_background, Some(Color::rgb(30, 41, 59)));
    assert_eq!(table.style.stripe_color, Some(Color::rgb(241, 245, 249)));
    assert_eq!(table.style.cell_padding, Some(Pt::new(6.0)));
    assert_eq!(
        table.rows[2].cells[0].background,
        Some(Color::rgb(254, 243, 199))
    );
    assert_eq!(
        table.rows[2].cells[0].vertical_alignment,
        Some(VerticalAlignment::Middle)
    );
    assert_eq!(table.rows[2].cells[1].col_span, 2);
}

#[cfg(feature = "serde")]
#[test]
fn phase3_doc_render_from_rust_struct_and_json() {
    #[derive(serde::Serialize)]
    struct Item {
        nome: &'static str,
        qtd: u32,
        valor: &'static str,
    }

    #[derive(serde::Serialize)]
    struct Proposta {
        cliente: &'static str,
        desconto: bool,
        itens: Vec<Item>,
    }

    let mut doc = Document::a4()
        .heading("Proposta para {{cliente}}")
        .paragraph("{{#if desconto}}")
        .paragraph("Desconto especial ativo!")
        .paragraph("{{/if}}")
        .table(|t| {
            t.header(["Serviço", "Qtd", "Valor"]).row([
                "{{#each itens}}{{nome}}",
                "{{qtd}}",
                "{{valor}}{{/each}}",
            ])
        });

    let dados = Proposta {
        cliente: "Acme Ltda",
        desconto: true,
        itens: vec![
            Item {
                nome: "Licença",
                qtd: 2,
                valor: "R$ 4.800",
            },
            Item {
                nome: "Suporte",
                qtd: 1,
                valor: "R$ 600",
            },
        ],
    };

    let report = doc.render(&dados).expect("render struct");
    assert_eq!(report.rows_expanded, 2);
    let plain = doc.plain_text();
    assert!(plain.contains("Proposta para Acme Ltda"));
    assert!(plain.contains("Desconto especial ativo!"));
    assert!(plain.contains("Licença"));
    assert!(plain.contains("Suporte"));

    // JSON round-trip helpers on Document.
    let json = doc.to_json().expect("to_json");
    let decoded = Document::from_json(&json).expect("from_json");
    assert_eq!(doc, decoded);
}

#[test]
fn phase4_image_bytes_and_image_file_auto_detect_format() {
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100"><rect width="200" height="100" fill="#7C3AED"/></svg>"##;

    let doc = Document::a4()
        .image_bytes(svg.as_slice(), 180.0)
        .expect("auto-detect SVG from bytes");
    assert_eq!(doc.resources.len(), 1);
    let res = doc.resources.images().next().expect("image resource");
    assert_eq!(res.format, ImageFormat::Svg);

    // Invalid image bytes return a clear didactic error.
    let err = Document::a4()
        .image_bytes(b"not-an-image".as_slice(), 100.0)
        .expect_err("garbage bytes rejected");
    assert!(err.to_string().contains("PNG, JPEG, WebP, SVG"));

    // Test image_file with a temporary SVG file.
    let tmp_svg = std::env::temp_dir().join("quildoc_dx_test_logo.svg");
    std::fs::write(&tmp_svg, svg).expect("write temp svg");
    let doc_file = Document::a4()
        .image_file(&tmp_svg, 150.0)
        .expect("load svg via image_file");
    let _ = std::fs::remove_file(&tmp_svg);
    assert_eq!(doc_file.resources.len(), 1);
}

#[cfg(all(feature = "docx", feature = "xlsx", feature = "pdf", feature = "serde"))]
#[test]
fn phase5_unified_open_save_and_workbook_save() {
    let base = std::env::temp_dir().join("quildoc_v04_dx_suite");
    std::fs::create_dir_all(&base).expect("create temp dir");

    let doc = Document::a4()
        .title("Unified Facade Test")
        .heading("Resumo")
        .paragraph("Salvo em todos os formatos com 1 único verbo.");

    let pdf_path = base.join("out.pdf");
    let docx_path = base.join("out.docx");
    let html_path = base.join("out.html");
    let md_path = base.join("out.md");
    let json_path = base.join("out.json");
    let xlsx_path = base.join("planilha.xlsx");

    quildoc::save(&doc, &pdf_path).expect("save pdf");
    quildoc::save(&doc, &docx_path).expect("save docx");
    quildoc::save(&doc, &html_path).expect("save html");
    quildoc::save(&doc, &md_path).expect("save md");
    quildoc::save(&doc, &json_path).expect("save json");

    assert!(
        std::fs::read(&pdf_path)
            .expect("read pdf")
            .starts_with(b"%PDF-1.7")
    );
    assert!(
        std::fs::read_to_string(&html_path)
            .expect("read html")
            .contains("<h2>Resumo</h2>")
    );
    assert!(
        std::fs::read_to_string(&md_path)
            .expect("read md")
            .contains("## Resumo")
    );

    let from_docx = quildoc::open(&docx_path).expect("open docx");
    assert!(from_docx.plain_text().contains("Resumo"));

    let from_json = quildoc::open(&json_path).expect("open json");
    assert_eq!(doc, from_json);

    // Unsupported extension yields didactic error.
    let bad = quildoc::save(&doc, base.join("out.xyz")).expect_err("unsupported ext");
    assert!(bad.to_string().contains(".pdf, .docx, .html, .md, .json"));

    // Workbook::save + formula shorthand.
    let wb = Workbook::new().sheet("Vendas", |s| {
        s.header(["Item", "Total"])
            .row(("Licença", formula_cached("=2*1200", 2400.0)))
    });
    wb.save(&xlsx_path).expect("wb.save");
    let mut opened_wb = quildoc::open_xlsx(&xlsx_path).expect("open_xlsx");
    let (sheet, _) = opened_wb.read_sheet("Vendas").expect("read sheet");
    assert_eq!(sheet.rows[1].get(2).and_then(Cell::as_f64), Some(2400.0));

    let _ = std::fs::remove_dir_all(&base);
}
